"""Anchor gun counts to the first order or tick that differs in the two games."""
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import artillery_supply as report
from artillery_windows_tests import EXTRA, GUN, RECEIPT, line


class Supply(unittest.TestCase):
    def test_order_may_precede_tick_and_only_one_game_may_issue_it(self):
        with tempfile.TemporaryDirectory() as tmp:
            folders = [Path(tmp) / str(i) for i in (1, 2)]
            for n, path in enumerate(folders):
                path.mkdir()
                (path / "ticks").write_bytes(b"CT ms=1 a\nCT ms=11 " + str(n).encode() + b"\nCT ms=21 a\n")
            other = line(2, RECEIPT, 2)
            self.assertEqual(report.compare(folders, ([other], [line(4, RECEIPT)]), 1, 21),
                             (4, ("", RECEIPT.split("cmd ")[1])))
            self.assertEqual(report.compare(folders, ([], [line(14, RECEIPT)]), 1, 21)[0], 11)
            self.assertEqual(report.compare([folders[0]] * 2, ([], []), 1, 21), (None, ("", "")))

    def test_count_receipts_from_divergence_until_exclusive_end(self):
        lines = [line(ms, body) for ms in (1, 5, 300005, 300006) for body in (RECEIPT, EXTRA)]
        with patch.object(report.guns, "catalog", return_value={4028: GUN}), \
             patch.object(report.guns.stops.town, "window", return_value={"exchange": 21}):
            row = dict(report.measures(lines, 1, 5, 300006, {}))
            self.assertEqual(row["first_extra"], 5)
            self.assertEqual(row["ordered_300"], 1)
            self.assertEqual(row["extra_end"], 2)
            self.assertEqual(row["exchange_300"], 21)
            self.assertNotIn("ordered_600", row)
            only_before = dict(report.measures(lines, 1, 6, 300005, {}))
            self.assertIsNone(only_before["first_extra"])
            self.assertEqual(only_before["extra_end"], 0)


if __name__ == "__main__":
    unittest.main()
