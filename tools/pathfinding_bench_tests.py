"""Offline checks of movement metrics. Run the game fixtures with pathfinding_bench.py."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import pathfinding_bench as bench


class MovementTests(unittest.TestCase):
    def test_chain_is_connected_even_when_ends_are_distant(self):
        self.assertFalse(bench.split([(0, 0), (12, 0), (6, 0)]))
        self.assertTrue(bench.split([(0, 0), (12, 0), (5, 0)]))

    def test_arrival_requires_the_whole_group_at_once(self):
        frames = [{1: (3, 0), 2: (4, 0)}, {1: (4, 0), 2: (0, 0)}]
        result = bench.measure((0, 0), frames)
        self.assertEqual(result["arrival_s"], {1: 0, 2: 1})
        self.assertEqual(result["missed"], [])
        self.assertEqual(result["outside_final"], [1])
        self.assertEqual(result["far_final"], [])
        self.assertIsNone(result["intact_s"])

    def test_split_and_reunion(self):
        apart = {1: (0, 0), 2: (7, 0)}
        together = {1: (0, 0), 2: (1, 0)}
        result = bench.measure((0, 0), [apart] * 6 + [together] * 30)
        self.assertEqual(result["longest_split_s"], 5)
        self.assertFalse(result["split_final"])
        self.assertEqual(result["intact_s"], 6)
        self.assertEqual(result["stalled"], [])

    def test_stationary_at_goal_is_not_a_stall(self):
        frames = [{1: (0, 0), 2: (8, 0)}] * 21
        self.assertEqual(bench.measure((0, 0), frames[:-1])["stalled"], [])
        result = bench.measure((0, 0), frames)
        self.assertEqual(result["missed"], [2])
        self.assertEqual(result["stalled"], [2])
        self.assertEqual(result["far_final"], [2])
        self.assertTrue(result["split_final"])

    def test_trace_validation(self):
        lines = ["order solo 1 1 1 ok 1"] + [f"sample {t * 1000} 1:1:1" for t in range(121)]
        self.assertEqual(bench.read_seat(lines, "solo", 5)["intact_s"], 0)
        self.assertIsNone(bench.read_seat(["skip"], "group", 5))
        for bad in [lines[:-1], [], ["order solo 1 1 1 refused 0"] + lines[1:],
                    lines[:-1] + [lines[-2]], lines[:-1] + ["sample 120000 1:-1:-1"],
                    lines[:-1] + ["sample 120000 2:1:1"]]:
            with self.assertRaises(ValueError):
                bench.read_seat(bad, "solo", 5)


if __name__ == "__main__":
    unittest.main()
