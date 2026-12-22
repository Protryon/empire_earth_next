import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import emergency_orders as orders


class EmergencyOrders(unittest.TestCase):
    view = "EE-AI 10 p1 next next.view army=0/0"
    order = "EE-AI 50 p1 next next.cmd train n=1 a=5402 b=1 first=1 result=ok"
    bought = "EE-AI 50 p1 next next.print classic_lua reserve.guard class=bow n=2 army=2 threat=56"
    blocked = "EE-AI 25 p1 next next.print classic_lua reserve.defense class=bow req=2 free=1 army=0"

    def count(self, *events):
        return orders.count([self.view, *events], 1, 60, {"5402": "bow"})

    def test_steps_receipts_and_cutoff(self):
        r = self.count(self.blocked, self.blocked.replace("bow", "horse"),
                       self.blocked.replace("25", "35").replace("army=0", "army=3"),
                       self.view.replace("p1", "p2"), self.view.replace("10", "70"),
                       self.order, self.bought, self.bought.replace("50", "90"))
        self.assertEqual((r["blocked_steps"], r["blocked_empty"], r["views"], r["no_land_army"]), (2, 1, 1, 1))
        self.assertEqual((r["first_guard"], r["guards"], r["trained"]), (50, 1, "bow"))

    def test_wrong_or_reused_order(self):
        for receipt in ("", self.order.replace("ok", "failed"), self.order.replace("b=1", "b=4"),
                        self.order.replace("50 ", "49 "), self.order.replace("5402", "1234")):
            with self.assertRaisesRegex(ValueError, "emergency training"):
                self.count(receipt, self.bought)
        with self.assertRaisesRegex(ValueError, "emergency training"):
            self.count(self.order, self.bought, self.order, self.bought)
        with self.assertRaisesRegex(ValueError, "producer"):
            self.count(self.blocked.replace("free=1", "free=0"))


if __name__ == "__main__":
    unittest.main()
