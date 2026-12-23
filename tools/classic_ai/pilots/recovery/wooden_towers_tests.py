"""Check the tower substitution evidence against build receipts and hits."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import wooden_towers as wood


class WoodenGuard(unittest.TestCase):
    site = "EE-AI 123 p1 next next.print classic_lua tower.guard target=220 site=82,57 workers=5"
    receipt = "EE-AI 123 p1 next next.cmd build n=1 a=786 b=1500 first=42 result=ok"
    log = "EE-AI 123 p1 next next.print classic_lua tower.wood target=220 at=82,57 tower=b_guard_tower_copper"
    hit = "EE-AI 420 p1 combat hit source=1500 victim=987 owner=2 hp=33"
    offer = ("EE-AI 121 p1 next next.print classic_lua tower.wait age=2 class=b_guard_tower_copper "
             "tag=220 crew=5 wood=1625 stone=15 tech=3086 open=1 price=175 ready=1")

    def test_observed_offers(self):
        r = wood.waits([self.offer, self.offer.replace("crew=5", "crew=2"),
                        self.offer.replace("1625", "500"), self.offer.replace("p1", "p2")], 1, 200)
        self.assertEqual((r["checks"], r["ready"], r["staffed"], r["spare"]), (3, 3, 2, 1))
        with self.assertRaises(ValueError):
            wood.waits([self.offer.replace("1625", "174")], 1, 200)

    def test_hit_attribution(self):
        hits = [self.hit, self.hit.replace("420", "430"), self.hit.replace("420", "800"),
                self.hit.replace("owner=2", "owner=1"), self.hit.replace("1500", "1501")]
        r = wood.towers([self.site, self.receipt, self.log, *hits], 1, 500)
        self.assertEqual((r["ordered"], r["fired"], r["hits"], r["enemies"], r["first_hit"]), (1, 1, 2, 1, 420))

    def test_rejected_or_mismatched_build(self):
        for a, b in (("a=786", "a=111"), ("b=1500", "b=0"), ("ok", "rejected"), ("123", "125")):
            with self.subTest(a=a), self.assertRaises(ValueError):
                wood.towers([self.site, self.receipt.replace(a, b), self.log], 1, 700)
        for site in (self.site.replace("220", "221"), self.site.replace("82", "81"), self.site.replace("=5", "=1")):
            with self.assertRaises(ValueError):
                wood.towers([site, self.receipt, self.log], 1, 700)

    def test_upgrade(self):
        receipt = "EE-AI 452 p1 next next.print classic_lua tower.range class=b_guard_tower_palisades id=1500"
        lines = [self.site, self.receipt, self.log, receipt]
        self.assertEqual(wood.towers(lines, 1, 700)["upgrade"], 452)
        for log in (lines + [receipt], lines[:-1] + [receipt.replace("1500", "1501")]):
            with self.assertRaises(ValueError):
                wood.towers(log, 1, 700)

    def test_worker_deaths(self):
        death = "EE-AI 300 p1 next next.death unit=citizen x=12 y=10 killer=2:sword:s"
        lines = [death.replace("300", "298"), death, death.replace("x=12", "x=13"),
                 death.replace("p1", "p2"), death.replace("2:sword", "0:animal"), death.replace("300", "501")]
        self.assertEqual(wood.near_site(lines, 1, 300, 500, "4,10"), (1, 2))


if __name__ == "__main__":
    unittest.main()
