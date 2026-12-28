"""A payment must be real, and a transfer must arrive with the original group."""
from pathlib import Path
from types import SimpleNamespace
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import march_support as support
from siege_escorts_tests import group


def note(t, msg):
    return f"EE-AI {t} p1 next next.print classic_lua fort.{msg} | f=3 w=4 s=5 g=8 i=9"


def payment(when=20):
    return [f"EE-AI {when} p1 next next.cmd train n=1 a=4028 b=1 result=ok | f=3 w=4 s=5 g=8 i=9",
            note(when, "next id=7 n=8 name=gun_siege04_catapult have=2 paid=3"),
            note(when, "prepaid name=gun_siege04_catapult age=3 paid=3 have=2 army=32")]


class Support(unittest.TestCase):
    def test_purchase(self):
        logs = [group(0), group(1)[:1]+payment()+group(1)[1:]]
        request, teams, n = support.rosters(logs, 1, 20, "fieldPair")
        self.assertEqual((request[0], n), (10, 1))
        self.assertEqual([r["guns"] for r, _ in teams], [0, 1])
        self.assertFalse(list(support.payments(logs[1], 2)))

    def test_rejected_order_and_unmatched_receipt(self):
        for i, old, new in ((0, "ok", "busy"), (0, "a=4028", "a=4029"), (0, "n=1", "n=2"),
                            (0, "cmd train", "cmd move"), (0, " 20 ", " 19 "), (1, "n=8", "n=7"),
                            (2, "paid=3", "paid=4"), (2, "army=32", "army=31"), (2, " p1 ", " p2 ")):
            data = payment()
            data[i] = data[i].replace(old, new)
            with self.assertRaises(ValueError):
                list(support.payments(data, 1))
        for lines in (payment()[:2], payment()[1:]):
            with self.assertRaises(ValueError):
                list(support.payments(lines, 1))

    def test_same_order_and_purchase_required(self):
        for a, b in ((group(), group()), (group(), payment(31)+group()),
                     (group(), payment()+group(suffix=" air")),
                     (group(), payment()+[line.replace("size=25", "size=24") for line in group()])):
            with self.assertRaises(ValueError):
                support.rosters([a, b], 1, 20, "fieldPair")

    def test_transfer_requires_the_original_units_and_same_departure(self):
        mark = note(30, "screen id=7 guns=1 foot=0 spare=6 close=4 add=4 threat=0 keep=2")
        old, new = group(foot=0), group(foot=4)
        _, teams, n = support.rosters([old, [mark]+new], 1, 30, "poolScreen")
        self.assertEqual((teams[0][0]["guns"], teams[1][0]["guns"], n), (1, 1, 4))
        for order, after in ((mark, group(foot=3)), (mark, group(2, 3)),
                             (mark, [line.replace("81", "71") for line in new]),
                             (mark, [line.replace(" 30 ", " 32 ") for line in new]),
                             (mark.replace("spare=6", "spare=5"), new),
                             (mark.replace("close=4", "close=3"), new),
                             (mark.replace("threat=0", "threat=1"), new)):
            with self.assertRaises(ValueError):
                support.rosters([old, [order]+after], 1, 30, "poolScreen")

    def test_lend_from_reserve(self):
        mark = note(30, "guards id=7 guns=1 foot=0 gap=8 spare=8 take=4").replace("fort.", "army.")
        old, new = group(1, 0), group(1, 4)
        _, teams, n = support.rosters([old, [mark] + new], 1, 30, "reserve")
        self.assertEqual((teams[1][0]["others"], n), (4, 4))
        for bad in ("gap=8", "spare=8"):
            with self.assertRaises(ValueError):
                list(support.reinforcements([mark.replace(bad, bad[:-1] + "2")], 1, "reserve"))
        self.assertFalse(list(support.reinforcements([mark.replace("take=4", "take=0")], 1, "reserve")))

    def test_use_only_the_last_completed_income_sample(self):
        a = {i: dict(ms=30000*i, gathered=10*i, workers=3*i, army=8, buildings=4, epoch=3) for i in range(5)}
        b = {i: r | dict(gathered=20*i) for i, r in a.items()}
        run = SimpleNamespace(game=(None, None, {2:b, 1:a}), seat=2)
        row = support.economy(run, 43000, 119999)
        self.assertEqual((row["before_ms"], row["after_ms"]), (30000, 90000))
        self.assertEqual((row["income"], row["enemy_income"]), (40, 20))
        self.assertEqual(row["workers_at_stop"], 9)
        a[3]["ms"] += 1
        with self.assertRaisesRegex(ValueError, "town clocks"):
            support.economy(run, 43000, 119999)


if __name__ == "__main__":
    unittest.main()
