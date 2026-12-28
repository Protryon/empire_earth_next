"""Check that requests, cancellations and actual departures are different events."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import attack_plans as report


def command(at, verb, group, suffix="", **fields):
    return at, f"army.{verb} id={group}" + suffix, dict(id=str(group), **fields)


class LandPlans(unittest.TestCase):
    def test_late_release_may_never_move(self):
        request = dict(mission="2", size="4", slots="3", held="1")
        events = [command(30, "attack", 3, **request), command(30, "attack", 4, " navy", **request),
                  command(31, "release", 3, filled="2", cancelled="2"),
                  command(40, "attack", 6, **request)]
        rows = list(report.plans(events, {}, [(29, 6, 10), (30, 7, 12), (34, 7, 14)], 660030))
        self.assertEqual([r["group"] for r in rows], [3, 6])
        self.assertEqual([r["follow_11"] for r in rows], [1, 0])
        self.assertEqual([r["army"] for r in rows], [12, 14])
        self.assertEqual(rows[0]["cancelled"], 2)
        self.assertNotIn("sent", rows[0])

    def test_first_actual_members_only(self):
        events = [command(2, "attack", 3, mission="2", size="5", slots="5", held="0"),
                  command(4, "recall", 3), command(9, "returned", 3), command(10, "recall", 3)]
        teams = {(5, 3): {"9": "inf08_musketeer"}, (3, 3): {
            "1": "inf08_musketeer", "2": "gun_siege07_basilisk_cannon", "3": "cav07_royal_cuirassier_sword"}}
        row, = report.plans(events, teams, [], 10)
        self.assertEqual((row["sent"], row["line"], row["melee"], row["guns"]), (3, 1, 1, 1))
        self.assertEqual((row["march_ms"], row["wait_ms"], row["recall_ms"], row["returned_ms"]), (3, 1, 4, 9))
        self.assertIsNone(row["epoch"])
        with self.assertRaises(ValueError):
            report.plans(events, {(1, 3): {}}, [], 10)

    def test_unfilled_plan_and_inconsistent_size(self):
        self.assertFalse(list(report.plans([(1, "army.attack kind=0 target=2 none", {})], {}, [], 9)))
        with self.assertRaises(ValueError):
            report.plans([command(1, "attack", 2, mission="2", size="3", held="1", slots="1")], {}, [], 9)


if __name__ == "__main__":
    unittest.main()
