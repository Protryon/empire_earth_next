"""Verify conservation of the projected advance date and receipts for emergency defenders."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_pace as pace
from copper_relief_tests import BUY, RECEIPT, STOCK


def bundle(food, gold, iron):
    return pace.amounts(f"{food}/0/0/{gold}/{iron}")


class Budget(unittest.TestCase):
    def test_require_the_changed_order_even_after_an_ordinary_payment(self):
        guard = RECEIPT.replace(" age=1 ", " age=2 ")
        changed = guard.replace("army=3", "army=0")
        r = dict(sample_ms="100", order_ms="91", policy="backup", changed=BUY.split("next.cmd ")[1].split(" |")[0])
        old = [s.replace("91 p2", "89 p2") for s in (BUY, guard)]
        data = pace.first_change([*old, BUY, changed], 2, r)
        self.assertEqual(data["change_army"], 0)
        self.assertEqual(pace.first_change([], 2, dict(r, order_ms=None)), {})
        self.assertEqual(pace.first_change([BUY, guard], 2, dict(r, policy="garrison"))["change_army"], 3)
        for lines in ([*old], [BUY, guard], [changed], [BUY, changed, BUY, changed]):
            with self.assertRaises(ValueError):
                pace.first_change(lines, 2, r)
        with self.assertRaises(ValueError):
            pace.first_change([BUY, changed], 2, dict(r, changed=r["changed"].replace("2024", "3000")))

    def test_keep_last_metal(self):
        # Gold is five income periods away. Spending iron needs three.
        case = [bundle(2000, 100, 550), bundle(30, 0, 30), bundle(100, 50, 60), bundle(2100, 350, 700)]
        r = pace.comparison(*case)
        self.assertEqual((r["limiting"], r["extended"], r["periods"], r["refill"]),
                         ("gold", "food/iron", 5.0, 3.0))
        for index, new in [(0, bundle(2000, 300, 550)), (1, bundle(30, 1, 30)), (1, bundle(30, 0, 31)),
                           (1, bundle(30, 0, 800)), (2, bundle(100, 0, 60)), (2, bundle(0, 50, 60))]:
            other = case.copy()
            other[index] = new
            with self.assertRaises(ValueError):
                pace.comparison(*other)

    def test_ties_and_rounding(self):
        case = [bundle(2000, 100, 550), bundle(30, 0, 30), bundle(100, 50, 60), bundle(2000, 250, 700)]
        self.assertEqual(pace.comparison(*case)["refill"], 3.0)
        with self.assertRaises(ValueError):
            pace.comparison(*case[:-1], bundle(2000, 249, 700))
        for bad in ["1/2/3", "1/2/-1/3/4", "1/2/3/4/5/6"]:
            with self.assertRaises(ValueError):
                pace.amounts(bad)

    def test_charge_must_be_paid_in_same_update(self):
        guard = RECEIPT.replace(" age=1 ", " age=2 ")
        probe = ("EE-AI 91 p2 next next.print classic_lua relief.budget tech=2024 stock=1941/0/65/725/160 "
                 "cost=30/0/0/0/30 income=90/30/0/50/60 goal=1800/0/0/1125/450" + STOCK)
        def check(*lines):
            return list(pace.budgets(lines, 2, 100))
        row, = check(BUY, guard, probe)
        self.assertEqual((row["unit"], row["limiting"], row["extended"]), ("inf02_spearman", "gold", "iron"))
        self.assertFalse(row["earlier"])
        self.assertTrue(check(BUY, guard, probe.replace("1941/0/65", "1941/50/65"))[0]["earlier"])
        with self.assertRaises(ValueError):
            check(BUY, guard, probe.replace("/725/", "/775/"))
        for order in [probe.replace("91 p2", "92 p2"), probe.replace("i=130", "i=122"),
                      probe.replace("/50/60", "/50/120"), probe.replace("2024", "2044")]:
            with self.assertRaises(ValueError):
                check(BUY, guard, order)
        for lines in [(BUY, probe), (BUY, guard, probe, probe), (BUY, guard.replace("army=3", "army=4"), probe)]:
            with self.assertRaises(ValueError):
                check(*lines)


if __name__ == "__main__":
    unittest.main()
