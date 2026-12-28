from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import counter_windows as report


class Windows(unittest.TestCase):
    def test_observe_only_selected_markers(self):
        lines = [(4, "next next.print classic_lua counter.gold name=m seen=6 order=2"),
                 (5, "next next.print classic_lua counter.support name=m seen=8 order=3"),
                 (6, "next next.print classic_lua counter.screen group=2 guns=12 riders=4 walk=2"),
                 (7, "next next.print classic_lua counter.screening group=2 riders=4"),
                 (8, "counter.screen group=3"),
                 (9, "next next.print classic_lua counter.pick id=61 name=cav07 n=3")]
        self.assertEqual(list(report.selections(lines, "screen")),
                         [(6, dict(group="2", guns="12", riders="4", walk="2"))])
        self.assertEqual(list(report.selections(lines, "support")),
                         [(5, dict(name="m", seen="8", order="3"))])
        self.assertEqual(list(report.selections(lines, "gold")),
                         [(4, dict(name="m", seen="6", order="2"))])

        self.assertIn("pick", report.ACTIONS)
        self.assertEqual(list(report.selections(lines, "pick")),
                         [(9, dict(id="61", name="cav07", n="3"))])

    def test_first_choice_is_one_class_within_all_orders_of_its_role(self):
        first = "cav07_royal_cuirassier_sword"
        paid = [(ms, name, count, 1, "25") for ms, name, count in [
            (3, first, 2), (4, first, 3), (4, "cav09_imperial_cuirassier_sword", 2),
            (5, "inf08_musketeer", 1), (6, "cav07_carabineers_gun", 3),
            (7, "inf08_hand_cannoneer", 2), (8, "gun_siege07_basilisk_cannon", 2), (9, first, 2)]]
        self.assertEqual(report.orders(paid, 4, 9, first),
                         dict(same_class=3, foot=1, close=5, mounted=3, hand=2, guns=2))
        self.assertEqual(report.orders(paid, 4, 9, None)["same_class"], 0)


if __name__ == "__main__":
    unittest.main()
