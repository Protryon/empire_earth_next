"""Emergency production must precede the outcomes it is credited with."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_siege_relief as relief


def entries(*lines):
    return ["EE-AI " + line + " | f=200 w=100 s=0 g=50 i=0" for line in lines]


class Relief(unittest.TestCase):
    prices = {"cav": 120, "foot": 60, "gun_test": 300, "citizen": 50, "boat": 50,
              "cav04_bronze_spear_cavalry": 120, "inf04_phalanx": 60}
    buy = "100 p2 next next.cmd train n=2 a=4036 first=70 result=ok"
    receipt = ("100 p2 next next.print classic_lua siege.pair target=7 age=3 "
               "type=cav04_bronze_spear_cavalry stable=70 n=2")
    order = relief.Order(100, 7, 3, 2, 240)

    def test_payment_needs_an_accepted_train_order_at_the_same_time_and_place(self):
        def read(*rows):
            return relief.first_purchase(entries(*rows), 2, self.prices)
        self.assertEqual(read(self.buy,self.receipt), self.order)
        self.assertIsNone(read(self.buy))
        for bad in ("", "99 p2 next next.cmd train n=2 first=70 result=ok", self.buy.replace("ok","rejected"),
                    self.buy.replace("p2","p1"), self.buy.replace("70","80"), self.buy.replace("n=2","n=1"),
                    self.buy.replace("4036", "4029")):
            with self.subTest(bad=bad), self.assertRaisesRegex(ValueError, "matching"):
                read(bad,self.receipt)

    def test_parallel_orders_are_one_payment_and_the_second_wave_is_separate(self):
        receipt = "100 p2 next next.print classic_lua siege.quick target=7 age=3 type=inf04_phalanx place=70 price=60"
        buy = self.buy.replace("n=2","n=1").replace("4036","4029")
        rows = entries(buy, receipt, buy.replace("70","80"), receipt.replace("70","80"),
                       self.buy.replace("100","200"), self.receipt.replace("100","200"))
        self.assertEqual(relief.first_purchase(rows, 2, self.prices), relief.Order(100,7,3,2,120))
        with self.assertRaises(ValueError):
            relief.first_purchase(entries(buy,receipt,buy,receipt), 2, self.prices)

    def test_distinguish_garrisons_boats_incomplete_buildings_and_late_projectiles(self):
        rows = entries(
            "99 p1 combat hit source=7 victim=24 owner=2 hp=9",
            "100 p1 combat hit source=7 victim=24 owner=2 hp=50",
            "100 p2 next next.death unit=citizen id=24 x=8 y=9",
            "100 p2 next next.death unit=citizen id=25 x=-10000 y=-10000",
            "101 p2 next next.death unit=boat id=26 x=1 y=8",
            "102 p2 cp unit.death unit=cav id=27 last=1",
            "102 p2 cp unit.death unit=pathpoint id=4294967295",
            "102 p2 cp unit.death unit=pathpoint id=4294967295",
            "106 p2 combat hit source=29 victim=7 owner=1 hp=61",
            "106 p1 cp unit.death unit=gun_test id=7 last=29",
            "119 p1 combat hit source=7 victim=31 owner=2 hp=25",
            "119 p2 cp building.lost unit=b_guard_tower_bronze built=1 id=31 last=7",
            "119 p2 cp building.lost unit=b_guard_tower_bronze built=0 id=32 last=7",
            "121 p2 next next.cmd research a=4 b=1 result=ok",
            "122 p2 next next.cmd research a=4 b=1 result=ok",
            "150 p1 combat hit source=7 victim=30 owner=2 hp=14")
        r = relief.observe(rows, 2, self.order, 150, self.prices)
        self.assertEqual((r["citizens"],r["hit_citizens_lost"],r["off_map"],r["boats"]), (1,1,1,1))
        self.assertEqual((r["buildings"],r["towers"],r["foundations"],r["by_gun"]), (1,1,1,1))
        self.assertEqual((r["gun_damage"],r["returned"],r["gun_lost_ms"],r["last_impact_ms"]), (75,61,6,19))
        self.assertEqual((r["exchange"],r["age_paid_ms"]), (180,21))

    def test_damage_and_deaths_need_consistent_owners(self):
        loss = "102 p2 cp unit.death unit=cav id=27 last=1"
        for rows in ((loss,loss), ("100 p1 combat hit source=7 victim=24 owner=2 hp=0",),
                     ("101 p2 combat hit source=7 victim=29 owner=1 hp=12",),
                     ("106 p2 cp unit.death unit=gun_test id=7 last=29",)):
            with self.subTest(rows=rows), self.assertRaises(ValueError):
                relief.observe(entries(*rows), 2, self.order, 150, self.prices)


if __name__ == "__main__":
    unittest.main()
