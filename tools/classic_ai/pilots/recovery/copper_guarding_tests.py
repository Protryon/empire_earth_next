from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_guarding as compare
from copper_frontier_tests import line


class Guard(unittest.TestCase):
    def test_engaged_guard_stays_inside_claim(self):
        order = line("aid.engaged id=12 town=14 n=18 here=50,75 there=70,70 home=50,50 cap=25")
        def check(entry):
            return list(compare.notes([entry], 1, "aid.engaged", 90, "brace"))
        self.assertEqual(check(order)[0]["town"], "14")
        for wrong in (order.replace("here=50", "here=51"), order.replace("70,70", "69,50"),
                      order.replace("home=50", "home=-1"), order.replace("n=18", "n=0")):
            with self.assertRaises(ValueError):
                check(wrong)

    def test_only_this_group_can_reject_a_distant_target(self):
        order = line("aid.farms id=12 units=7 x=70 y=72 enemies=5")
        chase = line("aid.range id=12 target=45 at=85,72 x=70 y=72", 110)
        def checked(rows):
            return list(compare.notes(rows, 1, "aid.farms", 90, "fieldlimit"))
        self.assertEqual(len(checked([order, chase])), 2)
        for bad in ([chase], [order, chase.replace("85,72", "82,72")],
                    [order, chase.replace("id=12", "id=13")]):
            with self.assertRaises(ValueError):
                checked(bad)
        with self.assertRaises(ValueError):
            list(compare.notes([order.replace("units=7", "units=1")], 1, "aid.farms", 90, "fieldforce"))

    def test_town_assignments_are_separate(self):
        events = [line(s) for s in [
            "army.aid id=18 town=17 units=7",
            "army.task id=19 mission=3 aid at=60,42 units=5",
            "army.task id=20 mission=1 town at=60,42 units=4",
            "aid.farms id=21 units=12 x=70 y=72 enemies=4",
            "aid.empty town=14 x=56 y=64"]]
        self.assertEqual(compare.changes(events, 1, 101),
                         dict(offered=1, sent=7, counter=1, empty=1, farm=1, covered=0))
        self.assertEqual(compare.changes(events, 1, 100)["offered"], 0)
        self.assertEqual(compare.changes(events, 2, 101)["counter"], 0)

    def test_late_choices_in_the_right_arm(self):
        label = "pool.cover"
        event = line(label+" id=12 n=7 target=30 class=enemy at=70,72")
        row, = compare.notes([event], 1, label, 99)
        self.assertEqual((row["ms"], row["target"]), (100, "30"))
        for origin in (None, 101):
            with self.assertRaises(ValueError):
                list(compare.notes([event], 1, label, origin))
        with self.assertRaises(ValueError):
            list(compare.notes([event], 1, None, 99))
        farm = line("aid.farms id=3 units=8 x=70 y=72 enemies=2")
        with self.assertRaises(ValueError):
            list(compare.notes([farm], 1, "aid.farms", 99))


if __name__ == "__main__":
    unittest.main()
