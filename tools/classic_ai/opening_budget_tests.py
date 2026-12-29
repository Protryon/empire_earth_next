from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import opening_budget as budget


def census(at, stock=80):
    return (f"EE-GAME {at} p1 sample epoch=2 citizens=101 boats=9 army=35 "
            f"stock=1/2/3/4/{stock} gather=24/18/7/15/17")


def pay(at, soldiers=30):
    return f"EE-AI {at} p1 cp spend " + " ".join(
        f"{k}=0/0/0/5/{soldiers if k == 'soldiers' else 0}" for k in budget.PURPOSES)


class Opening(unittest.TestCase):
    def test_use_credited_iron_and_leave_the_balance_visible(self):
        lines = [census(56), pay(100), "EE-AI 111 p1 - deposit res=6 amount=45 carried=30",
                 "EE-AI 143 p1 - deposit res=5 amount=70 carried=70",
                 "EE-AI 161 p2 - deposit res=6 amount=50 carried=50",
                 pay(2700000, 10), census(2700050, 90), census(3600024, 85)]
        data = budget.observe(lines, 4000000)
        first = data[1, 45]
        self.assertEqual((first["workers"], first["iron_crew"], first["army"]), (92, 17, 35))
        self.assertEqual((first["delivered"], first["soldiers"], first["growth"], first["residual"]),
                         (45, 30, 10, 5))
        self.assertEqual(data[1, 60]["spent"], 40)
        self.assertEqual(data[1, 60]["residual"], 0)

    def test_require_spending_and_one_census(self):
        with self.assertRaisesRegex(ValueError, "spending"):
            budget.observe([census(30), census(2700030)], 3000000)
        with self.assertRaisesRegex(ValueError, "duplicate"):
            budget.observe([census(30), pay(45), census(2700030), census(2700031)], 3000000)

    def test_only_compare_shared_minutes(self):
        lines = [census(56), pay(400), census(2700056), census(3600021)]
        a, b = (budget.observe(lines, end) for end in (3700000, 3600021))
        rows = list(budget.paired(51401, 1, a, b))
        self.assertEqual([(r["policy"], r["minute"]) for r in rows], [("previous", 45), ("current", 45)])


if __name__ == "__main__":
    unittest.main()
