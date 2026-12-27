"""Check the Imperial mix without changing cost, defenders or staging."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import battery_mix as panel

s = panel.s


class Comparisons(unittest.TestCase):
    def test_same_formation_and_budget(self):
        cases = list(panel.attacks(3720, 8))
        self.assertEqual(len(cases), 48)
        self.assertEqual({b.seat for b in cases}, {1, 2})
        for ix in range(0, len(cases), 3):
            group = cases[ix:ix+3]
            self.assertEqual(len({s.cost(b.attack) for b in group}), 1)
            self.assertEqual([b.attack.count(s.BOMBARD) for b in group], [0, 2, 4])
            self.assertEqual([b.attack.count(s.BASILISK) for b in group], [4, 2, 0])
            self.assertEqual([b.attack.count(s.HALBERDIER) for b in group], [35, 33, 31])
            self.assertEqual(len({(b.defense, b.gap, b.width, b.facing, b.seat) for b in group}), 1)
            self.assertEqual(len({b.footprint for b in group}), 1)
            self.assertTrue(group[0].footprint)
            for b in group:
                self.assertEqual(s.Battle.read(b.record()), b)
                self.assertEqual(b.epoch, 7)

    def test_reverse_only_moves_mixed_guns(self):
        for a, b in zip(panel.attacks(3720, 2), panel.attacks(3720, 2, long_first=True), strict=True):
            self.assertEqual(a.attack[:4], b.attack[:4][::-1])
            self.assertEqual(a.attack[4:], b.attack[4:])
            self.assertEqual(a.defense, b.defense)
            self.assertEqual(a.footprint, b.footprint)


if __name__ == "__main__":
    unittest.main()
