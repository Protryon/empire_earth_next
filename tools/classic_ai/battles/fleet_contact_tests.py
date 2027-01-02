"""A patrol scores only losses, with the same observation window on both sides."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import fleet_contact as patrol


class Patrol(unittest.TestCase):
    case = patrol.Case(3534, "purple", 2, 1, "prior")
    prices = {"s04_bronze_frigate": 250, "s04_fishing_boat_bronze": 50, "s06_middle_age_galley": 250}
    own = "EE-AI 122000 p1 next next.print patrol.row side=1 ms=122000 hp=40 count=1 fish=0 | f=50\n"
    foe = "EE-AI 122000 p2 next next.print patrol.row side=2 ms=122000 hp=0 count=0 fish=0\n"

    def test_score_and_command_counts(self):
        trace = ("EE-AI 3000 p1 next next.cmd attack n=2\n"
                 "EE-AI 4000 p2 next next.cmd move n=1\n"
                 "EE-AI 8000 p1 next next.cmd move n=2\n"
                 "EE-AI 9000 p1 next next.print patrol.row side=1 ms=9000 hp=90 count=2 fish=1\n")
        result = patrol.score(self.case, trace + self.own + self.foe, self.prices)
        self.assertEqual((result["lost"], result["sunk"], result["trade"]), (300, 500, 200))
        self.assertEqual((result["escorts_left"], result["fish_left"], result["own_hp"]), (1, 0, 40))
        self.assertEqual((result["moves"], result["attacks"]), (1, 1))

    def test_skip_and_incomplete(self):
        self.assertEqual(patrol.score(self.case, "next.print patrol.skip", self.prices)["result"], "skip")
        for text in (self.own, self.foe, self.own + self.foe.replace("ms=122000", "ms=9000"),
                     self.own + self.foe + "next.error"):
            with self.assertRaises(ValueError):
                patrol.score(self.case, text, self.prices)


if __name__ == "__main__":
    unittest.main()
