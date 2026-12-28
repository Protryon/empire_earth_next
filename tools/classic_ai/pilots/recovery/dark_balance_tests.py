"""A decision about support can precede the first difference in training."""

from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import dark_balance as audit


def hold(ms, name="arch03_simple_bowman", army=12, field=20, income=70):
    return (f"EE-AI {ms} p2 next next.print classic_lua refill.bank name={name} age=3 "
            f"field={field} army={army} gold=50 need=1650 income={income} | f=3400")


class Balance(unittest.TestCase):
    def test_count_only_selected_seat_through_common_sample(self):
        log = [hold(5), hold(10, "cav04_bronze_spear_cavalry"), hold(20)]
        self.assertEqual(audit.balances(log, 2, 15), dict(first_hold_ms=5, holds=2))
        self.assertEqual(audit.balances(log, 1, 15), dict(first_hold_ms=None, holds=0))

    def test_support_only_with_a_paid_army_and_income(self):
        for line in [hold(5, army=11), hold(7, field=19), hold(9, "inf04_phalanx"),
                     hold(10, income=0), hold(12, army=21)]:
            with self.subTest(line=line), self.assertRaisesRegex(ValueError, "reserve decision"):
                audit.balances([line], 2, 15)


if __name__ == "__main__":
    unittest.main()
