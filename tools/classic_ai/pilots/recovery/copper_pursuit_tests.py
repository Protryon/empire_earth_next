"""Check pool observations against the roster that really launched."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_pursuit as guard
from raid_parties_tests import launch, note


def sample():
    return [
        "EE-AI 2 p1 - deposit unit=8 res=5 amount=10",
        "EE-AI 2 p2 - deposit unit=9 res=5 amount=10",
        note(10, "classic_lua raid.read slot=1 id=4 actual=40 x=7 y=8 class=a order=attack to=8"),
        note(10, "classic_lua raid.read slot=3 id=5 actual=5 x=8 y=9 class=b order=attack to=8"),
        note(10, "classic_lua raid.check n=2 x=7 y=8 home=4,4 threat=0 army=20 foes=1"),
        note(10, "classic_lua raid.close id=8 x=6 y=7 class=inf02_sampson cat=soldier"),
        *launch(),
        note(11, "classic_lua party.swap id=9 old=4 new=40"),
    ]


class Pursuit(unittest.TestCase):
    def test_upgrade_and_a_gap_in_the_list(self):
        row, = guard.handoff(sample(), 2, 12)
        self.assertEqual((row["distance"], row["target_class"], row["active"]), (5, "inf02_sampson", 2))
        self.assertEqual((row["missing"], row["resolved"], row["unconfirmed"]), (1, 1, 0))
        earlier, = guard.handoff(sample(), 2, 10)
        self.assertEqual(earlier["unconfirmed"], 1)
        self.assertFalse(list(guard.handoff(sample(), 1, 10)))

    def test_unrelated_or_corrupt_observations(self):
        for i, old, new in [(0, "id=4", "id=40"), (1, "slot=3", "slot=4"), (2, "x=7", "x=8"),
                            (1, "actual=5", "actual=40"), (2, "foes=1", "foes=2")]:
            lines = sample()
            lines[i+2] = lines[i+2].replace(old, new)
            with self.assertRaises(ValueError):
                list(guard.handoff(lines, 2, 12))
        with self.assertRaises(ValueError):
            list(guard.handoff(sample()[:6], 2, 12))

    def test_claim_reach_and_no_target(self):
        row = ("classic_lua pool.trace gid=25 n=20 x=6 y=8 home=3,4 cap=5 target=9 "
               "class=a at=6,9 count=17 want=17 active=12 worker=0")
        lines = [note(1, row), note(2, row.replace("at=6,9", "at=-1,-1"))]
        a, b = guard.concentrations(lines, 2)
        self.assertEqual((a["outside"], a["distance"], a["unguarded"]), (1, 5, 1))
        self.assertEqual((b["outside"], b["to_distance"], b["unguarded"]), (0, None, 0))
        with self.assertRaises(ValueError):
            list(guard.concentrations([note(1, row.replace("n=20", "n=16"))], 2))


if __name__ == "__main__":
    unittest.main()
