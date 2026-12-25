"""Test exact spending periods and control windows independently of full matches."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_spending as check
import copper_payment_gaps as ledger


def log(ms, body, seat=1):
    return f"EE-AI {ms} p{seat} next {body} | f=500 w=20 s=70 g=90 i=50"


def request(ms):
    return log(ms, "next.print classic_lua epoch.advance from=2 to=3")


DEPOSIT = "EE-AI 1 p1 - deposit unit=1 res=2 amount=100"
PAY = "next.cmd research n=1 a=3 result=ok"
TARGET = "next.print classic_lua budget.target from=2 due=100 slow=iron"
TRAIN = "next.cmd train n=1 a=123 b=1 result=ok reason=none"


class Spending(unittest.TestCase):
    def test_ledger_includes_only_deposits_up_to_the_same_spending_report(self):
        fields = " ".join(k+"=0/0/0/"+("20" if k == "soldiers" else "0")+"/0" for k in ledger.ledger.KINDS)
        sample = f"EE-AI 500 p1 cp spend {fields} | f=0 w=0 s=0 g=70 i=0"
        delivery = "EE-AI 500 p1 - deposit res=5 amount=90"
        data = ledger.balances([delivery, sample, delivery], 1, 750)
        self.assertEqual((data["gold_delivered"], data["gold_soldiers"], data["gold_residual"]), (90, 20, 0))
        with self.assertRaises(ValueError):
            ledger.balances([delivery, sample], 1, 50000)
        with self.assertRaises(ValueError):
            ledger.balances([sample.replace("soldiers=", "unknown=")], 1, 750)

    def test_payment_comparison_uses_the_last_unspent_sample_on_both_sides(self):
        def sample(t, gold):
            return dict(ms=t, epoch=2, stock_food=100, stock_gold=gold, stock_iron=30,
                        gather_food=7, gather_gold=5, gather_iron=2)
        first = dict(age=3, first_paid_ms=10)
        base = dict(age=3, first_paid_ms=15)
        a, b = ({0: sample(2, k), 1: sample(10, 0), 2: sample(16, 0)} for k in (30, 50))
        lines = [log(1, TARGET+" cost=100/40/20")]
        x, y = check.wait_at_payment(lines, 1, a, b, first, base)
        self.assertEqual((x["before_payment_ms"], x["short_gold"], y["short_gold"]), (2, 10, -10))
        first["first_paid_ms"] = base["first_paid_ms"] = None
        self.assertEqual(list(check.wait_at_payment(lines, 1, a, b, first, base)), [])
        base["first_paid_ms"] = 17
        self.assertEqual(list(check.wait_at_payment(lines, 1, a, b, first, base)), [])

    def test_lost_producer_can_repeat_advance_without_a_second_bill(self):
        lines = [DEPOSIT, request(2), log(4, TARGET), request(8), request(10)]
        row, = check.periods(lines, 1, {})
        self.assertEqual((row["attempts"], row["payments"], row["order_ms"], row["paid_ms"]), (3, 0, 2, None))
        row, = check.periods(lines + [log(12, PAY)], 1, {})
        self.assertEqual((row["attempts"], row["payments"], row["first_paid_ms"]), (3, 1, 12))

    def test_multiple_reports_once_and_repeated_payment_after_loss(self):
        report = "next.print classic_lua demand t2=200/0/0/120/90"
        lines = [DEPOSIT, request(2), log(5, report), log(200000, report), log(230000, PAY),
                 request(245000), log(260000, PAY)]
        row, = check.periods(lines, 1, {})
        self.assertEqual((row["attempts"], row["payments"]), (2, 2))
        self.assertEqual((row["first_paid_ms"], row["paid_ms"]), (230000, 260000))

    def test_target_requires_a_request(self):
        for lines in ([DEPOSIT, log(1, TARGET)], [DEPOSIT, log(1, TARGET), request(2)]):
            with self.assertRaises(ValueError):
                check.periods(lines, 1, {})

    def test_hires_match_the_seat_and_ignore_unpaid_orders_and_the_cutoff(self):
        names = {"123": "citizen", "124": "spearman"}
        lines = [log(1, TRAIN), log(4, TRAIN), log(4, TRAIN, seat=2), log(5, TRAIN.replace("123", "124")),
                 log(6, TRAIN.replace("ok", "fail")), log(7, TRAIN)]
        self.assertEqual(check.training(lines, 1, 4, 7, names), dict(hired=1, other_orders=1))
        partial = log(4, TRAIN.replace("b=1", "b=2"))
        self.assertEqual(check.training([partial], 1, 4, 7, names), dict(hired=1, other_orders=0))
        with self.assertRaises(ValueError):
            check.training([log(4, TRAIN.replace("n=1", "n=2"))], 1, 4, 7, names)

    def test_common_sample_before_the_earlier_of_ten_minutes_or_payment(self):
        def clock(times):
            return {1: {i: dict(ms=t) for i, t in enumerate(times)}}
        a = clock([1, 30, 60])
        self.assertEqual(check.overlap([a, a], 1, 30, 52), (0, 1))
        self.assertIsNone(check.overlap([a, a], 1, 31, 59))
        with self.assertRaises(ValueError):
            check.overlap([a, clock([1, 31, 60])], 1, 30, 52)


if __name__ == "__main__":
    unittest.main()
