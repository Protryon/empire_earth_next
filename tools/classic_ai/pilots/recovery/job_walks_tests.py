"""Test observations and the same workers' paired earnings."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import job_walks as jobs


class JobWalks(unittest.TestCase):
    swap = ("EE-AI 123 p1 next next.print classic_lua labor.walk kind=farm job=88 at=1,1 "
            "old=2 from=14,1 best=4 near=1,3 take=1")
    order = "EE-AI 123 p1 next next.cmd gather n=1 a=88 first=4 result=ok"

    def test_choice(self):
        row, = jobs.choices([self.swap, self.order], 1, 123)
        self.assertEqual((row["before"], row["after"], row["changed"], row["ok"]), (169, 4, True, True))
        old, = jobs.choices([self.swap.replace("take=1", "take=0"), self.order.replace("first=4", "first=2")], 1, 124)
        self.assertFalse(old["changed"])
        for bad in (self.swap.replace("14,1", "13,1"), self.swap.replace("1,3", "11,1"),
                    self.swap.replace("best=4", "best=2"), self.swap.replace("kind=farm", "kind=plot")):
            with self.assertRaises(ValueError):
                list(jobs.choices([bad, self.order], 1, 124))
        for bad in (self.order.replace("123", "124"), self.order.replace("88", "87"),
                    self.order.replace("n=1", "n=2"), self.order.replace("first=4", "first=2")):
            with self.assertRaises(ValueError):
                list(jobs.choices([self.swap, bad], 1, 124))

    def test_follow_both_workers(self):
        row, = jobs.choices([self.swap, self.order], 1, 123)
        load = "EE-AI 125 p1 - deposit unit=4 res=2 amount=15"
        lost = "EE-AI 126 p1 next next.death unit=citizen id=2 x=12 y=13 killer=2:enemy:s"
        records = [self.order, self.order.replace("first=4", "first=2"), load.replace("125", "122"),
                   load.replace("res=2", "res=4"), load.replace("unit=4", "unit=2"), load,
                   load.replace("unit=4", "unit=7"), load.replace("p1", "p2"), lost,
                   lost.replace("x=12 y=13", "x=-10000 y=-10000"), load.replace("125", "128")]
        self.assertEqual(jobs.follow(records, 1, 127, row, "new"),
                         dict(both=1, first_load=2, matching=15, pair_deposits=45, lost=1))
        with self.assertRaises(ValueError):
            jobs.follow(records[1:], 1, 127, row, "new")


if __name__ == "__main__":
    unittest.main()
