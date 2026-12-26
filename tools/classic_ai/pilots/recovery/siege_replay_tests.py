"""Confirm the decision prefix, exact draw point and anti-siege accounting."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import siege_replay as r


class SiegeTrial(unittest.TestCase):
    def test_replay_and_full_game_share_the_same_draw_scripts(self):
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            scripts = root / "scripts/classic_alt"
            scripts.mkdir(parents=True)
            (scripts / "main.lua").write_bytes(b'require("classic_alt.militia")')
            (scripts / r.MODULE).write_bytes(r.HOOK.encode())
            control = b'require("classic_lua.militia")'
            r.rolls.write_arm(root, "home", {"main.lua": control})
            r.prepare(root, root, "home", 1, 10, 5)
            prepared = root / "rnghomeAt10R500"
            expected = r.rolls.alter(r.HOOK.encode(), r.HOOK, 10, 5)
            self.assertEqual((prepared / r.MODULE).read_bytes(), expected)
            self.assertEqual((prepared / "main.lua").read_bytes(), control)
            r.prepare(root, root, "home", 1, 10, 5)
            (root / "rnghome00/main.lua").write_bytes(b"changed")
            with self.assertRaisesRegex(ValueError, "unexpected change in main.lua"):
                r.prepare(root, root, "home", 1, 20, 5)
            self.assertFalse((root / "rnghomeAt20R500").exists())

    def test_exact_decision_point(self):
        before = "EE-AI 1 p1 next next.cmd move n=1"
        tag = "EE-AI 50 p1 next next.print classic_lua decision.roll draws=15,301"
        after = "EE-AI 52 p2 combat hit"
        self.assertEqual(r.branch([before, tag, after], [before], 1, 50, 2), (15, 301))
        self.assertEqual(r.branch([before, after], [before], 1, 50, 0), ())
        for count, trial in ((2, [tag]), (2, [before, tag, tag]), (1, [before, tag]),
                             (0, [before, tag]), (2, [before]), (2, [before, after, tag]),
                             (2, [before, tag.replace("50", "51")]), (0, [before, before])):
            with self.assertRaises(ValueError):
                r.branch(trial, [before], 1, 50, count)

    def test_only_scheduled_load_diagnostics_can_restart(self):
        lines = ["EE-GAME 52 p1 sample",
                 "EE-AI 50 p2 next next.cmd move n=1",
                 "EE-AI 51 p1 cp stats",
                 "EE-AI 52 p2 next next.cmd move n=1",
                 "EE-AI 53 p2 combat hit hp=10",
                 "EE-AI 54 p1 - deposit amount=5"]
        self.assertEqual(r.events(lines, 50), lines[3:])

    def test_payment_and_orders_are_distinct_from_damage(self):
        lines = ["EE-AI 11 p2 combat hit source=20 victim=1 owner=1 hp=300",
                 "EE-AI 12 p1 next next.cmd attack n=1 a=20 first=2 result=ok",
                 "EE-AI 12 p1 next next.print classic_lua siege.respond target=20 type=gun sent=1 cavalry=1",
                 "EE-AI 12 p1 combat hit source=2 victim=20 owner=2 hp=11",
                 "EE-AI 13 p2 combat hit source=20 victim=1 owner=1 hp=15",
                 "EE-AI 14 p2 combat hit source=21 victim=1 owner=1 hp=20",
                 "EE-AI 15 p1 cp building.lost unit=b_farm id=1 built=1",
                 "EE-AI 16 p1 combat hit source=3 victim=20 owner=2 hp=14",
                 "EE-AI 17 p2 cp unit.death unit=gun_siege06_trebuchet id=20 killer=1:pike:s",
                 "EE-AI 19 p1 cp building.lost unit=b_capitol id=4 built=1"]
        out = r.outcome(lines, 1, 12, 18, 20, r.counter_pressure.march.escort.exchange.prices())
        self.assertEqual((out["first_new"], out["calls"], out["sent"]), (1, 1, 1))
        self.assertEqual((out["target_damage"], out["incoming_damage"], out["incoming_hits"]), (25, 15, 1))
        self.assertEqual((out["first_hit_ms"], out["killed_ms"]), (0, 5))
        self.assertEqual(out["sites_lost"], "b_farm")
        self.assertEqual(out["enemy_guns"], 1)


if __name__ == "__main__":
    unittest.main()
