"""Fold offsets inside a map and keep controls that experienced no decision change."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_field_panels as fields


def games():
    for seed, deltas in [("1", (80, 0, 0, 0)), ("2", (-4, -4, -4, -4)), ("3", (0, 0, 0, 0))]:
        for offset, delta in zip(("0", "1", "5", "10"), deltas):
            for arm in ("home", "trial"):
                yield (dict(panel="example", seed=seed, seat="2", offset=offset, policy=arm)
                       | dict.fromkeys(fields.OUTCOMES, str(100 + (delta if arm == "trial" else 0))))


class FieldPanelsTests(unittest.TestCase):
    def test_full_panel_preserves_unchanged_draws_and_maps(self):
        for record in fields.summarize(list(games()), "home", "trial"):
            self.assertEqual((record["pairs"], record["maps"], record["total"]), (12, 3, 64))
            self.assertAlmostEqual(record["average"], 64/12)
            self.assertEqual((record["median_map"], record["median_pair"]), (0, 0))
            self.assertEqual((record["positive_maps"], record["negative_maps"]), (1, 1))
            self.assertEqual((record["positive_pairs"], record["negative_pairs"]), (1, 4))

    def test_draws_and_maps_have_different_medians(self):
        rows = list(games())
        rows[-1]["workers"] = "120"
        record = next(r for r in fields.summarize(rows, "home", "trial") if r["metric"] == "workers")
        self.assertEqual((record["median_map"], record["median_pair"]), (5, 0))

    def test_incomplete_games_and_duplicates(self):
        rows = list(games())
        for broken in (rows[:-1], rows[2:], rows+[rows[0]]):
            with self.assertRaises(ValueError):
                list(fields.summarize(broken, "home", "trial"))


if __name__ == "__main__":
    unittest.main()
