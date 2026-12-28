"""Check common observation windows and the distance bands used to study reinforcements."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import defense_reach as reach
from artillery_windows_tests import line


class Observations(unittest.TestCase):
    def test_first_tick_and_half_open_limit(self):
        a = [b"CT 1 ms=1 rng=a", b"CT 2 ms=2 rng=b", b"CT 3 ms=3 rng=c"]
        b = [a[0], b"CT 2 ms=2 rng=c", a[2]]
        self.assertEqual(reach.boundary(a, b, 3), 2)
        self.assertIsNone(reach.boundary(a, b, 2))
        self.assertIsNone(reach.boundary(a, a, 3))

    def test_refuse_missing_or_misaligned_ticks(self):
        a = [b"CT 1 ms=1 rng=a", b"CT 2 ms=2 rng=a"]
        for bad in ([], a[:1], [a[0], a[0]], [a[1]], [b"ms=1"]):
            with self.assertRaises(ValueError):
                reach.boundary(a, bad, 2)

    def test_same_step_and_absent_orders(self):
        both = [(5, "move")]
        self.assertEqual(reach.first_order(both, both), (None, ("", "")))
        self.assertEqual(reach.first_order(both + [(5, "attack")], both + [(5, "train")]),
                         (5, ("attack", "train")))
        self.assertEqual(reach.first_order(both, []), (5, ("move", "")))
        self.assertEqual(reach.first_order([(7, "attack")], both), (5, ("", "move")))

    def test_distance_from_town_by_integer_tile_and_unit_cost(self):
        def loss(t, distance, name="inf", seat=1):
            return line(t, f"cp unit.death unit={name} d={distance}", seat)
        deaths = [loss(0, 12), loss(1, 16), loss(2, -1), loss(2, 17), loss(3, 25, "gun"),
                  loss(4, 26), loss(5, 20, seat=2), loss(5, 18, "priest"),
                  loss(6, 20, "pathpoint"), loss(7, 1, "citizen"), loss(8, 48)]
        self.assertEqual(reach.positions(deaths, 1, 1, 8, {"inf": 60, "gun": 200, "citizen": 50, "priest": 100}),
                         dict(home=1, home_cost=60, near=2, near_cost=260, far=1, far_cost=60,
                              unknown=1, unknown_cost=60))


if __name__ == "__main__":
    unittest.main()
