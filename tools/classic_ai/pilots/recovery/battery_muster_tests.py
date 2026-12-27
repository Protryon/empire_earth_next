"""Prove the recorded lineup separately from factory payments."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import battery_muster as report
from artillery_windows_tests import line
from artillery import BASILISK, BOMBARD


PAIR = (f"next next.print classic_lua fort.pair long={BOMBARD} quick={BASILISK} "
        "held=1 held_long=0 fast=2 far=3")
ATTACK = "next next.print classic_lua army.attack id=9 kind=0 mission=2 target=2 size=33"


class Muster(unittest.TestCase):
    def test_ignore_later_or_unrelated_formation(self):
        first = report.first_pair([line(1, PAIR, 2), line(2, PAIR), line(3, ATTACK)], 1, 10)
        self.assertEqual(first[0], 2)
        self.assertIsNone(first[2])
        self.assertIsNone(report.first_pair([line(2, PAIR)], 1, 2))
        values = report.muster(first, {(3, 9): {"8": BOMBARD}}, [], 10)
        self.assertNotIn("march_ms", values)

    def test_first_group_and_accepted_orders_are_independent(self):
        first = report.first_pair([line(2, PAIR), line(2, ATTACK)], 1, 10)
        teams = {(4, 6): {"14": BOMBARD}, (6, 9): {"13": BASILISK, "40": "inf08_musketeer"}}
        paid = [(1, BOMBARD, 1, 20, ""), (2, BASILISK, 1, 20, ""), (2, BOMBARD, 2, 20, ""),
                (5, BASILISK, 1, 30, ""), (6, BOMBARD, 1, 30, "")]
        result = report.muster(first, teams, paid, 10)
        self.assertEqual((result["orders"], result["factories"]), ("QBBQ", 2))
        self.assertEqual((result["members"], result["quick_sent"], result["bombards_sent"]), (2, 1, 0))
        self.assertEqual((result["request_ms"], result["observed_ms"], result["march_ms"]), (2, 4, 6))
        self.assertNotIn("march_ms", report.muster(first, teams, paid, 6))

    def test_ambiguous_departure_is_an_error(self):
        first = report.first_pair([line(2, PAIR), line(2, ATTACK)], 1, 10)
        with self.assertRaisesRegex(ValueError, "duplicate departure"):
            report.muster(first, {(3, 9): {}, (7, 9): {}}, [], 10)


if __name__ == "__main__":
    unittest.main()
