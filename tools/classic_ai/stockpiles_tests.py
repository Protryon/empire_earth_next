"""Sanity checks for the full-game deposit and purchase adjustments."""
import csv
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import dispatch_panel as panel
import stockpiles as sp


def sample(seat, ms, wood, gold):
    row = dict(seat=seat, ms=ms, seconds=ms // 30000 * 30)
    for r in sp.duel.RESOURCES:
        row["stock_"+r] = {"wood": wood, "gold": gold}.get(r, 0)
        row[r] = 0 if ms < 30000 else 200
    return row


def player(wood, gold, stock):
    row = {"deposited_"+r: 0 for r in sp.duel.RESOURCES}
    return dict(row, deposited_wood=wood, deposited_gold=gold, deposited=wood+gold, stock=stock, military_cost=20)


def receipt(ms, seat, wood):
    fields = dict.fromkeys(sp.Spending.KINDS, "0/0/0/0/0")
    fields["boats"] = f"0/{wood}/0/0/0"
    return f"EE-AI {ms} p{seat} cp spend " + " ".join(f"{k}={v}" for k, v in fields.items())


class Stockpiles(unittest.TestCase):
    def test_category_totals_follow_the_selected_player_and_period(self):
        book = sp.Spending(30_100)
        records = [receipt(50, 1, 350), receipt(57, 2, 70),
                   receipt(30_000, 2, 60).replace("citizens=0/0/0/0/0", "citizens=80/10/0/0/0"),
                   receipt(30_120, 2, 100)]
        list(book.observe(records))
        summary = book.purchases(2)
        self.assertEqual(summary["paid_through_ms"], 30_000)
        self.assertEqual(summary["paid_boats"], 130)
        self.assertEqual(summary["paid_citizens"], 90)
        self.assertEqual(summary["paid_soldiers"], 0)
        self.assertEqual(sum(summary["paid_" + k] for k in book.KINDS), sum(book.totals[2].values()))

    def test_no_payments_is_distinct_from_zero_spending(self):
        book = sp.Spending(25_000)
        list(book.observe([receipt(60, 1, 0)]))
        self.assertEqual(book.purchases(1)["paid_boats"], 0)
        with self.assertRaisesRegex(ValueError, "no payments"):
            book.purchases(2)

    def setUp(self):
        tmp = TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.folder = Path(tmp.name)
        self.path = self.folder / "economy.csv"
        self.row = dict(seed=14, seat=2, policy="test", result="cap", sample_ms=30026,
                        deposit_net_advantage=50, **player(100, 50, 910),
                        **{"enemy_"+k: v for k, v in player(70, 30, 735).items()})
        self.samples = [
            sample("local", 57, 750, 100), sample("opponent", 57, 750, 100),
            sample("local", 30026, 705, 30), sample("opponent", 30026, 800, 110),
            sample("local", 60022, 750, 200), sample("opponent", 60022, 900, 300),
        ]
        self.write(self.samples)

    def write(self, rows):
        with self.path.open("w", newline="") as stream:
            writer = csv.DictWriter(stream, fieldnames=self.samples[0])
            writer.writeheader()
            writer.writerows(rows)

    def test_seat_two_scores_stock_at_common_sample_and_keeps_opening_reserve(self):
        r = sp.score(self.row, self.folder)
        self.assertEqual((r["stock_wood"], r["enemy_stock_wood"]), (800, 705))
        self.assertEqual((r["stored_wood"], r["enemy_stored_wood"]), (50, 0))
        self.assertEqual((r["deposits_less_stored_wood"], r["enemy_deposits_less_stored_wood"]), (100, 100))
        self.assertEqual((r["net_less_stored_wood"], r["net_without_wood"], r["net_less_stored"]), (0, 20, -10))
        self.assertEqual(r["relative_exchange_less_stored_wood"], 0)
        self.assertEqual(self.row["deposit_net_advantage"], 50)

    def test_reversing_seat_reverses_every_lead(self):
        row = dict(self.row, seat=1, deposit_net_advantage=-50)
        for k in self.row:
            if k.startswith("enemy_"):
                other = k.removeprefix("enemy_")
                row[k], row[other] = row[other], row[k]
        a, b = (sp.score(x, self.folder) for x in (self.row, row))
        for k in ("net_less_stored_wood", "net_without_wood", "net_less_stored", "relative_exchange_less_stored_wood"):
            self.assertEqual(a[k], -b[k])

    def test_stock_from_other_credits_cannot_erase_more_than_deliveries(self):
        row = dict(self.row, **player(5, 0, 910))
        r = sp.score(row, self.folder)
        self.assertEqual((r["stored_wood"], r["stored_gold"], r["deposits_less_stored_wood"]), (5, 0, 0))
        self.assertIsNone(r["relative_exchange_less_stored_wood"])

    def test_wrong_sample_or_wrong_game(self):
        for change in (dict(stock=800), dict(enemy_deposited=200), dict(sample_ms=30000),
                       dict(seat=3), dict(deposited_wood=201, deposited=251)):
            with self.assertRaises(ValueError):
                sp.score(dict(self.row, **change), self.folder)
        for rows in (self.samples[1:], self.samples + [self.samples[2]], self.samples[:3]):
            self.write(rows)
            with self.assertRaises(ValueError):
                sp.score(self.row, self.folder)

    def test_actual_payments_distinguish_missing_traces_and_late_orders(self):
        lines = [receipt(57, 2, 10), receipt(30026, 2, 7), receipt(30027, 2, 5)]
        book = sp.Spending(30026)
        self.assertEqual(list(book.observe(lines)), lines)
        r = book.summary(2)
        self.assertEqual((r["paid_wood"], r["paid_gold"], r["paid_through_ms"]), (17, 0, 30026))
        self.assertIsNone(r["enemy_paid_wood"])
        with self.assertRaises(ValueError):
            book.end = 70000
            book.summary(2)

    def test_missing_enabled_trace_or_invalid_resource_vector(self):
        book = sp.Spending(30026)
        list(book.observe(["EE-AI 56 p1 cp start exp=,deposits,spending,"]))
        with self.assertRaisesRegex(ValueError, "missing spending"):
            book.summary(1)
        with self.assertRaisesRegex(ValueError, "invalid spending"):
            list(book.observe([receipt(56, 2, 71).replace("boats=", "unrecognized=")]))

    def test_pairs_require_the_same_receipt_times(self):
        rows = [dict(last_sample_ms=30026)] * 2
        clocks = [({}, ([56, 30000], [570])), ({}, ([56, 30010], [570]))]
        with patch.object(panel.local_bank, "paired_folders", return_value=rows), \
                patch.object(panel, "full_game", side_effect=clocks), self.assertRaisesRegex(ValueError, "periods"):
            list(panel.score(self.folder, ("a", "b"), 14, {}))


if __name__ == "__main__":
    unittest.main()
