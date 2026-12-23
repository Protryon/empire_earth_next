"""Check the link between the first blocked request, a later choice and its charge."""
import sys
from pathlib import Path
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import defense_funding as funding


class Funding(unittest.TestCase):
    header = "EE-AI 27 p2 next "
    view = "EE-AI 18 p2 next next.view epoch=3 army=0/0 threat=150"
    stock = " | f=130 w=100 s=15 g=40 i=60"
    after = " | f=100 w=100 s=15 g=40 i=30"
    common = "army=0 queued=1 threat=152 age=3"
    blocked = header + "next.print classic_lua relief.blocked class=bow " + common + stock
    command = header + "next.cmd train n=1 a=13 b=1 first=50 result=ok" + after
    order = header + "next.print classic_lua relief.order class=spear n=1 " + common + " cost=30/0/0/0/30" + after

    def measure(self, *lines):
        return funding.measure([self.view, *lines], 2, 45, {"13": "spear"})

    def test_purchase_and_selection(self):
        x = self.measure(self.blocked, self.command, self.order)
        self.assertEqual((x["blocked_empty"], x["no_land_copper_on"], x["exposed"]), (1, 1, 1))
        self.assertEqual((x["first_order"], x["orders"], x["iron"], x["later"]), (27, 1, 30, 1))
        x = self.measure(self.blocked, self.order.replace("p2", "p1"), self.order.replace("27", "80"))
        self.assertEqual((x["blocked_steps"], x["orders"], x["first_order"]), (1, 0, None))

    def test_wrong_receipt_or_duplicate(self):
        for lines in ([self.command, self.blocked, self.order],
                      [self.blocked, self.command, self.order, self.command, self.order],
                      [self.blocked, self.blocked], [self.blocked, self.order],
                      [self.blocked, self.command.replace("a=13", "a=4"), self.order],
                      [self.blocked, self.command, self.order.replace("n=1", "n=2")],
                      [self.blocked, self.command, self.order.replace("=30/0", "=20/0")],
                      [self.blocked, self.command.replace("i=30", "i=29"), self.order],
                      [self.blocked.replace("army=0", "army=11")]):
            with self.assertRaises(ValueError):
                self.measure(*lines)

    def test_cap_resets_on_advance(self):
        parts = [self.blocked, self.command, self.order]
        again = [s.replace("27 ", "31 ").replace("age=3", "age=4") for s in parts]
        self.assertEqual(self.measure(*parts, *again)["orders"], 2)


if __name__ == "__main__":
    unittest.main()
