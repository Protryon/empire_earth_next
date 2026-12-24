"""The recorded decision and the debit can see different balances in one AI update."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_reserve_orders as study


COMMAND = "next next.cmd train n=1 a=4002 b=1 first=110 result=ok reason=none"
NOTE = (study.PREFIX + "class=inf04_javelin tech=4002 army=0 age=3 stock=3220/49/205/1260/1152 "
        "price=0/32/0/24/0 income=150/135/30/75/15 goal=3168/0/0/1650/1650 threat=12576 strength=0")
PAID = " | f=3220 w=17 s=205 g=1236 i=1152"
CLASSES = {4002: "inf04_javelin"}


def lines(order=COMMAND, note=NOTE, actual=PAID):
    return ["EE-AI 100 p2 " + order + actual, "EE-AI 100 p2 " + note + actual]


def read(source, arm="earn", end=100):
    return list(study.payments(source, 2, end, arm, CLASSES, 50))


class EmergencyOrders(unittest.TestCase):
    def test_receipt_for_an_accepted_order(self):
        order, = read(lines())
        self.assertEqual((order["cost"], order["reason"], order["at_payment"]), (56, "earn", "earn"))
        self.assertEqual((order["changed_stock"], order["unit"]), (0, "inf04_javelin"))

    def test_rule_must_be_needed(self):
        for note in [NOTE.replace("1650/1650", "1300/1650"), NOTE.replace("army=0", "army=4"),
                     NOTE.replace("age=3", "age=2"), NOTE.replace("tech=4002", "tech=4003"),
                     NOTE.replace("strength=0", "strength=12576"),
                     NOTE.replace("3220/", "99/"), NOTE.replace("1260/1152", "1260/1700").replace("/75/", "/150/")]:
            with self.subTest(note=note), self.assertRaises(ValueError):
                read(lines(note=note))

    def test_six_prices_in_stock_when_the_income_test_fails(self):
        note = NOTE.replace("75/15", "47/15").replace("1260/1152", "144/1152")
        with self.assertRaises(ValueError):
            read(lines(note=note))
        source = lines(note=note, actual=PAID.replace("1236", "120"))
        order, = read(source, "buffer")
        self.assertEqual((order["reason"], order["at_payment"]), ("buffer", "buffer"))
        with self.assertRaises(ValueError):
            read(lines(note=note.replace("144/", "143/")), "buffer")
        order, = read(lines(note=note.replace("47/15", "48/15"), actual=PAID.replace("1236", "120")))
        self.assertEqual(order["reason"], "earn")

    def test_recheck_after_an_earlier_spend(self):
        actual = PAID.replace("3220", "99")
        order, = read(lines(actual=actual))
        self.assertEqual((order["changed_stock"], order["at_payment"]), (1, "cash"))
        order, = read(lines(actual=actual.replace("99", "100")))
        self.assertEqual((order["changed_stock"], order["at_payment"]), (1, "earn"))

    def test_matching_player_time_and_balance(self):
        order, receipt = lines()
        for source in ([receipt], [order.replace("p2", "p1"), receipt],
                       [order.replace("100 ", "99 "), receipt], lines() * 2,
                       [order.replace("1236", "1200"), receipt], lines(order=COMMAND.replace("ok", "fail"))):
            with self.subTest(source=source), self.assertRaises(ValueError):
                read(source)
        self.assertEqual(read(lines(), end=99), [])
        self.assertEqual(read([order, receipt.replace("p2", "p1")]), [])


if __name__ == "__main__":
    unittest.main()
