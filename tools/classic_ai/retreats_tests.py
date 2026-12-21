"""Follow only workers omitted from the first changed retreat."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from pilots.recovery import retreats


def order(ms, *workers):
    return dict(ms=ms, result="ok", x=8, y=7, pulled=len(workers), workers=list(workers))


class RetreatsTests(unittest.TestCase):
    def test_full_games_follow_only_the_changed_seat_to_the_shared_cutoff(self):
        position = dict(seed=8, first_sample_ms=1, last_sample_ms=1900)
        pairs = dict(control=(position, "base"), trial=(position, "second"))
        kept = dict(n="2", kept="1", x="8", y="7")
        reports = [(dict(evacuations=[order(20, 2)]), [(20, kept)], [(50, 3, 15)]),
                   (dict(evacuations=[order(20, 2, 3)]), [], [(50, 2, 15)])]
        with patch.object(retreats, "paired_positions", return_value=[(2, pairs)]), \
                patch.object(retreats, "observe", side_effect=reports) as observe:
            row, = retreats.compare_games([], [8], [])
        self.assertEqual([c.args for c in observe.call_args_list], [("second", 2, 1900), ("base", 2, 1900)])
        self.assertEqual((row["seat"], row["policy"], row["followed_ms"]), (2, "trial", 1880))
        self.assertEqual((row["control_delivered"], row["delivered"]), (0, 15))

    def test_cohort_requires_the_same_decisions_before_the_first_change(self):
        control = dict(evacuations=[dict(order(10, 2, 3), before_death=0), order(20, 2, 3, 5)])
        trial = dict(evacuations=[dict(order(10, 2, 3), before_death=1), order(20, 5)])
        change = dict(n="3", kept="2", x="8", y="7")
        self.assertEqual(retreats.cohort(control, trial, 20, change), {2, 3})
        trial["evacuations"][1] = dict(ms=20, result=None, pulled=0)
        self.assertEqual(retreats.cohort(control, trial, 20, dict(change, kept="3")), {2, 3, 5})
        trial["evacuations"][0]["x"] = 7
        with self.assertRaisesRegex(ValueError, "already differed"):
            retreats.cohort(control, trial, 20, change)

    def test_cohort_rejects_swapped_members_and_unconfirmed_moves(self):
        control = dict(evacuations=[order(20, 2, 3, 5)])
        for last in (order(20, 6), dict(order(20, 5), result="refused"), dict(order(20, 5), y=8),
                     order(20, 2, 3), dict(order(20, 5), workers=None)):
            with self.subTest(last=last), self.assertRaises(ValueError):
                retreats.cohort(control, dict(evacuations=[last]), 20, dict(n="3", kept="2", x="8", y="7"))

    def test_follow_keeps_deaths_to_cutoff_and_deliveries_to_five_minutes(self):
        report = dict(casualties=[dict(worker=2, ms=30100), dict(worker=3, ms=330000), dict(worker=4, ms=200)],
                      evacuations=[order(100, 2, 3), order(101, 2, 4), order(300100, 3), order(300101, 3)])
        loads = [(100, 2, 15), (300, 4, 20), (500, 3, 12), (300100, 3, 11), (300101, 3, 14)]
        self.assertEqual(retreats.follow(report, loads, {2, 3}, 100, 330000),
                         dict(dead_30s=1, dead=2, carriers=1, delivered=23, later_selections=2))
        self.assertEqual(retreats.follow(report, [], {2, 3}, 100, 29000),
                         dict(dead_30s=None, dead=0, carriers=None, delivered=None, later_selections=1))
        report["evacuations"][1]["workers"] = None
        with self.assertRaisesRegex(ValueError, "missing worker list"):
            retreats.follow(report, loads, {2, 3}, 100, 330000)


if __name__ == "__main__":
    unittest.main()
