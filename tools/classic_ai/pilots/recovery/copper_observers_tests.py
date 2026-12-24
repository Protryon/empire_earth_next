import pathlib
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from copper_frontier_tests import line
import copper_observers as watch


class ObserverTests(unittest.TestCase):
    def test_use_transfer_time_and_replacement_id_for_departing_group(self):
        lines = [line("party.sent id=4 n=2 phase=2 members=17,25"),
                 line("party.swap id=4 old=17 new=49", 125)]
        party = dict(group="4", members=2, at_ms=100, duration_ms=50, why="fled")
        observations = [dict(old="49", at=t, ms=170) for t in (120, 125, 151, 201)]
        with patch.object(watch.pursuit.forces.sorties, "parties", side_effect=[[party], []]):
            rows = list(watch.attach_party(observations, lines, 1, 200))
        self.assertEqual([r["role"] for r in rows], ["other", "raid", "other"])
        self.assertEqual(rows[1]["outcome"], "fled")

    def test_confirm_route_and_count_soldiers_once(self):
        note = line("aid.route id=4 town=12 n=16 from=50,70 post=50,75 to=80,110 home=50,70")
        order = line("army.aid id=4 town=12 units=16")
        row, = watch.dispatches([order, note, order], 1)
        self.assertEqual((row["origin"], row["journey"]), (0, 50))
        for rows in ([note], [note, note], [note, order.replace("16", "1")]):
            with self.assertRaises(ValueError):
                list(watch.dispatches(rows, 1))

    def test_incoming_changes_on_both_sides_even_if_reported_later(self):
        pair = "old=16777245 new=33554479 at=98 class=inf02_spearman"
        left = watch.ownership([line("temple.swap "+pair)], 1)
        receipt = line("temple.receive "+pair+" x=50 y=50 home=50,60", 102, 2)
        report = line("temple.swap "+pair, 102, 2)
        right = watch.ownership([report, receipt], 2)
        row, = watch.mirror(left, right, 1)
        self.assertEqual((row["ms"], row["distance_home"]), (102, 10))
        for bad in ({}, watch.ownership([report], 2)):
            with self.assertRaises(ValueError):
                list(watch.mirror(left, bad, 1))
        for bad in ([receipt], [report, receipt, receipt], [report, report]):
            with self.assertRaises(ValueError):
                watch.ownership(bad, 2)

    def test_tower_range_is_in_hundredths_of_a_tile(self):
        entry = "temple.tower old=2 new=3 at=89 x=7 y=6 id=9 d2=25 range=500"
        event = dict(old="2", new="3", at="89", ms=100, x="10", y="10")
        def check(s):
            row, = watch.towers([line(s)], 1, [event])
            return row["in_range"]
        self.assertTrue(check(entry))
        self.assertFalse(check(entry.replace("500", "499")))
        self.assertFalse(check(entry.replace("id=9 d2=25", "id=-1 d2=-1")))
        for bad in ("25", "89", "id=9"):
            with self.assertRaises(ValueError):
                check(entry.replace(bad, "id=-1" if bad == "id=9" else "27"))


if __name__ == "__main__":
    unittest.main()
