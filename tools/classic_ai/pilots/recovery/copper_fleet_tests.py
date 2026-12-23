"""Cross-check boat replacement spending at the paired cutoff."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_fleet as fleet
from copper_fishing_tests import drop, train


class Fleet(unittest.TestCase):
    def test_soldiers_and_threat_use_the_last_view_before_each_boundary(self):
        def view(ms, counts):
            return f"EE-AI {ms} p2 next next.view epoch=3 cit=22 boats=11 army={counts} threat=123 rest"
        start, cutoff = 2_700_000, 3_600_000
        data = [view(start-1, "0/0"), view(start, "0/0"), view(start+1, "1/122"),
                view(cutoff-2, "4/350"), view(cutoff-1, "3/300").replace(" p2 ", " p1 "),
                drop(cutoff-1, 51, 109), view(cutoff, "2/111"), drop(cutoff, 52, 109)]
        early, late = fleet.land_forces(data, 2, cutoff+900_000)
        self.assertEqual((early["views"], early["outmatched"], early["exposed"]), (3, 2, 1))
        self.assertEqual((early["minute"], early["soldiers"], early["fish"]), (60, 4, 20))
        self.assertEqual((late["minute"], late["soldiers"], late["fish"]), (75, 2, 20))
        for bad in [[], [view(start+2, "2/1"), view(start, "2/3")], [view(start, "missing")]]:
            with self.assertRaises(ValueError):
                list(fleet.land_forces(bad, 2, cutoff))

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
