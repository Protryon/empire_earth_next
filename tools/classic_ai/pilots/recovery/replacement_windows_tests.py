"""Protect role counts, accepted payments, and time alignment of replacement comparisons."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import replacement_windows as report
from artillery_windows_tests import GUN, RECEIPT, line


class Replacements(unittest.TestCase):
    def test_roles_follow_actual_soldiers(self):
        expected = {
            "gun_artillery08_bombard": "guns", GUN: "guns", "inf04_phalanx": "foot",
            "cav06_knight": "riders", "cav05_persian_cavalry": "other", "citizen": "workers",
        }
        for name, role in expected.items():
            with self.subTest(name=name):
                self.assertEqual(report.role(name), role)

    def test_training_records_only_accepted_units_in_seat(self):
        partial = RECEIPT.replace("b=1", "b=4").replace("n=1", "n=2")
        lines = [line(1, RECEIPT, 2), line(2, RECEIPT.replace("=ok", "=busy")),
                 line(3, partial), line(4, RECEIPT), line(8, RECEIPT)]
        orders = list(report.training(lines, 1, 6))
        self.assertEqual(orders, [(3, GUN, 2, 96, "abcd"), (4, GUN, 1, 96, "abcd")])
        self.assertEqual(report.summarize(orders, 3, 4)["paid_guns"], 2)

    def test_same_call_or_new_producer(self):
        order = (51, GUN, 1, 9, "abc")
        self.assertEqual(report.decision([order], [order]), (None, ("", "")))
        changed = (51, GUN, 1, 10, "def")
        self.assertEqual(report.decision([order], [changed]), (51, (GUN, GUN)))
        self.assertEqual(report.decision([order, order], [order]), (51, (GUN, "")))

    def test_first_different_call_only(self):
        early = (50, "citizen", 1, 9, "abc")
        late = (55, GUN, 1, 9, "abc")
        self.assertEqual(report.decision([late], [early, late]), (50, ("", "citizen")))
        self.assertEqual(report.decision([early, late], [late, early]), (50, ("citizen", "")))


if __name__ == "__main__":
    unittest.main()
