"""Check the retreat threshold and the identity of the first party in paired games."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import raid_exit


def info(**extra):
    fields = dict(own=100, front=97, enemy=180, buildings=31, close=1, near=510,
                  busy=20, engaged=19, home=0)
    return raid_exit.shares({k: str(v) for k, v in dict(fields, **extra).items()})


class Comparisons(unittest.TestCase):
    def test_equality_is_not_enough_to_withdraw(self):
        self.assertEqual(info()["fighting_turn"], 1)
        self.assertEqual(info()["same_turn"], 0)
        self.assertEqual(info()["distant_turn"], 1)
        self.assertEqual(info(close=2)["distant_turn"], 0)
        self.assertEqual(info(close=2)["building_turn"], 1)
        self.assertEqual(info(near=19, busy=19)["local_turn"], 0)

    def test_measurements_are_nested(self):
        for change in (dict(enemy=150), dict(close=32), dict(engaged=21), dict(home=2),
                       dict(front=110), dict(buildings=190), dict(near=15), dict(engaged=-1)):
            with self.assertRaises(ValueError):
                info(**change)

    @staticmethod
    def line(seat, ids):
        return (f"EE-AI 1300 p{seat} next next.print classic_lua party.sent id=5 n=3 phase=4 members={ids}"
                " | f=0 w=0 s=0 g=0 i=0")

    def test_separate_seats_and_split_roster(self):
        party = dict(group="5", members=3, at_ms=1300)
        records = [self.line(2, "1,2"), self.line(1, "6,7,8"), self.line(2, "3")]
        self.assertEqual(raid_exit.initial_roster(records, 2, party), ("1", "2", "3"))
        with self.assertRaises(ValueError):
            raid_exit.initial_roster(records + [self.line(2, "3")], 2, party)

    def replay(self, party, changed=1500):
        with TemporaryDirectory() as tmp:
            base = Path(tmp) / "past"
            folder = Path(tmp) / "trial" / "139"
            ref = dict(at_ms=1300, group=5, phase=4, sent=3, members=3, why="fled")
            data = [iter([ref]), iter([dict(ref, **party)])]
            a = [(1, {"ms": 1200}), (2, {"ms": changed}), (3, {"ms": 1600})]
            b = [a[0], (2, {"ms": changed, "change": 1}), a[2]]
            with (patch.object(raid_exit.arrivals, "source", return_value=({"candidate_seat": 2}, 139, 1200, 1600)),
                  patch.object(raid_exit.territory_rows, "control_folder", return_value=base),
                  patch.object(raid_exit.sim_oracle, "tick_lines", side_effect=[a, b]),
                  patch.object(raid_exit.game_log, "path_lines", return_value=[self.line(2, "8,9,10")]),
                  patch.object(raid_exit.raid_parties, "measure", side_effect=data)):
                return raid_exit.first(folder)

    def test_only_the_same_deployment(self):
        a, b = self.replay(dict(why="lost"))
        self.assertEqual((a["policy"], b["policy"], b["changed_ms"]), ("control", "trial", 1500))
        for change in (dict(at_ms=1400), dict(group=6), dict(sent=4), dict(why="cutoff")):
            with self.assertRaises(ValueError):
                self.replay(change)
        with self.assertRaises(ValueError):
            self.replay({}, changed=1250)


if __name__ == "__main__":
    unittest.main()
