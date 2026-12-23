"""Keep emergency Stone receipts distinct from ordinary production."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_relief as relief
import copper_four as four

PREFIX = "EE-AI 91 p2 next next."
STOCK = " | f=1911 w=0 s=65 g=725 i=130"
BUY = PREFIX + "cmd train n=1 a=2024 b=1 ids=3f0c7c9b first=33554460 result=ok reason=none" + STOCK
RECEIPT = (PREFIX + "print classic_lua relief.train class=inf02_spearman tech=2024 army=3 age=1 "
           "slow=gold draw=iron cost=30 income=60" + STOCK)


class Relief(unittest.TestCase):
    def test_cap_reuses_the_first_four_payments(self):
        receipts = []
        relief.payments([BUY, RECEIPT], 2, receipts=receipts)
        self.assertEqual(receipts[0][0], 91)
        self.assertEqual(receipts[0][1][0], "inf02_spearman")
        self.assertEqual(receipts[0][2], ("1911", "0", "65", "725", "130"))
        original = [(k, *receipts[0][1:]) for k in range(91, 96)]
        self.assertIsNone(four.change_time(receipts, receipts, True))
        self.assertEqual(four.change_time(original, original[:4], True), 95)
        self.assertEqual(four.change_time([], original[:4], False), 91)
        for bad in (original[1:], original[:3], original):
            with self.assertRaises(ValueError):
                four.change_time(original, bad, True)
        with self.assertRaises(ValueError):
            four.change_time([], original, False)
        with self.assertRaises(ValueError):
            four.change_time(original, original[:4], False)

    def test_exact_payment_and_first_receipt(self):
        orders = [BUY, BUY.replace("p2", "p1"), RECEIPT, BUY.replace("91 p2", "92 p2"),
                  RECEIPT.replace("91 p2", "92 p2").replace("army=3", "army=1")]
        self.assertEqual(relief.payments(orders, 2),
                         dict(paid_ms=91, first_unit="inf02_spearman", army_at_payment=3,
                              slow="gold", draw="iron", price=30, income=60, stone_defenders=2))

    def test_normal_training_and_other_eras_do_not_count(self):
        r = relief.payments([BUY, RECEIPT.replace("age=1", "age=2"),
                             RECEIPT.replace("p2", "p1")], 2)
        self.assertEqual(r["stone_defenders"], 0)
        self.assertIsNone(r["paid_ms"])

    def test_must_match_latest_accepted_order_exactly_once(self):
        for orders in ([RECEIPT], [BUY, RECEIPT, RECEIPT], [BUY, BUY.replace("ok", "fail"), RECEIPT],
                       [BUY, RECEIPT.replace("91 p2", "92 p2")], [BUY, RECEIPT.replace("130", "131")],
                       [BUY, RECEIPT.replace("2024", "1074")], [BUY.replace("n=1", "n=2"), RECEIPT],
                       [BUY.replace("b=1", "b=2"), RECEIPT], [BUY.replace("p2", "p1"), RECEIPT]):
            with self.subTest(orders=orders), self.assertRaises(ValueError):
                relief.payments(orders, 2)

    def test_receipt_validates_military_and_income(self):
        for field, invalid in (("income=60", "income=59"), ("army=3", "army=8"),
                               ("cost=30", "cost=0"), ("tech=", "invalid=")):
            with self.subTest(field=field), self.assertRaises(ValueError):
                relief.payments([BUY, RECEIPT.replace(field, invalid)], 2)

    def test_same_ten_minutes_even_with_early_end(self):
        with TemporaryDirectory() as temp:
            path = Path(temp)
            (path/"game.log").write_text("")
            times = (90, 91, 92, 93, 600090, 600091)
            state = {t: dict(ms=t, army=0 if t == 91 else t-90) for t in times}
            game = SimpleNamespace(path=path, seat=2, game=(None, None, {2: state}))
            short = relief.relief_window(game, 91, 93)
            self.assertEqual((short["samples"], short["empty"], short["army_last"]), (2, 1, 2))
            full = relief.relief_window(game, 91, 999999)
            self.assertEqual((full["samples"], full["empty"], full["army_last"]), (4, 1, 600000))


if __name__ == "__main__":
    unittest.main()
