"""Keep the opposition fixed across all six choices of raiders."""

from collections import Counter
from dataclasses import replace
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import raid_rosters as r


class RosterTests(unittest.TestCase):
    def test_price_and_field(self):
        cases = r.schedule()
        self.assertEqual(144, len(cases))
        self.assertEqual(len({b.encounter() for b in cases}), len(cases))
        original = [b for b in r.raid.panel() if b.label.startswith("mounted_")]
        self.assertEqual(24, len(original))
        for i, ref in enumerate(original):
            block = cases[6*i:6*i+6]
            self.assertEqual(block[0], replace(ref, retreat_tiles=18))
            self.assertEqual({(b.attack[r.FOOT], b.attack[r.HORSE]) for b in block},
                             {(u, c) for u in (r.raid.V, r.s.COMPOSITE, r.s.LONGBOW)
                              for c in (r.s.CATAPHRACT, r.s.KNIGHT)})
            for b in block:
                self.assertEqual(b, replace(block[0], attack=b.attack))
                self.assertEqual(3150, r.s.cost(b.attack))
                self.assertEqual(36, len(b.attack))
                self.assertEqual(7, Counter(b.attack)[r.s.PIKEMAN])
                self.assertEqual(14, Counter(b.attack)[b.attack[r.HORSE]])
                for before, after in zip(ref.attack, b.attack, strict=True):
                    if before == r.raid.V:
                        self.assertEqual(after, b.attack[r.FOOT])
                    elif before == r.raid.C:
                        self.assertEqual(after, b.attack[r.HORSE])
                    else:
                        self.assertEqual(after, before)

    def test_replay_roundtrip(self):
        for b in r.schedule() + r.schedule(extended=True):
            self.assertEqual(r.s.Battle.read(b.record()), b)

    def test_new_opponents_and_split_lines(self):
        games = r.schedule(extended=True)
        self.assertEqual(120, len(games))
        self.assertEqual(len({g.encounter() for g in games}), len(games))
        self.assertFalse({b.seed for b in games} & {b.seed for b in r.schedule()})
        for i in range(0, len(games), 5):
            block = games[i:i+5]
            self.assertEqual(block[0].attack, r.MOUNTED)
            self.assertEqual(block[0].defense[-6:], ("citizen",) * 6)
            for b in block:
                self.assertEqual(b, replace(block[0], attack=b.attack))
                self.assertEqual(3150, r.s.cost(b.attack))
                self.assertEqual(36, len(b.attack))
            partial = Counter(block[4].attack)
            self.assertEqual(partial, {r.raid.V: 7, r.raid.C: 7, r.s.KNIGHT: 7,
                                       r.s.LONGBOW: 8, r.s.PIKEMAN: 7})


if __name__ == "__main__":
    unittest.main()
