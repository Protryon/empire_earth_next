"""Comparison through the first complete observation after an extra order."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from copper_training_windows import compare

HOUR = 3600000


def fixture():
    games, orders, land = [], [], []
    for seed in (11, 12):
        for policy in ("home", "measured"):
            active = seed == 11 and policy == "measured"
            k = dict(seed=seed, seat=1, offset=0, policy=policy, sample_ms=HOUR*3//2)
            games.append(dict(k, roll_ms=2400000, draws="", order_ms=HOUR-1000 if active else "",
                              dark_ms=HOUR+30000 if active else ""))
            if active:
                orders.append(dict(k, age=3, ms=HOUR-1000))
            for minute in (60, 75, 90):
                land.append(dict(k, minute=minute, view_ms=60000*minute-(100 if active else 3000),
                                 soldiers=minute, soldier_strength=1000, threat=600, views=30, outmatched=2,
                                 exposed=1, citizens_paid=4, raiders=5, push_units=6))
    return games, orders, land


def measure(games, orders, land):
    return list(compare(games, orders, land, "home", "measured", [0]))


class Comparisons(unittest.TestCase):
    def test_identical_clocks_and_censored_wait(self):
        a, b, c, d = measure(*fixture())
        self.assertEqual((a["paid"], b["paid"]), (0, 1))
        self.assertEqual((a["first_soldiers"], b["first_soldiers"]), (75, 75))
        self.assertEqual((a["reached_ms"], a["waited_ms"]), ("", HOUR//2+1000))
        self.assertEqual((b["next_age"], b["waited_ms"]), ("dark", 31000))
        self.assertEqual((a["outmatched"], b["raiders"], b["citizens_paid"]), (6, 15, 12))
        self.assertEqual((c["first_ms"], c["first_power"], d["activated"], d["waited_ms"]), (None, None, 0, None))

    def test_payment_near_the_end(self):
        games, orders, land = fixture()
        orders[0]["ms"] = games[1]["order_ms"] = HOUR*3//2-20
        games[1]["dark_ms"] = ""
        a, b = measure(games, orders, land)[:2]
        self.assertIsNone(a["minute"])
        self.assertIsNone(b["first_soldiers"])
        self.assertEqual(b["waited_ms"], 20)

    def test_reject_malformed(self):
        games, orders, land = fixture()
        for x, y, z in ((games, [], land), (games, orders*2, land), (games, orders, land[1:]),
                        (games, orders, land[:-1]), (games, orders, land*2)):
            with self.assertRaises(ValueError):
                measure(x, y, z)
        games[0]["dark_ms"] = HOUR-2000
        with self.assertRaises(ValueError):
            measure(games, orders, land)


if __name__ == "__main__":
    unittest.main()
