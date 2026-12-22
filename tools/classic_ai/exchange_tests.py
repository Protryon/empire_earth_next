"""Resource exchange accounting for matched Classic duels."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import exchange


class ExchangeTests(unittest.TestCase):
    def setUp(self):
        self.costs = exchange.prices()
        self.lines = [
            "debugstring EE-AI 10 p2 cp income got=50/10/0/0/0 gatherers=1/1/0/0/0",
            "debugstring EE-AI 10 p3 cp income got=100/0/0/0/0 gatherers=1/0/0/0/0",
        ]

    def test_two_sides_and_cutoff(self):
        self.lines += [
            "debugstring EE-AI 11 p2 cp unit.death unit=inf03_maceman x=1",
            "debugstring EE-AI 11 p2 cp unit.death unit=pathpoint x=1",
            "debugstring EE-AI 12 p3 next next.death unit=citizen x=2",
            "debugstring EE-AI 12 p3 next next.death unit=boat x=2",
            "debugstring EE-AI 12 p3 cp unit.death unit=priest x=1",
            "debugstring EE-AI 13 p2 cp unit.death unit=inf03_maceman x=2",
        ]
        sides = exchange.inspect(self.lines, 12, self.costs)
        self.assertEqual(sides[2]["military"], 60)
        self.assertEqual(sides[3]["worker"], 100)
        self.assertEqual(sides[3]["support"], 175)
        self.assertEqual(sides[2]["net"], 0)
        self.assertEqual(sides[3]["net"], -175)
        self.assertEqual(exchange.balance(sides[2], sides[3]), dict(military_exchange=-60, net_advantage=175))
        self.assertEqual(exchange.balance(sides[3], sides[2]), dict(military_exchange=60, net_advantage=-175))

    def test_missing_price_or_income(self):
        with self.assertRaisesRegex(ValueError, "income"):
            exchange.inspect(self.lines[:1], 10, self.costs)
        self.lines.append("debugstring EE-AI 10 p3 cp unit.death unit=unknown x=1")
        with self.assertRaisesRegex(ValueError, "replacement cost"):
            exchange.inspect(self.lines, 10, self.costs)


if __name__ == "__main__":
    unittest.main()
