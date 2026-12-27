"""Separate the first real change to paid orders from unfilled quotes."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import refill_window as study


def marker(cls="line", t=5, army=24):
    return (f"EE-AI {t} p2 next next.print classic_lua refill.wait name={cls} "
            f"age=3 field=24 army={army} rate=60 res=iron eta=90 stock=21 goal=111 | f=100")


class RefillTests(unittest.TestCase):
    def setUp(self):
        self.orders = [{(4, 1): 90}, {(4, 1): None}]
        self.before = [dict(ms=3, name="line"), dict(ms=5, name="gun")]
        self.after = [dict(ms=3, name="line"), dict(ms=5, name="rider")]

    def test_use_actual_purchase_in_multi_class_review(self):
        holds = list(study.delays([marker(t=2), marker(), marker("gun"), marker(t=55)], 2, 10))
        self.assertEqual(len(holds), 3)
        h, paid = study.window(self.orders, holds, self.before, self.after)
        self.assertEqual((h["name"], paid), ("gun", [(1, 90), (1, None)]))

    def test_no_producer_means_no_purchase_change(self):
        holds = list(study.delays([marker()], 2, 10))
        self.assertIsNone(study.window(self.orders, holds, self.before, self.before))
        self.assertEqual(list(study.delays([marker()], 1, 10)), [])

    def test_refuse_unrelated_difference(self):
        holds = list(study.delays([marker("gun")], 2, 10))
        for orders in [[{(4, 2): 8}, {(4, 1): 9}], [{(4, 1): 3}, {(4, 1): 9}]]:
            with self.assertRaises(ValueError):
                study.window(orders, holds, self.before, self.after)
        for skipped in [[], holds * 2, list(study.delays([marker()], 2, 10))]:
            with self.assertRaises(ValueError):
                study.window(self.orders, skipped, self.before, self.after)

    def test_validate_field_before_using_a_hold(self):
        with self.assertRaises(ValueError):
            list(study.delays([marker(army=25)], 2, 10))


if __name__ == "__main__":
    unittest.main()
