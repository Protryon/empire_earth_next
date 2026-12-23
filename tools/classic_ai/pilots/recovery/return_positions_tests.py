"""Unit-level checks for the return of a Classic assault party."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import return_positions as rp


class Home(unittest.TestCase):
    begin = ("EE-AI 24 p2 next next.print classic_lua return.start id=5 home=30,40 n=5 "
             "near=1 town=1 away=3 low=1 missing=1 maxsq=901")
    end = ("EE-AI 28 p2 next next.print classic_lua return.end id=5 home=30,40 n=4 "
           "near=2 town=3 away=1 low=3 missing=0 maxsq=1000 | f=3")
    party = dict(at_ms=20, group="5", duration_ms=8, flee_ms=4, why="home", retreat="bled",
                 alive=5, sent=8, back=4, after_lost=1, after_killed=0)

    def test_distance_and_group_survival_are_different(self):
        records = rp.readings([self.begin, self.begin.replace("p2", "p1"), self.end,
                               self.end.replace("28 p2", "29 p2")], 2, 28)
        row, = rp.join([self.party, self.party | {"why": "cutoff"}], records)
        self.assertEqual((row["n"], row["town"], row["near"], row["away"]), (4, 3, 2, 1))
        self.assertEqual((row["missing_at_order"], row["missing"]), (1, 0))
        self.assertEqual((row["travel_ms"], row["low_at_order"], row["low"]), (4, 1, 3))

    def test_accounting(self):
        for bad in (self.end.replace("away=1", "away=0"), self.end.replace("near=2", "near=4"),
                    self.end.replace("low=3", "low=5"), self.end.replace("maxsq=1000", "maxsq=625"),
                    self.end.replace("home=30", "home=-1"), self.end.replace("return.end", "return.error"),
                    self.begin):
            with self.assertRaises(ValueError):
                rp.readings([self.begin, bad], 2, 28)

    def test_pairing(self):
        for end, party in ((self.end.replace("home=30", "home=31"), self.party),
                           (self.end, self.party | {"back": 3}), (self.end, self.party | {"alive": 4})):
            with self.assertRaises(ValueError):
                list(rp.join([party], rp.readings([self.begin, end], 2, 28)))


if __name__ == "__main__":
    unittest.main()
