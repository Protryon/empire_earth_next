"""Exercise the reserve purchase audit with same-update and crossing orders."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import reserve_orders as orders

NAMES = {"1077": "prophet", "3020": "cav03_horseman"}
TRIGGER = "next.print classic_lua reserve.temple class=prophet want=5 free=1 pay=1 gold=12 iron=0"
COMMAND = "next.cmd train n=1 a=1077 first=42 result=ok"


def event(ms, body, gold, player=1):
    return f"EE-AI {ms} p{player} next {body} | f=653 w=50 s=35 g={gold} i=65\n"


class Orders(unittest.TestCase):
    def test_skip_different_player_and_earlier_orders(self):
        lines = [event(9, TRIGGER, 1020, 2), event(10, COMMAND, 1000), event(10, TRIGGER, 1000),
                 event(10, COMMAND, 800), event(10, COMMAND.replace("ok", "refused"), 800),
                 event(11, COMMAND.replace("1077", "3020").replace("n=1", "n=2"), 680),
                 event(30010, "next.print note", 695), event(30011, COMMAND, 495)]
        first = orders.first(lines, 1, 60_000)
        self.assertEqual(first[0], 10)
        result = orders.batch(lines, 1, first, 60_000, NAMES)
        self.assertEqual(result["immediate"], "prophet:1")
        self.assertEqual(result["orders"], "cav03_horseman:2/prophet:1")
        self.assertEqual((result["temple"], result["units"]), (1, 3))
        self.assertEqual((result["last_stock_ms"], result["last_gold"]), (30010, "695"))

    def test_short_common_window_and_no_order(self):
        lines = [event(8, TRIGGER.replace(".temple", ".batch"), 500), event(10, COMMAND, 300)]
        self.assertIsNone(orders.first(lines, 1, 7))
        result = orders.batch(lines, 1, orders.first(lines, 1, 9), 9, NAMES)
        self.assertEqual((result["units"], result["through_ms"], result["last_gold"]), (0, 9, "500"))

    def test_require_the_same_offer(self):
        lines = [event(10, TRIGGER, 600)]
        with self.assertRaises(ValueError):
            orders.batch(lines, 1, orders.first([event(10, TRIGGER, 900)], 1, 20), 20, NAMES)

    def test_first_change_must_be_the_accepted_unit(self):
        decision = orders.first([event(10, TRIGGER, 850)], 1, 20)
        buy = 10, COMMAND.removeprefix("next.cmd ")
        orders.verify([buy, buy], [buy], decision, NAMES)
        for when, receipt in [(11, buy[1]), (10, buy[1].replace("1077", "3020")),
                              (10, buy[1].replace("ok", "refused")), (10, "repair n=1 a=9 result=ok")]:
            with self.subTest(receipt=receipt, when=when), self.assertRaises(ValueError):
                orders.verify([(when, receipt)], [], decision, NAMES)
        with self.assertRaises(ValueError):
            orders.verify([buy], [buy], decision, NAMES)


if __name__ == "__main__":
    unittest.main()
