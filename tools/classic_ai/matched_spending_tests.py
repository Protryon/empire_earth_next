"""Regression tests for three-way spending comparisons."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import matched_spending as ledger


class MatchedSpending(unittest.TestCase):
    def setUp(self):
        tmp = TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.a, self.b = (Path(tmp.name) / label for label in ("a", "b"))
        for root in (self.a, self.b):
            mirror = root / "1-mirror"
            (mirror / "scripts").mkdir(parents=True)
            (mirror / "scripts" / "classic.lua").write_text("return {}")
            (mirror / "game.log").write_text("event\n")
            (mirror / "ticks").write_text("tick\n")

    def test_stored_resources_and_losses_have_distinct_costs(self):
        row = dict(deposited_food=90, deposited_wood=10, deposited_stone=0, deposited_gold=15,
                   deposited_iron=10, stored=25, land_combat_deaths=2, military_cost=30)
        self.assertEqual(ledger.after_losses(row, 50), dict(used=100, citizen_cost=100, after_losses=-30))
        with self.assertRaisesRegex(ValueError, "invalid"):
            ledger.after_losses(dict(row, stored=126), 50)
        with self.assertRaisesRegex(ValueError, "invalid"):
            ledger.after_losses(row, 0)

    def test_check_the_staged_reference_and_all_original_events(self):
        one, two = self.a / "1-mirror", self.b / "1-mirror"
        ledger.check_controls(one, two)
        for key in ("ticks", "game.log", "scripts/classic.lua"):
            same = (two / key).read_bytes()
            (two / key).write_bytes(b"mismatch")
            with self.assertRaises(ValueError):
                ledger.check_controls(one, two)
            (two / key).write_bytes(same)
        for root in (one, two):
            (root / "ticks").write_bytes(b"")
        with self.assertRaisesRegex(ValueError, "empty"):
            ledger.check_controls(one, two)

    def test_use_the_earliest_end_per_seat_and_an_optional_earlier_clock(self):
        def times(path):
            early = path.parent == self.b / "2-prior"
            return dict(last_seconds=240 if early else 600)

        def pairs(mirror, candidate, seed, prices, at_seconds, candidate_seat):
            return [dict(last_sample_ms=at_seconds * 1000)] * 2

        def buy(folder, row, seat, label, prices):
            return seat, label, row["last_sample_ms"], folder

        with patch.object(ledger.release, "read", times), patch.object(
                ledger.release.bank, "paired_folders", pairs), patch.object(ledger, "purchases", buy):
            a = list(ledger.compare(self.a, self.b, 55, {}))
            b = list(ledger.compare(self.a, self.b, 55, {}, seconds=120))
        self.assertEqual([x[2] for x in a], [600000] * 3 + [240000] * 3)
        self.assertEqual([x[2] for x in b], [120000] * 6)
        self.assertEqual(a[3:], [(2, "reference", 240000, self.a / "1-mirror"),
                                (2, "first", 240000, self.a / "2-prior"),
                                (2, "second", 240000, self.b / "2-prior")])

    def test_even_one_sample_offset_is_a_mismatch(self):
        with patch.object(ledger.release, "read", return_value=dict(last_seconds=300)), patch.object(
                ledger.release.bank, "paired_folders", return_value=[
                    dict(last_sample_ms=299999), dict(last_sample_ms=300000)]):
            with self.assertRaisesRegex(ValueError, "inconsistent sample clocks"):
                list(ledger.compare(self.a, self.b, 55, {}))


if __name__ == "__main__":
    unittest.main()
