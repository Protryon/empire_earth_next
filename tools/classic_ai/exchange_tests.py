"""Resource exchange accounting for matched Classic duels."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import exchange


class StrategyTests(unittest.TestCase):
    def test_same_income_recovers_the_tactical_score(self):
        score = exchange.strategic_exchange(1000, 1000, 600, 350)
        self.assertEqual(score["military_exchange"], -250)
        self.assertEqual(score["relative_military_exchange"], -250)
        self.assertEqual(score["military_loss_gap_pp"], -25)
        self.assertEqual(score["after_military_lead"], -250)

    def test_twice_the_income_can_replace_twice_the_losses(self):
        score = exchange.strategic_exchange(2000, 1000, 200, 100)
        self.assertEqual(score["military_exchange"], -100)
        self.assertEqual(score["relative_military_exchange"], 0)
        self.assertEqual(score["military_loss_pct"], score["enemy_military_loss_pct"])
        self.assertEqual(score["after_military_lead"], 900)
        self.assertEqual(score["deposit_lead"], 1000)

    def test_better_economy_can_reverse_a_tactical_loss(self):
        score = exchange.strategic_exchange(3000, 1000, 200, 100)
        reverse = exchange.strategic_exchange(1000, 3000, 100, 200)
        self.assertEqual(score["relative_military_exchange"], 50)
        self.assertEqual(reverse["relative_military_exchange"], -50)
        self.assertEqual(score["military_exchange"], -100)
        self.assertAlmostEqual(score["military_loss_gap_pp"], 10 / 3)

    def test_unsustainable_absolute_losses_and_no_deposits(self):
        score = exchange.strategic_exchange(1000, 500, 1300, 800)
        self.assertGreater(score["relative_military_exchange"], 0)
        self.assertEqual(score["military_loss_pct"], 130)
        self.assertEqual(score["enemy_military_loss_pct"], 160)
        for own, enemy in ((0, 0), (0, 1000), (1000, 0)):
            score = exchange.strategic_exchange(own, enemy, 200, 150)
            self.assertIsNone(score["relative_military_exchange"])
            self.assertIsNone(score["military_loss_gap_pp"])
            self.assertEqual(score["military_exchange"], -50)
            self.assertEqual(score["military_loss_pct"], 20 if own else None)
        with self.assertRaises(ValueError):
            exchange.strategic_exchange(500, 500, -1, 0)


class ExchangeTests(unittest.TestCase):
    def setUp(self):
        self.costs = exchange.prices()
        self.lines = [
            "debugstring EE-AI 10 p2 cp income got=50/10/0/0/0 gatherers=1/1/0/0/0",
            "debugstring EE-AI 10 p3 cp income got=100/0/0/0/0 gatherers=1/0/0/0/0",
        ]

    def test_worker_class_names_and_short_death_labels_agree(self):
        # Training receipts carry full class names. Deaths may use the
        # generic worker label instead. Include the late boat suffix.
        names = ["citizen", "female_citizen", "boat"]
        names.extend(k for k in self.costs if "fishing_boat" in k)
        self.assertIn("s04_fishing_boat_bronze", names)
        self.assertIn("s13_digital_fishing_boat", names)
        warship = "s04_bronze_catapult_ship"
        self.lines.extend(
            f"debugstring EE-AI 11 p2 cp unit.death unit={name} x=1"
            for name in names + [warship]
        )
        own = exchange.inspect(self.lines, 11, self.costs)[2]
        workers = sum(self.costs[k] for k in names)
        self.assertEqual(own["worker"], workers)
        self.assertEqual(own["military"], self.costs[warship])
        self.assertEqual(own["loss"], workers + self.costs[warship])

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
