"""Clock, coverage and threshold checks for the age-saving comparisons."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_replacements as repl


class ReplacementTests(unittest.TestCase):
    def test_take_earlier_receipt_or_common_end(self):
        first = dict(ms="100", to="5")
        r = dict(start_ms="100", target="5", paid_ms="")
        self.assertEqual(repl.boundary(first, [r, r], 990000), 600100)
        self.assertEqual(repl.boundary(first, [r, r], 110), 110)
        self.assertEqual(repl.boundary(first, [r | dict(paid_ms="610"), r | dict(paid_ms="280")], 800), 280)
        for change in (dict(start_ms="90"), dict(target="6"), dict(paid_ms="100")):
            with self.assertRaises(ValueError):
                repl.boundary(first, [r, r | change], 800)

    def test_exclude_unobserved_intervals_and_exact_half_counts_as_ready(self):
        view = dict(power=100, threat=0, age=3)
        times = {t:view | dict(field=c) for t, c in [(0, 7), (30000, 8), (62000, 3), (90000, 4)]}
        r = repl.field(times, sorted(times), 16)
        self.assertEqual((r["covered_ms"], r["low_ms"], r["field"]), (58000, 43000, 4))
        few = repl.field(times, [], 16)
        self.assertEqual(few["covered_ms"], 0)
        self.assertIsNone(few["field"])

    def test_gap_summary_distinguishes_reached_army_from_missing_views(self):
        r = dict(epoch="4", gap_ms="300000", gap_start_army="20", gap_end_army="10")
        rows = [r, r | dict(epoch="3"), r | dict(gap_ms="1000"), r | dict(gap_end_army="11"),
                r | dict(gap_start_army="", gap_end_army="")]
        self.assertEqual(repl.gaps(rows), dict(requests=4, gaps=3, halved=1, gap_ms=901000))


if __name__ == "__main__":
    unittest.main()
