"""Cross-check boat replacement spending at the paired cutoff."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_fleet as fleet
from copper_fishing_tests import drop, train


class Fleet(unittest.TestCase):
    def test_lost_before_first_delivery_and_after_a_ship_attack(self):
        death = "EE-AI 35 p2 next next.death unit=boat x=14 y=48 d=24 killer=1:s03_copper_frigate:n id=50"
        data = [train(1), train(2).replace("a=2000", "a=4005"), drop(3, 51, 109), death,
                death.replace("35 p2", "50 p2").replace("id=50", "id=51"),
                train(60).replace("a=2000", "a=3007"), train(61)]
        r = fleet.measure(data, 2, 60)
        self.assertEqual((r["fishing_food"], r["boats_ordered"], r["warships_ordered"]), (20, 2, 1))
        self.assertEqual((r["lost_boats"], r["sunk_by_ship"], r["lost_without_delivery"]), (2, 2, 1))
        self.assertEqual((r["lost_near_previous_2m"], r["first_sunk_ms"]), (1, 35))

    def test_refuse_an_inconsistent_report(self):
        row = dict(seed=1, seat=2, offset=1, policy="late", sample_ms=4_500_012,
                   paid=1, lost_boats=0, fish_60=20)
        totals = dict(boats_ordered=1, lost_boats=0, fishing_food=20)
        self.assertEqual(fleet.check(row, totals)["seed"], 1)
        for change in (dict(paid=2), dict(lost_boats=1), dict(fish_60=21)):
            with self.assertRaises(ValueError):
                fleet.check(row | change, totals)


if __name__ == "__main__":
    unittest.main()
