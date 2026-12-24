"""Check matching, equal treatment of maps and leave-one-out signs."""
from pathlib import Path
import csv
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_history as history


def panel(seats=(1,)):
    rows = []
    for n in range(8):
        for seat in seats:
            for policy in ("control", "trial"):
                change = (-80 if n == 0 and seat == 1 else 4) if policy == "trial" else 0
                row = dict.fromkeys(history.METRICS, 10)
                row.update(seed=n, seat=seat, policy=policy, first_sample_ms=100, last_sample_ms=900,
                           deposit_net_advantage=10 + change)
                rows.append(row)
    return rows


class History(unittest.TestCase):
    def test_single_draw(self):
        status, rows = history.match(panel(), "trial")
        self.assertEqual(status, "matched")
        r = history.compare(rows, "deposit_net_advantage")
        self.assertEqual((r["mean"], r["median_map"], r["median_pair"]), (-6.5, 4, 4))
        self.assertEqual((r["pair_test"], r["pair_high_without"], r["map_high_without"]), ("flip", "0/p1", 0))
        self.assertEqual((r["pair_high"], r["map_high"]), (4, 4))
        self.assertEqual(history.compare(rows, "army")["map_test"], "zero")

    def test_two_seats(self):
        _, rows = history.match(panel((1, 2)), "trial")
        r = history.compare(rows, "deposit_net_advantage")
        self.assertEqual(r["mean"], -1.25)
        self.assertEqual((r["pair_low"], r["pair_low_without"]), (-6.5, "0/p2"))
        self.assertEqual((r["pair_high"], r["map_low"]), (4, -2))
        # If only the trial with a large loss changes, removal can leave an exact tie.
        for a, b in rows:
            b["army"] += int(a["seed"] == 0 and a["seat"] == 1)
        self.assertEqual(history.compare(rows, "army")["pair_test"], "tie")

    def test_reject(self):
        def verdict(rows):
            return history.match(rows, "trial")[0]
        rows = panel()
        self.assertEqual(verdict(rows + rows[:1]), "multiple_windows")
        self.assertEqual(verdict(rows[1:]), "different_rosters")
        self.assertEqual(verdict(rows[2:]), "small")
        self.assertEqual(verdict(rows + panel((2,))[:2]), "uneven_seats")
        for k in ("first_sample_ms", "last_sample_ms"):
            self.assertEqual(verdict([dict(rows[0], **{k: 399})] + rows[1:]), "unmatched_clock")
        with self.assertRaises(ValueError):
            verdict(panel((3,)))

    def test_exclude_later_roll_studies_and_keep_sources_separate(self):
        with tempfile.TemporaryDirectory() as folder:
            base = Path(folder)
            rows = panel()
            for tag in ("first", "second", "roll_later"):
                with (base/f"classic_{tag}.csv").open("w", newline="") as f:
                    w = csv.DictWriter(f, fieldnames=rows[0])
                    w.writeheader()
                    w.writerows(rows)
            (base/"classic_aggregate.csv").write_text("seed,seat,metric\n")
            studies, results = history.historical(base)
            self.assertEqual([r["source"] for r in studies], ["classic_first.csv", "classic_second.csv"])
            self.assertEqual(len(results), 2 * len(history.METRICS))


if __name__ == "__main__":
    unittest.main()
