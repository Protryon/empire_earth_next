from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import upgrade_orders as audit

TREE = {3052: ("irrigation", "0"), 4092: ("hardened_chisel_tech", "0")}


def receipt(t, player=1, tech=3052, result="ok"):
    return (f"EE-AI {t} p{player} next next.cmd research n=1 a={tech} b=1 first=5 "
            f"result={result} reason=none | f=21 w=15")


def marker(t, tech=3052):
    return f"EE-AI {t} p1 {audit.MARKER}id={tech} workers=14 | f=21 w=15"


class TestUpgradeOrders(unittest.TestCase):
    def test_payment_uses_entered_age_and_exact_seat(self):
        rows = list(audit.orders([
            receipt(90, tech=2), "EE-GAME 153 p1 epoch to=2",
            receipt(180), receipt(180, player=2), marker(180), receipt(181, tech=3),
            receipt(182), "EE-GAME 193 p1 epoch to=3", receipt(194, tech=4092),
        ], 1, TREE))
        self.assertEqual([(r["name"], r["ms"], r["epoch"], r["entered_ms"], r["crew"]) for r in rows], [
            ("irrigation", 180, 2, 153, 14), ("irrigation", 182, 2, 153, None),
            ("hardened_chisel_tech", 194, 3, 193, None),
        ])

    def test_refusals_and_retries_stay_visible(self):
        rows = list(audit.orders([receipt(9, result="failed"), receipt(9), marker(9)], 1, TREE))
        self.assertEqual([(r["result"], r["crew"]) for r in rows], [("failed", None), ("ok", 14)])
        self.assertIsNone(rows[0]["entered_ms"])

    def test_mismatched_receipts_are_not_payments(self):
        for lines in ([receipt(10, player=2)], [receipt(9)], [receipt(10, tech=4092)],
                      [receipt(10, result="failed")], [receipt(10), marker(10)]):
            with self.subTest(lines=lines), self.assertRaisesRegex(ValueError, "unmatched"):
                list(audit.orders([*lines, marker(10)], 1, TREE))

    def test_planned_line_with_no_units_is_a_real_order(self):
        tree = {**TREE, 4082: ("phalanx_upgrade", "7")}
        paid = f"EE-AI 81 p1 {audit.LINE}id=4082 name=phalanx_upgrade epoch=3 units=0"
        lines = ["EE-GAME 80 p1 epoch to=3", receipt(81, tech=4082)]
        row, = audit.orders([*lines, paid], 1, tree)
        self.assertEqual((row["units"], row["crew"], row["entered_ms"]), (0, None, 80))
        for wrong in (paid.replace("units=0", "units=-1"), paid.replace("epoch=3", "epoch=4"),
                      paid.replace("phalanx", "other"), marker(81, tech=4082)):
            with self.subTest(wrong=wrong), self.assertRaisesRegex(ValueError, "unmatched"):
                list(audit.orders([*lines, wrong], 1, tree))

    def test_conversion_notices_require_one_successful_command(self):
        tree = {3051: ("copper_tower_upgrade", "7")}
        paid = f"EE-AI 99 p1 {audit.LINE}id=3051 name=copper_tower_upgrade epoch=2 units=4"
        for lines in ([receipt(98, tech=3051)], [receipt(99, tech=3051, result="failed")],
                      [receipt(99, tech=3051), paid]):
            with self.subTest(lines=lines), self.assertRaisesRegex(ValueError, "unmatched"):
                list(audit.orders([*lines, paid], 1, tree))

    def test_reject_unreadable_command(self):
        with self.assertRaisesRegex(ValueError, "malformed"):
            list(audit.orders(["EE-AI 1 p1 next next.cmd research n=1"], 1, TREE))


if __name__ == "__main__":
    unittest.main()
