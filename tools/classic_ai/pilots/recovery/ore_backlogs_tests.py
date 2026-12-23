"""Check the distinction between decisions and metal charges."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ore_backlogs as audit


class Charges(unittest.TestCase):
    def setUp(self):
        self.release = ("EE-AI 77 p1 next next.print classic_lua reserve.release kind=gold share=1000 "
                        "pending=1 gold=0 iron=4 | g=1024")
        self.paid = "EE-AI 77 p1 next next.cmd train n=1 a=1076 b=1 first=26 result=ok | g=899"

    def rows(self, *lines):
        return list(audit.payments(lines, {"1076": "priest"}, 0))

    def test_repeat_is_building_specific(self):
        second = self.paid.replace("899", "774")
        third = self.paid.replace("26", "27").replace("899", "649")
        self.assertEqual(self.rows(self.release, self.paid, second, third), [
            (1, 77, "gold", "priest", 1024, 125, False, 1),
            (1, 77, "gold", "priest", 1024, 125, True, 1),
            (1, 77, "gold", "priest", 1024, 125, False, 1),
        ])

    def test_only_paid_training_on_the_same_step(self):
        charge = self.paid.replace("train", "research")
        later = self.paid.replace("77 p1", "78 p1")
        self.assertFalse(self.rows(self.release, self.paid.replace("p1", "p2"), charge, later))
        self.assertFalse(self.rows(self.release, self.paid.replace("ok", "refused")))
        self.assertFalse(self.rows(self.release.replace("1000", "999"), self.paid))
        row, = self.rows(self.release, charge, self.paid.replace("899", "774"))
        self.assertEqual(row[5], 125)

    def test_multi_unit_payment_is_not_a_second_individual_receipt(self):
        pair = self.paid.replace("n=1", "n=2").replace("b=1", "b=2").replace("899", "649")
        row, batch = self.rows(self.release, self.paid, pair)
        self.assertEqual(batch[5:], (250, False, 2))
        with self.assertRaises(ValueError):
            self.rows(self.release, self.paid.replace("899", "1025"))
        with self.assertRaises(ValueError):
            self.rows(self.release, self.release)

    def test_capacity_must_be_insufficient(self):
        trace = ("EE-AI 100 p2 next next.print classic_lua reserve.slots kind=iron class=spear "
                 "n=19 free=2 stock=823 price=30 need=497")
        self.assertEqual(next(audit.offers([trace], 2, 100))[1]["free"], "2")
        with self.assertRaises(ValueError):
            list(audit.offers([trace.replace("free=2", "free=19")], 2, 100))

    def test_follow_gold_to_the_first_report_and_return_to_work(self):
        sample = "p1 next next.view army=2/100 gat=30/30/6/0/6 | g=899"
        observations = [self.release, self.paid, "EE-AI 20000 "+sample, "EE-AI 40000 "+sample.replace("899", "700"),
                        "EE-AI 50000 "+sample.replace("p1", "p2"), "EE-AI 80000 "+sample.replace("/0/", "/6/")]
        row = audit.voucher(observations, {"1076": "priest"}, 1, 77, 600077)
        self.assertEqual((row["first"], row["paid"], row["temple"]), (125, 125, 125))
        self.assertEqual((row["last_ms"], row["gold"], row["staffed_ms"]), (39923, 700, 79923))
        self.assertEqual((row["views"], row["empty"], row["peak"]), (3, 0, 2))


if __name__ == "__main__":
    unittest.main()
