"""Check equal map weighting, independent floors and opening consistency."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_seats as seats


class Seats(unittest.TestCase):
    def setUp(self):
        self.rows = []
        for n in (1, 2):
            for s in (1, 2):
                for a in ("home", "trial"):
                    for i in (0, 1, 3):
                        # The first seat improves its worst score despite a loss on roll zero.
                        scores = (12, 1, 8) if a == "home" else (7, 10, 5)
                        if n == 2:
                            scores = (1, 1, 1)
                        index = 3 if a == "home" else 8
                        self.rows.append(dict(seed=n, seat=s, offset=i, policy=a, roll_ms=index,
                                              draws="/".join(str(index+j) for j in range(i)),
                                              sample_ms=n*100+s, score=scores[(0, 1, 3).index(i)]*s))

    def grouped(self, rows):
        return seats.maps(rows, "home", "trial", [0, 1, 3], mirrored=True)

    def test_computes_per_seat_min_before_average(self):
        result = seats.summarize(self.grouped(self.rows), "score", 200)
        self.assertEqual((2, 2, 3), tuple(result[k] for k in ("maps", "seats_per_map", "offsets")))
        self.assertEqual(result["mean"], 0.25)
        self.assertEqual(result["zero_mean"], -3.75)
        self.assertEqual(result["delta_min"], 3)
        self.assertEqual(result["delta_max"], -1.5)
        self.assertEqual((result["reversals"], result["positive_maps"]), (2, 1))
        self.assertEqual((result["mean_low"], result["mean_high"]), (0, 0.5))
        self.assertEqual((result["delta_min_omit_low"], result["delta_min_omit_high"]), (0, 6))
        self.assertEqual(result, seats.summarize(self.grouped(reversed(self.rows)), "score", 200))

    def test_counts_opposed_seats_separately(self):
        for r in self.rows:
            if r["seat"] == 2 and r["policy"] == "trial":
                r["score"] = 0
        self.assertEqual(seats.summarize(self.grouped(self.rows), "score", 10)["opposite_seats"], 1)

    def test_checks_within_seat_and_policy(self):
        for patch in (dict(sample_ms=9), dict(seat=3), dict(roll_ms=None),
                      dict(draws="2"), dict(draws="1/2/3")):
            with self.subTest(bad=patch), self.assertRaises(ValueError):
                self.grouped(self.rows[:-1]+[self.rows[-1] | patch])
        for rows in (self.rows[1:], self.rows[6:], self.rows+[self.rows[0]], self.rows[12:]):
            with self.assertRaises(ValueError):
                self.grouped(rows)

    def test_one_seat_or_one_roll(self):
        a = [r for r in self.rows if not r["offset"] and r["seat"] == r["seed"]]
        self.assertEqual(2, len(seats.maps(a, "home", "trial", [0])))
        with self.assertRaises(ValueError):
            seats.maps(a, "home", "trial", [0], mirrored=True)
        with self.assertRaises(ValueError):
            seats.maps(self.rows, "home", "trial", [0, 1, 3])
        b = [r | dict(roll_ms="", draws="") if r["policy"] == "trial" else r for r in self.rows]
        self.assertEqual(2, len(self.grouped(b)))

    def test_add_metals_before_selecting_the_worst_roll(self):
        for row in self.rows:
            row.update(deposited_gold=str(row["offset"]), deposited_iron=str(7-int(row["offset"])),
                       enemy_deposited_gold="2", enemy_deposited_iron="3")
        self.assertEqual(seats.value(self.rows[0], "enemy_metal"), 5)
        group = self.grouped(self.rows)
        self.assertEqual(seats.summarize(group, "metal", 20)["original_mean"], 7)

    def test_endpoints_use_full_budget_not_shared_sample(self):
        row = dict(result="cap", final_result="loss", bronze_ms="", got_bronze_ms="19")
        self.assertEqual([seats.value(row, k) for k in ("loss", "win", "cap", "bronze")], [1, 0, 0, 1])
        row["final_result"] = ""
        self.assertEqual(seats.value(row, "cap"), 1)
        row["final_result"] = "draw"
        self.assertEqual([seats.value(row, k) for k in ("draw", "cap", "win", "loss")], [1, 0, 0, 0])


if __name__ == "__main__":
    unittest.main()
