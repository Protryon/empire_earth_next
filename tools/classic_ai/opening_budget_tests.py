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

    def test_bonus_is_the_difference_between_credit_and_load(self):
        lines = [census(10), pay(100), "EE-AI 201 p1 - deposit res=5 amount=19 carried=15 bonus=0.25",
                 "EE-AI 210 p1 - deposit res=6 amount=18 carried=15 bonus=0.20",
                 "EE-AI 2700000 p1 - deposit res=6 amount=13 carried=10", census(2700056)]
        row = budget.observe(lines, 3000000)[1, 45]
        self.assertEqual((row["delivered_gold"], row["carried_gold"], row["bonus_gold"]), (19, 15, 4))
        self.assertEqual((row["delivered"], row["carried_iron"], row["bonus_iron"]), (18, 15, 3))

    def test_only_link_identifiable_off_map_citizens_to_received_orders(self):
        lines = [census(10), pay(100),
                 "EE-AI 400 p1 next next.cmd garrison n=2 a=10 first=100 result=ok",
                 "EE-AI 410 p1 next next.cmd garrison n=1 a=10 first=101 result=ok",
                 "EE-AI 420 p1 next next.cmd garrison n=1 a=11 first=102 result=busy",
                 "EE-AI 430 p2 next next.cmd garrison n=1 a=11 first=103 result=ok",
                 "EE-AI 440 p1 next next.death unit=citizen id=100 x=-10000 killer=-1:-:-",
                 "EE-AI 450 p1 next next.death unit=citizen id=101 x=12 killer=2:spear:41",
                 "EE-AI 460 p1 next next.death unit=citizen id=102 x=-10000 killer=-1:-:-",
                 "EE-AI 470 p1 next next.death unit=female_citizen id=103 x=-10000 killer=-1:-:-",
                 "EE-AI 480 p1 next next.death unit=boat id=104 x=35 killer=2:boat:50",
                 "EE-AI 490 p1 next next.death unit=citizen id=105 x=35 killer=-1:-:-",
                 "EE-AI 2700000 p1 next next.cmd garrison n=1 a=12 first=106 result=ok",
                 census(2700056), census(3600056)]
        records = budget.observe(lines, 4000000)
        row = records[1, 45]
        self.assertEqual((row["garrison_sites"], row["garrison_removals"],
                          row["other_removals"], row["workers_killed"]), (1, 1, 2, 1))
        self.assertEqual(records[1, 60]["garrison_sites"], 2)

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
