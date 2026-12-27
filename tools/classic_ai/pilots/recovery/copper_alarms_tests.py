"""A short defense comparison must start at the first different paid order."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_alarms as audit


class AlarmTests(unittest.TestCase):
    def test_requires_same_step_tech_and_balance(self):
        command = "EE-AI 100 p1 next next.cmd train n=1 a=43 b=1 first=18 result=ok reason=none"
        receipt = "EE-AI 100 p1 next next.print classic_lua relief.train class=guard tech=43"
        stock = " | f=200 w=2 s=0 g=20 i=5"

        def purchases(cmd, note):
            return list(audit.purchases([cmd + stock, note], 1, {43: "guard"}, 130))

        self.assertEqual(purchases(command, receipt + stock), [(100, "guard", 18)])
        for bad in ("failed", "blocked"):
            with self.assertRaises(ValueError):
                purchases(command.replace("ok", bad), receipt + stock)
        for note in (receipt.replace("100", "101"), receipt.replace("guard", "wrong"),
                     receipt.replace("43", "42"), receipt + " | f=250 w=2 s=0 g=20 i=5"):
            with self.assertRaises(ValueError):
                purchases(command, note if " |" in note else note + stock)

    def test_shared_orders_do_not_count_as_changes(self):
        a = [(100, "guard", 18)]
        self.assertIsNone(audit.changed(a, list(a)))
        self.assertEqual(audit.changed(a, a + [(500, "guard", 22)]), 500)
        self.assertEqual(audit.changed(a, [(100, "guard", 20)]), 100)
        self.assertEqual(audit.changed(a, [(50, "guard", 18)]), 50)

    def test_timed_window_charges_both_sides_and_ignores_unspent_wood(self):
        log = [
            "EE-AI 99 p1 next next.view army=0/0 threat=10",
            "EE-AI 100 p1 next next.view army=0/0 threat=10",
            "EE-AI 110 p1 - deposit unit=8 res=3 amount=400",
            "EE-AI 120 p1 - deposit unit=7 res=5 amount=60",
            "EE-AI 125 p2 - deposit unit=9 res=6 amount=40",
            "EE-AI 130 p1 next next.death unit=citizen x=4 y=5 killer=2:guard",
            "EE-AI 135 p1 next next.death unit=citizen x=-10000 y=-10000 killer=2:guard",
            "EE-AI 140 p2 next next.death unit=guard x=8 y=5 killer=1:archer",
            "EE-AI 145 p1 next next.death unit=archer x=8 y=5 killer=2:guard",
            "EE-AI 150 p1 next next.death unit=guard x=8 y=5 killer=2:guard",
        ]
        result = audit.window(log, 1, 100, 150, {"citizen": 50, "guard": 80, "archer": 70})
        self.assertEqual((result["samples"], result["empty"], result["overrun"]), (1, 1, 1))
        self.assertEqual((result["wood"], result["gold"], result["civilians"]), (400, 60, 1))
        self.assertEqual((result["exchange"], result["net_no_wood"]), (10, 30))


if __name__ == "__main__":
    unittest.main()
