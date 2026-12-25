"""Check links between the game and window tables before joining independent panels."""
import csv
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import paired_tables as tables


class Reports(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.folder = Path(tmp.name)
        row = dict(seed=2, seat=1, offset=0, policy="base", order_ms="", sample_ms=600, minutes=5, seconds=0)
        self.rows = [row, row | dict(policy="trial", order_ms=220)]
        for suffix in [*tables.TABLES.values(), ".timing"]:
            self.write(suffix, self.rows)

    def write(self, suffix, rows):
        with (self.folder/("screen"+suffix+".csv")).open("w") as f:
            out = csv.DictWriter(f, fieldnames=list(self.rows[0]))
            out.writeheader()
            out.writerows(rows)

    def read(self):
        return tables.records(self.folder, "screen", {"timing": ".timing"})

    def test_tags_both_arms_without_mixing_policies(self):
        data = self.read()
        self.assertEqual([r["policy"] for r in data["combat"]], ["base", "trial"])
        self.assertEqual([r["test"] for r in data["timing"]], ["trial", "trial"])
        self.assertEqual(data["work"][0]["panel"], "screen")

    def test_empty_windows_are_permitted(self):
        self.write("-work.windows", [])
        self.assertEqual(self.read()["windows"], [])

    def test_rejects_missing_records_and_changed_keys(self):
        for suffix in [*tables.TABLES.values(), ".timing"]:
            for rows in (self.rows[:1], self.rows*2, [self.rows[0], self.rows[1] | dict(offset=1)]):
                self.write(suffix, rows)
                with self.assertRaises(ValueError):
                    self.read()
            self.write(suffix, self.rows)

    def test_cannot_pair_two_different_intervals(self):
        for suffix, key in (("-work.windows", "minutes"), ("-pressure", "seconds"), ("", "sample_ms")):
            self.write(suffix, [self.rows[0], self.rows[1] | {key: 1234}])
            with self.assertRaises(ValueError):
                self.read()
            self.write(suffix, self.rows)


if __name__ == "__main__":
    unittest.main()
