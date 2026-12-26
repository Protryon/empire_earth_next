"""Follow redeployed survivors and identify worker kills in a full game."""
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import raid_service as raid


def log(ms, body):
    return f"EE-AI {ms} p1 next next.print classic_lua {body}"


class RaidService(unittest.TestCase):
    opening = [log(10, "party.sent id=4 n=2 members=11,12"),
               log(20, "fort.volley task=raid group=4 target=99 at=4,8 gun=11"),
               "EE-AI 30 p2 cp building.lost unit=b_wall_bronze id=99 x=4 y=8 built=1 last=11 last_owner=1"]
    release = log(1100, "army.raid done ms=1090 sent=2 back=2 why=time task=raid")
    march = log(1120, "army.march id=5 n=1 at=1 ids=12:inf02_spearman")
    swap = log(1200, "army.swap id=5 old=12 new=13 type=inf04_phalanx")
    hit = "EE-AI 1250 p1 combat hit source=13 victim=22 x=7 y=4 hp=6 owner=2"
    worker = "EE-AI 1250 p2 next next.death unit=citizen x=7 y=4 id=22 killer=1:inf04_phalanx:s"
    death = "EE-AI 2030 p1 cp unit.death id=13 unit=inf04_phalanx killer=2:b_guard_tower_bronze:t"

    def test_reassignments_count_once_and_the_last_tick_is_exclusive(self):
        lines = self.opening + [self.release, self.march, self.swap, self.hit, self.worker,
                                log(1600, "push.sent id=7 n=1 members=13"), self.death]
        before, during, after = raid.service(lines, 1, 30, [1, 2, 3])
        self.assertIsNone(before["raid_end_ms"])
        self.assertEqual(before["deployed_again"], 0)
        self.assertEqual((during["raid_end_ms"], during["deployed_again"], during["dead"]), (1100, 1, 0))
        self.assertEqual((after["dead"], after["by_tower"], after["citizens"], after["deaths_inflicted"]),
                         (1, 1, 1, 1))

    def test_unconfirmed_kills_and_pre_breach_deaths(self):
        prior = "EE-AI 30 p1 cp unit.death id=12 unit=foot killer=2:foot:s"
        lines = self.opening + [prior, self.hit.replace("1250", "1249"), self.worker]
        row, = raid.service(lines, 1, 30, [3])
        self.assertEqual((row["standing"], row["dead"], row["deaths_inflicted"]), (1, 0, 0))

    def test_reject_ambiguous_or_impossible_histories(self):
        for lines in ([self.release, self.release], [self.march], [self.release.replace("sent=2", "sent=1")],
                      [self.release, self.march, self.swap, self.death, self.death],
                      [self.release, self.death.replace("2030", "1110").replace("id=13", "id=12"), self.march],
                      [self.release, self.march, self.swap, self.hit, self.worker, self.worker]):
            with self.subTest(lines=lines), self.assertRaises(ValueError):
                list(raid.service(self.opening + lines, 1, 30, [4]))

    def test_full_game_keeps_hits_and_checks_horizon_and_labels(self):
        with tempfile.TemporaryDirectory() as root:
            entry = Path(root) / "rngopen00" / "3"
            entry.mkdir(parents=True)
            (entry / "config.json").write_text('{"seeds":[3]}')
            lines = self.opening + [self.release, self.march, self.swap, self.hit, self.worker, self.death]
            (entry / "game.log").write_text("\n".join(lines) + "\n")
            row = dict(seed="3", seat="1", policy="open", count="0", end_ms="3030")
            with patch.object(raid.breach.panel.replay.copper, "read_result", return_value={"game_ms": 3030}):
                result, = raid.compare(Path(root), [row], 30, [3])
                self.assertEqual(result["citizens"], 1)
                for sample, period in (([], 3), ([row, row], 3), ([row], 4), ([row | {"end_ms": "3020"}], 3)):
                    with self.assertRaises(ValueError):
                        list(raid.compare(Path(root), sample, 30, [period]))


if __name__ == "__main__":
    unittest.main()
