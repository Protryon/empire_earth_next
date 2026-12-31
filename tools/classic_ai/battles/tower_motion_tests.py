"""The firing lane must be in range, paired, and free of other units."""

from dataclasses import replace
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import tower_motion as motion


class TowerMotion(unittest.TestCase):
    def test_same_deployment(self):
        cases = list(motion.schedule())
        self.assertEqual(len(cases), 84)
        for a, b in zip(cases[::2], cases[1::2], strict=True):
            self.assertEqual(a.order, "tower_stop")
            self.assertEqual(replace(a, order="tower_cross"), b)
            self.assertEqual(motion.s.Battle.read(a.record()), a)
        with self.assertRaises(ValueError):
            replace(a, defense=(motion.s.PIKE,))
        with self.assertRaises(ValueError):
            replace(b, attack=b.attack * 2)

    def test_common_entry_and_boundary(self):
        lines = [
            "EE-AI 500 p2 next next.print battle.unit id=21 hp=100 x=10 y=10",
            "EE-AI 600 p1 next next.print battle.unit id=11 hp=600 x=20 y=10 range=400",
            "EE-AI 7000 p1 combat hit source=11 victim=21 hp=13",
            "EE-AI 8000 p2 next next.print battle.cross type=test",
            "EE-AI 8000 p2 next next.print battle.motion x=17 y=8 hp=87",
            "EE-AI 8100 p1 combat hit source=11 victim=21 hp=40",
            "EE-AI 9000 p2 next next.print battle.motion x=17 y=10 hp=47",
            "EE-AI 38000 p1 combat hit source=11 victim=21 hp=47",
        ]
        row = motion.measure(lines, 2)
        self.assertEqual(row, dict(entry_ms=8000, hp=87, damage=40, hits=1,
                                   remaining=47, samples=2, tiles=2))
        for old, new in [("x=17 y=8", "x=14 y=8"), ("source=11", "source=12"),
                         ("battle.cross", "missing"), ("hp=40", "hp=90")]:
            with self.assertRaises(ValueError):
                motion.measure([line.replace(old, new) for line in lines], 2)


if __name__ == "__main__":
    unittest.main()
