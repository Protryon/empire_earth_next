"""Test the armies, both seat directions and the exact replay order."""
from collections import Counter
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import mixed_targets as study


class MixedTargets(unittest.TestCase):
    def test_two_distinct_lines_share_the_budget(self):
        for age in study.ROSTERS:
            for team in study.forces(age).values():
                self.assertEqual(len(set(team)), 2)
                self.assertEqual(study.s.cost(team), 1680)
                for name, count in Counter(team).items():
                    self.assertEqual(study.s.cost([name]) * count, 840)

    def test_both_sides_and_responses_use_one_deployment(self):
        fights = list(study.battles([3910]))
        self.assertEqual(len(fights), 256)
        pairs = Counter()
        footprints = {}
        for b in fights:
            self.assertEqual(b.order, "groups")
            self.assertEqual(study.s.Battle.read(b.record()), b)
            self.assertIn(b.epoch, range(2, 6))
            self.assertIn(b.response, ("defend", "classic"))
            pairs[b.epoch, b.label, b.response, b.seat] += 1
            schedule = b.epoch, b.defense
            self.assertEqual(footprints.setdefault(schedule, b.footprint), b.footprint)
        self.assertEqual(len(footprints), 16)
        self.assertEqual(len(pairs), 256)


if __name__ == "__main__":
    unittest.main()
