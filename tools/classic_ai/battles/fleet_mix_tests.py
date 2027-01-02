"""The fleet fixture checks both static prices and the live combat classes."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import fleet_mix as fleet
import scenarios


class FleetTests(unittest.TestCase):
    case = fleet.Fleet(3534, "bronze", "ghf", "hh", "current")
    prices = fleet.exchange.prices()
    own = "next.print patrol.row side=1 ms=197000 count=2 hp=440 left1=1 left2=0 left3=1 | f=45\n"
    foe = "next.print patrol.row side=2 ms=197001 count=1 hp=440 left1=1 left2=0 left3=0\n"
    stats = "".join(f"next.print patrol.stats side={s} kind={k} hp=100 attack=40 range=700 "
                    "reload=1800 sight=500 speed=100 | f=4\n"
                    for k in range(1, 4) for s in (1, 2))

    def test_price(self):
        for era, classes in fleet.KINDS.items():
            self.assertEqual([self.prices[u] for u in classes], [500, 250, 250])
            for own in fleet.FORMATIONS:
                a = fleet.Fleet(3534, era, own, "hh", "current")
                self.assertEqual(sum(self.prices[u] for u in a.settings()["escorts"]), 1000)
        self.assertEqual(scenarios.premade(self.case), "Ottoman Empire")

    def test_score(self):
        report = fleet.score(self.case, self.stats + self.own + self.foe, self.prices)
        self.assertEqual((report["own_lost"], report["foe_lost"], report["trade"]), (250, 500, 250))
        self.assertEqual(fleet.score(self.case, "next.print patrol.skip", self.prices)["status"], "skip")

    def test_reject_civ_changes_or_missing_stats(self):
        for stats in ("", self.stats.replace("hp=100", "hp=125", 1),
                      self.stats.replace("range=700", "range=800", 1)):
            with self.assertRaisesRegex(ValueError, "combat stats"):
                fleet.score(self.case, stats + self.own + self.foe, self.prices)

    def test_reject_incomplete_or_impossible_survivors(self):
        for trace in (self.own, self.own + self.foe.replace("ms=197001", "ms=9000"),
                      self.own + self.foe.replace("left3=0", "left3=1"),
                      self.own + self.foe.replace("left1=1 left2=0", "left1=0 left2=1"),
                      self.own + self.foe + "next.error"):
            with self.assertRaises(ValueError):
                fleet.score(self.case, self.stats + trace, self.prices)
        with self.assertRaisesRegex(ValueError, "1000 per fleet"):
            fleet.score(self.case, self.stats + self.own + self.foe,
                        dict(self.prices, s04_bronze_galley=300))


if __name__ == "__main__":
    unittest.main()
