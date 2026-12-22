"""Score siege encounters from actual orders, losses and a complete timeline."""
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import siege_probe as probe
from local_duel_tests import example


TRACE = """EE-AI 56 p1 next next.print siege.formation dx=1 dy=0 side=-1
EE-AI 21534 p1 next next.print siege.wave ids=42,43
EE-AI 21534 p1 next next.cmd attack n=2 a=20 b=0 ids=aaaa first=42 result=ok
EE-AI 28181 p2 next next.cmd attack n=2 a=99 b=0 ids=bbbb first=20 result=ok
EE-AI 28181 p2 next next.cmd attack n=2 a=42 b=0 ids=bbbb first=20 result=refused
EE-AI 31250 p2 next next.cmd attack n=2 a=42 b=0 ids=bbbb first=20 result=ok
EE-AI 31250 p2 next next.print classic_lua siege.respond target=42 type=gun_siege04_catapult sent=2 cavalry=2
EE-AI 45000 p2 cp unit.death unit=inf02_spearman x=32 y=54
EE-AI 50113 p1 cp unit.death unit=gun_siege04_catapult x=35 y=54
EE-AI 55794 p2 next next.print classic_lua siege.relief type=inf04_short_sword sent=2
EE-AI 59245 p1 cp unit.death unit=gun_siege04_catapult x=35 y=55
EE-AI 60000 p1 next next.print siege.cleared ms=39500
"""


class SiegeProbeTests(unittest.TestCase):
    def measure(self, trace=TRACE, cap=180, warmup=0):
        rows = example().splitlines()
        timeline = [line for line in rows if " sample " in line and line.startswith("EE-GAME 56 ")]
        header = [line for line in rows if " start " in line or " player " in line]
        for ms in range(0, cap * 1000 + 1, 30000):
            header += [line.replace(" 56 ", f" {ms} ").replace("epoch=0", "epoch=3") for line in timeline]
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "game.log"
            path.write_text("\n".join([*header, trace]))
            return probe.measure(path, 2, warmup)

    def test_warmup_excludes_prior_losses_and_allows_native_cavalry(self):
        late = ["EE-AI 59500 p2 cp unit.death unit=inf02_spearman x=32 y=54"]
        for line in TRACE.splitlines():
            tag, ms, event = line.split(" ", 2)
            late.append(line if "siege.formation" in event else f"{tag} {int(ms) + 60000} {event}")
        trace = "\n".join(late)
        row = self.measure(trace, cap=240, warmup=60)
        self.assertEqual(row["warmup_seconds"], 60)
        self.assertEqual((row["lost_citizens"], row["lost_army"]), (6, 12))
        self.assertEqual(row["defender_military_cost"], self.measure()["defender_military_cost"])
        self.assertEqual((row["first_attack_ms"], row["cleared_ms"]), (91250, 39500))
        probe.verify({"foot": row}, warmup=True)
        with self.assertRaisesRegex(ValueError, "complete"):
            self.measure(trace, cap=210, warmup=60)
        with self.assertRaisesRegex(ValueError, "script failed"):
            self.measure("EE-AI 55000 p2 next next.error failure\n" + trace, cap=240, warmup=60)

    def test_score_successful_orders_and_observed_losses(self):
        row = self.measure()
        self.assertEqual(row, dict(first_attack_ms=31250, responses=1, peak_cavalry=2, reinforcements=2,
                                   destroyed=2, cleared_ms=39500, lost_citizens=7, lost_army=14, lost_buildings=0,
                                   attacker_military_cost=600, defender_military_cost=60, dx=1, dy=0, side=-1))
        probe.verify({"mixed": row})
        with self.assertRaisesRegex(ValueError, "wrong responders"):
            probe.verify({"foot": row})

    def test_wrong_wave_or_incomplete_trace(self):
        for bad in (TRACE.replace("42,43", "42,42"), TRACE.replace("target=42", "target=41"),
                    TRACE.replace("siege.formation", "old.probe"), TRACE.replace("dy=0", "dy=1"),
                    TRACE.replace("first=42", "first=44"), TRACE.replace("p1 cp unit.death", "p1 cp unit.train", 1),
                    TRACE + "EE-AI 61234 p2 next next.error budget exceeded"):
            with self.subTest(trace=bad), self.assertRaises(ValueError):
                self.measure(bad)
        with self.assertRaisesRegex(ValueError, "complete"):
            self.measure(cap=150)

    def test_a_print_alone_is_not_an_order_and_a_kill_is_not_a_clear(self):
        for bad in (TRACE.replace("first=20 result=ok", "first=20 result=refused"),
                    TRACE.split("EE-AI 59245")[0], TRACE.replace("siege.respond", "other")):
            with self.subTest(trace=bad), self.assertRaisesRegex(ValueError, "engage and clear"):
                probe.verify({"mixed": self.measure(bad)})


if __name__ == "__main__":
    unittest.main()
