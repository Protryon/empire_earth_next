"""Influence checks must never change the unit of replication or silently repair a missing pair."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_influence as checks


def rows(seq, *, metric="deposit_net_advantage"):
    for n, s, offsets in seq:
        for offset, v in enumerate(offsets):
            info = dict(seed=n, seat=s, offset=offset, roll_ms=30, sample_ms=70, draws="12" if offset else "")
            yield dict(info, policy="home", order_ms=None, **{metric: 1000})
            yield dict(info, policy="case", order_ms=40 if v else None, **{metric: 1000+v})


def stats(seq, metric="deposit_net_advantage"):
    sample = dict(checks.read_pairs(rows(seq, metric=metric), "home", "case"))
    return checks.totals("case", sample, metric)


class Influence(unittest.TestCase):
    def test_a_single_extreme_swings_the_mean_but_not_the_median(self):
        r = stats([(1, 1, [-120, 20]), (2, 2, [10, 10]), (3, 2, [10, 0])])
        self.assertEqual((r["mean"], r["median_map"], r["median_pair"]), (-11.6667, 5, 10))
        self.assertEqual((r["acted_pairs"], r["acted_maps"], r["median_acted"]), (5, 3, 10))
        self.assertEqual((r["pair_test"], r["map_test"]), ("flip", "flip"))
        self.assertEqual((r["pair_high_without"], r["map_high_without"]), ("1/p1/+0", 1))

    def test_tie_is_not_a_reversal(self):
        r = stats([(1, 1, [1, 0]), (2, 2, [0, 0])])
        self.assertEqual((r["median_pair"], r["median_acted"], r["pair_test"], r["map_test"]), (0, 1, "tie", "tie"))
        quiet = stats([(1, 1, [0, 0]), (2, 2, [0, 0])])
        self.assertIsNone(quiet["median_acted"])
        self.assertEqual(quiet["pair_test"], "zero")

    def test_each_map_and_each_seat_retain_their_weight(self):
        cases = {}
        for panel in ([(1, 1, [0, 40]), (1, 2, [0, 0])], [(2, 1, [4, 4, 4, 4]), (2, 2, [4, 4, 4, 4])]):
            cases.update(checks.read_pairs(rows(panel), "home", "case"))
        r = checks.totals("case", cases, "deposit_net_advantage")
        self.assertEqual((r["mean"], r["pair_low"], r["pair_high"]), (7, 2, 12))
        self.assertEqual((r["weakest"], r["neutral_high"]), (2, 7))
        loss = stats([(1, 1, [0, 20]), (2, 2, [0, 4])], "land_combat_deaths")
        self.assertEqual(loss["weakest"], 12)

    def test_reject_different_times_draws_and_duplicate_or_missing_records(self):
        data = list(rows([(1, 1, [10, 4])]))
        with self.assertRaisesRegex(ValueError, "unbalanced"):
            list(checks.read_pairs(data + list(rows([(2, 1, [4])])), "home", "case"))
        for bad in (data[:-1], data+[data[0]], data[:-1]+[dict(data[-1], draws="93")],
                    data[:-1]+[dict(data[-1], sample_ms=77)]):
            with self.assertRaises(ValueError):
                list(checks.read_pairs(bad, "home", "case"))

    def test_early_opening_needs_matching_draw_counts_but_can_shift_copper(self):
        data = list(rows([(1, 1, [10, 4])]))
        data[1].update(order_ms=5, roll_ms=38)
        data[3].update(order_ms=5, roll_ms=38, draws="98")
        self.assertEqual(len(dict(checks.read_pairs(data, "home", "case", "launch_90"))), 2)
        data[3]["draws"] = ""
        with self.assertRaises(ValueError):
            list(checks.read_pairs(data, "home", "case", "launch_90"))

    def test_old_favorite_does_not_use_the_within_policy_order_column(self):
        self.assertTrue(checks.intervention("riders", {}, dict(rolled="mace", used="horse")))
        self.assertFalse(checks.intervention("riders", {}, dict(rolled="horse", used="horse")))
        self.assertIsNone(checks.intervention("maps", {}, {}))


if __name__ == "__main__":
    unittest.main()
