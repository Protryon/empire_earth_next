"""Receipt and resource accounting tests for the army upgrade observer."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from army_prices import decisions, purchases, resources


def line(ms, text, seat=2):
    return (f"EE-AI {ms} p{seat} next next.print classic_lua army.{text}"
            " | f=2736 w=1184 s=10 g=956 i=841")


OFFER = "offer class=spear attribute=9 level=1 max=2 amount=120 slot=2 units=3 result=ok"
PRICE = ("price class=spear attribute=9 level=1 units=3 share=1000 goal=2640/0/0/1320/1320"
         " balance=2856/1184/10/956/961 cost=60/0/0/0/60 epoch=2")


class ArmyPrices(unittest.TestCase):
    def test_matched_receipts(self):
        sale = "upgrade class=spear units=14 attribute=1 replaced=15 price=120 limit=126"
        records = [line(2, sale, 1), line(3, sale), line(4, sale)]
        purchase, = purchases(records, 2, 3)
        self.assertEqual((purchase["ms"], purchase["food_after"]), (3, 2736))
        for invalid in ("price=127", "price=0", "attribute=15", "replaced=1", "units=0"):
            with self.subTest(invalid=invalid), self.assertRaises(ValueError):
                list(purchases([line(3, sale + " " + invalid)], 2, 3))

    def test_prices_only(self):
        lines = [line(4, PRICE), line(5, PRICE, 1), line(5, PRICE), line(6, PRICE)]
        r, = decisions(lines, 2, 5, 5, False)
        self.assertEqual((r["quoted"], r["balance"], r["touches"]), (120, "2736/1184/10/956/841", "iron"))

    def test_charge_and_refusal(self):
        lines = [line(5, OFFER), line(5, PRICE), line(6, OFFER.replace("ok", "refused"))]
        paid, denied = decisions(lines, 2, 0, 7, True)
        self.assertEqual((paid["slot"], paid["maximum"], paid["units"]), (2, 2, 3))
        self.assertIsNone(denied["cost"])
        self.assertIsNone(denied["touches"])

    def test_out_of_step_or_different_quote(self):
        a, b = line(5, OFFER), line(5, PRICE)
        for lines in ([a], [a, a], [b], [a, line(6, PRICE)], [a, b.replace("841", "840")],
                      [a, b.replace("spear", "horse")], [a.replace("amount=120", "amount=60"), b]):
            with self.subTest(lines=lines), self.assertRaises(ValueError):
                list(decisions(lines, 2, 0, 7, True))

    def test_amounts(self):
        for invalid in ("0/0/-1/0/0", "0/0", "0/1/5/6/0/0"):
            with self.assertRaises(ValueError):
                resources(invalid)


if __name__ == "__main__":
    unittest.main()
