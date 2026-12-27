"""Check the paired map weights in the Classic exchange retrospective."""
from collections import Counter
import csv
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import exchange_panels as scan


def game(seed, seat=1, offset=0, **overrides):
    row = dict.fromkeys(scan.REQUIRED, "0")
    row.update(seed=str(seed), seat=str(seat), offset=str(offset), deposited="100", enemy_deposited="100",
               military_cost="20", enemy_military_cost="20", sample_ms="1234", result="cap", policy="home")
    row.update(overrides)
    return row


class Retrospective(unittest.TestCase):
    def test_balance_each_map_then_each_seat(self):
        a = [game(5), game(5, offset=1), game(5, 2), game(6)]
        b = [dict(row, military_exchange=str(d), enemy_military_cost=str(d+20))
             for row, d in zip(a, [30, 50, 0, -10])]
        stats = scan.compare(a, b[::-1], 2)
        self.assertEqual((stats["maps"], stats["games"]), (2, 4))
        # Seat means on 5 are 40 and 0. Its effect is 20 and 6 gives -10.
        for k in ("raw", "relative"):
            self.assertEqual(stats[k+"_mean"], 5)
            self.assertEqual(stats[k+"_median"], 5)
            self.assertEqual(stats[k+"_omit_best"], -10)
            self.assertEqual(stats[k+"_omit_worst"], 20)
            self.assertEqual((stats[k+"_up"], stats[k+"_down"]), (1, 1))

    def test_changes_sign_only_for_strategy(self):
        a = [game(1), game(2)]
        b = [dict(row, deposited="200", military_cost="30", military_exchange="-10") for row in a]
        stats = scan.compare(a, b, 2)
        self.assertEqual(stats["raw_mean"], -10)
        self.assertAlmostEqual(stats["relative_mean"], 20 / 3)

    def test_correct_clocks_and_roles(self):
        a = [game(1), game(2)]
        for changes, error in ((dict(sample_ms="2222"), "clocks"), (dict(roll_ms="13"), "clocks"),
                               (dict(offset="1"), "games"), (dict(seat="2"), "games"),
                               (dict(deposited="0"), "zero"), (dict(enemy_military_cost="55"), "mismatch"),
                               (dict(result=""), "result"), (dict(workers=""), "measurement")):
            with self.subTest(changes=changes), self.assertRaisesRegex(scan.Unpaired, error):
                scan.compare(a, [a[0], dict(a[1], **changes)], 2)
        # Arm-specific timeout observations can differ after the common cutoff.
        self.assertEqual(scan.compare(a, [a[0], dict(a[1], cap_sample_ms="2345")], 2)["raw_mean"], 0)
        with self.assertRaisesRegex(scan.Unpaired, "duplicate"):
            scan.compare(a, a + a, 2)
        with self.assertRaisesRegex(scan.Unpaired, "few maps"):
            scan.compare(a, a, 3)

    def test_historical_subpanels_are_kept_apart(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            with (root / "runs.csv").open("w") as stream:
                writer = csv.DictWriter(stream, fieldnames=[*game(1), "panel", "trial"])
                writer.writeheader()
                for section in ("low", "high"):
                    for name in ("original", "first", "second"):
                        for seed in (4, 5):
                            writer.writerow(game(seed, panel=section, trial="wall", policy=name))
            counts = Counter()
            rows = list(scan.panels(root, 2, counts))
            self.assertEqual(counts, {"paired": 4})
            self.assertEqual([r["candidate"] for r in rows], ["first", "second"]*2)
            self.assertEqual([r["panel"] for r in rows], ["low", "low", "high", "high"])
            self.assertTrue(all(r["reference"] == "original" for r in rows))


if __name__ == "__main__":
    unittest.main()
