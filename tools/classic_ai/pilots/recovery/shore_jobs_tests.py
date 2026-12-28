"""A retained tree stays distinct from a new order in coastal job reports."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import shore_jobs as jobs
from cutter_cover_tests import line
from inland_cutters_tests import command, note


class ShoreJobs(unittest.TestCase):
    def test_timing_and_duty_are_separate(self):
        from shore_contacts_tests import death

        lines = [death(8, 21, "farm"), line(10, note(22)), death(12, 22, "iron"),
                 death(14, 23).replace("id=23", "id=23 x=-10000 y=-10000"),
                 line(20001, note(24)), death(200001, 24), death(600010, 25, "gold"),
                 death(600011, 26, kind="inf04_phalanx")]
        arm = {10: {22: ("inland", 345)}, 20001: {24: ("inland", 345)}}
        r = jobs.naval_losses(lines, 2, 700000, arm, 10)
        self.assertEqual([r["ship_" + k] for k in ("farm", "iron", "gold", "wood", "other")], [1, 1, 1, 1, 0])
        self.assertEqual([r["ship_" + k] for k in ("before", "during", "after", "inland")], [1, 2, 1, 1])
        self.assertEqual(jobs.naval_losses(lines, 2, 600010, arm, None)["ship_after"], 0)

    def test_keep_and_move(self):
        keep = line(110, note(17).replace("cutters.inland", "cutters.keep"))
        events = [line(110, command(15)), line(110, note(15)), keep]
        self.assertEqual(jobs.orders(events, 2, 500), {110: {15: ("inland", 345), 17: ("keep", 345)}})
        self.assertEqual(jobs.orders(events, 1, 500), {})
        for extra in (keep, line(110, note(15).replace("inland", "keep")),
                      line(111, note(18).replace("inland", "keep"))):
            with self.assertRaises(ValueError):
                jobs.orders(events + [extra], 2, 500)

    def test_changed_workers_and_clock(self):
        home = ("home", None)
        old = {100: {1: home, 2: home}, 40000: {3: home}}
        new = {100: {1: home, 2: home}, 40000: {2: home, 3: home}}
        neither = [set(), set()]
        self.assertEqual(jobs.decision([old, new], neither), (40000, 40000))
        self.assertEqual(jobs.decision([old, old], neither), (None, None))
        self.assertEqual(jobs.decision([{}, old], neither), (100, 100))
        self.assertEqual(jobs.decision([new, old], [{(111, 1, 100)}, set()]), (100, 111))
        with self.assertRaises(ValueError):
            jobs.decision([new, old], [{(111, 43, 100)}, set()])

    def test_same_people_different_orders(self):
        self.assertEqual(jobs.decision([{1: {2: ("keep", 4)}}, {1: {2: ("inland", 4)}}], [set(), set()]),
                         (1, 1))


if __name__ == "__main__":
    unittest.main()
