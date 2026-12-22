"""Test links from a spending allowance to an actual order."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import budget_orders as orders


def line(ms, message, seat=2, stock=(300, 80, 75)):
    return f"EE-AI {ms} p{seat} next {message} | f={stock[0]} w=300 s=30 g={stock[1]} i={stock[2]}"


def target(ms, resource):
    return line(ms, f"next.print classic_lua budget.target from=2 due=100 slow={resource}")


def offer(ms, name="spear"):
    return line(ms, f"next.print classic_lua budget.offer class={name} n=1 draw=food floor=200/80/45")


def training(ms, name=3, **kwargs):
    return line(ms, f"next.cmd train n=1 a={name} b=1 result=ok", **kwargs)


def count(lines):
    row, = orders.purchases(lines, 2, {"3": "spear", "2": "citizen"})
    return row


class Orders(unittest.TestCase):
    def test_costs_and_changing_limiter(self):
        row = count([target(10, "gold"), offer(10), training(10, seat=1),
                     training(10, stock=(240, 80, 45)), target(12, "iron"),
                     offer(12, "citizen"), training(12, 2, stock=(250, 80, 75)),
                     line(75, "next.cmd research a=4 result=ok"),
                     line(93, "next.cmd research a=3 result=ok")])
        self.assertEqual([row[k] for k in orders.KINDS], [110, 0, 30])
        self.assertEqual((row["targets"], row["offers"], row["citizens"], row["soldiers"]), (2, 2, 1, 1))
        self.assertEqual((row["spent_limiter"], row["below_floor"], row["paid_ms"]), (0, 0, 93))

    def test_unaccepted_offer_never_matches_a_later_order(self):
        row = count([target(10, "gold"), offer(10), training(11), offer(20), training(20, 2),
                     offer(30), line(30, "next.cmd repair a=5 result=ok"), training(30),
                     offer(40), line(40, "next.cmd train a=3 result=busy"), training(40)])
        self.assertIsNone(row["paid_ms"])
        self.assertEqual((row["offers"], row["citizens"], row["soldiers"]), (4, 0, 0))

    def test_detect_charge_against_the_protected_metal(self):
        row = count([target(10, "gold"), offer(10), training(10, stock=(250, 79, 45))])
        self.assertEqual((row["spent_limiter"], row["below_floor"]), (1, 1))

    def test_need_target_and_at_most_one_allowance(self):
        for lines in ([offer(10)], [target(10, "gold"), offer(10), training(10), offer(10)]):
            with self.assertRaises(ValueError):
                count(lines)


if __name__ == "__main__":
    unittest.main()
