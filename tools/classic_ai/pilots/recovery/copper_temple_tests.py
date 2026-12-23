"""Audit actual Temple charges and Classic's own estimate of available soldiers."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_temple as temple
from copper_relief_tests import BUY, RECEIPT


def buy(ms, unit, gold, n=1, outcome="ok"):
    return (f"EE-AI {ms} p2 next next.cmd train n={n} a={unit} b={n} ids=123 first=8 "
            f"result={outcome} reason=none | f=5 w=0 s=0 g={gold} i=400")


class TestPayments(unittest.TestCase):
    def test_both_bowman_variants_share_the_troop_total(self):
        paid = [(15, 3018, 400, 370, 1), (15, 3019, 370, 310, 2), (16, 3019, 310, 280, 1)]
        result = temple.purchases(paid, 15, 20)
        self.assertEqual((result["troop_orders"], result["batch_bow"]), (4, 3))

    def test_same_update_and_followup(self):
        first = "EE-AI 10 p2 next next.print classic_lua reserve.release kind=gold | f=5 w=0 s=0 g=640 i=400"
        age = "EE-AI 11 p2 next next.cmd research n=1 a=3 b=1 first=8 result=ok reason=none"
        lines = [first, buy(10, 1077, 440), buy(10, 1076, 315), buy(10, 1076, 315, 0, "refused"),
                 buy(10, 3020, 255), buy(10, 1074, 255, 3), age, buy(11, 2024, 255),
                 buy(12, 1076, 130), buy(11, 1077, 20).replace("p2", "p1")]
        paid_at, paid = temple.account(lines, 2, 11)
        self.assertEqual(paid_at, 11)
        r = temple.purchases(paid, 10, 12)
        self.assertEqual((r["batch_prophet"], r["batch_priest"], r["batch_horse"]), (1, 1, 1))
        self.assertEqual((r["temple_gold"], r["gold_at_temple"], r["gold_after_train"]), (325, 640, 255))
        self.assertEqual((r["troop_ms"], r["troop_orders"], r["temple_orders"]), (10, 2, 2))
        self.assertEqual(temple.purchases(paid, 10, 11)["troop_orders"], 1)
        self.assertIsNone(temple.account(lines, 2, 10)[0])

    def test_count_siege_reinforcements(self):
        _, paid = temple.account([buy(9, 3011, 500, 2), buy(10, 2024, 500)], 2, 12)
        r = temple.purchases(paid, 9, 12)
        self.assertEqual((r["troop_ms"], r["batch_mace"], r["troop_orders"]), (9, 2, 3))

    def test_no_inferred_payment_from_an_earlier_update(self):
        _, paid = temple.account([buy(2, 2024, 100), buy(3, 1076, 20)], 2, 10)
        with self.assertRaises(ValueError):
            temple.purchases(paid, 3, 5)
        for command in [buy(3, 1076, 20, 2), buy(1, 1077, 40).split(" |")[0]]:
            with self.assertRaises(ValueError):
                temple.account([command], 2, 10)

    def test_copper_only_and_clock(self):
        receipts = [BUY, RECEIPT, BUY, RECEIPT.replace("age=1", "age=2")]
        data = temple.relief.payments(receipts, 2, age=2, end=91)
        self.assertEqual(data["copper_defenders"], 1)
        self.assertEqual(temple.relief.payments(receipts, 2, age=2, end=90)["copper_defenders"], 0)
        with self.assertRaises(ValueError):
            temple.relief.payments(receipts, 2, age=3)

    def test_read_the_soldier_count_and_threat_together(self):
        lines = [f"EE-AI {t} p{seat} next next.view epoch=2 army={army} threat={threat} sites=2"
                 for t, seat, army, threat in [(9, 2, "0/0", 1), (10, 2, "0/0", 0), (11, 2, "0/0", 200),
                                              (12, 1, "1/30", 0), (13, 2, "2/450", 500), (14, 2, "1/30", 0)]]
        result = temple.defense(lines, 2, 10, 14)
        self.assertEqual(result, dict(views=3, no_soldiers=2, exposed=1, outmatched=2,
                                      first_soldier_ms=13, soldiers_last=2))
        with self.assertRaises(ValueError):
            temple.defense([lines[1].replace("army=", "troops=")], 2, 10, 11)


if __name__ == "__main__":
    unittest.main()
