import sys
from pathlib import Path
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import forage_pairs as fp


def event(ms, seat, target, stock=50):
    return f"EE-AI {ms} p{seat} next next.cmd gather n=1 a={target} b=0 first=42 result=ok reason=none | f={stock}"


def samples():
    return {i: dict(ms=i*30000+56, epoch=0, gather_food=6 if i<20 else 12, gather_wood=3,
                    food=10*i, wood=5*i, stock_food=12*i, workers=18, army=1) for i in range(41)}


class Forage(unittest.TestCase):
    def test_first_command_either_seat_before_cutoff(self):
        left = [event(10, 1, 12), event(20, 2, 12), event(30, 1, 2)]
        right = [event(10, 1, 12, 0), event(20, 2, 15), event(30, 1, 2)]
        a, b = fp.first_change(left, right, 20)
        self.assertEqual((a["order_ms"], a["player"], a["target"], b["target"]), (20, 2, "12", "15"))
        self.assertEqual(fp.first_change(left, right, 19)[0]["action"], "")
        self.assertIsNone(fp.first_change(left, right[:1], 20)[1]["order_ms"])

    def test_food_and_age_arrival(self):
        result = fp.opening(samples(), {1:1000000, 2:2000000, 3:2000001}, 2000000)
        self.assertEqual((result["stone_ms"], result["copper_ms"], result["bronze_ms"]), (1000000, 2000000, None))
        self.assertEqual((result["low_crew_samples"], result["food_20"], result["gather_food_10"]), (4, 400, 12))
        self.assertEqual((result["wood_minutes"], result["food_minutes"]), (60, 181.5))

    def test_reject_short_or_resumed_openings(self):
        for field, key, value in (("epoch", 0, 1), ("ms", 8, 1)):
            data = samples()
            data[key][field] = value
            with self.assertRaises(ValueError):
                fp.opening(data, {}, 2000000)
        with self.assertRaises(ValueError):
            fp.opening(samples(), {}, 1200000)
        data = samples()
        del data[20]
        with self.assertRaises(ValueError):
            fp.opening(data, {}, 2000000)


if __name__ == "__main__":
    unittest.main()
