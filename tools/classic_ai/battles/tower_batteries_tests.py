import sys
from collections import Counter
from pathlib import Path
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import tower_batteries as t


class TowerBatteries(unittest.TestCase):
    def test_only_orders_vary(self):
        for panel, pairs in (("mixed", 48), ("guarded", 96)):
            rows = list(t.cases(panel))
            self.assertEqual(len(rows), 2*pairs)
            self.assertEqual(Counter(r.seat for r in rows), {1: pairs, 2: pairs})
            for base, pilot in zip(rows[::2], rows[1::2], strict=True):
                self.assertEqual(base.epoch, 5)
                self.assertEqual(base.order, "classic")
                self.assertEqual(t.replace(base, order="pilot"), pilot)
                self.assertEqual(t.s.Battle.read(pilot.record()), pilot)

    def test_three_conversions_share_one_control(self):
        controls = list(t.guarded())
        trials = list(t.cases("upgrades"))
        self.assertEqual(len(trials), 3*len(controls))
        for i, base in enumerate(controls):
            guns, foot, both = trials[3*i:3*i+3]
            for trial in (guns, foot, both):
                self.assertEqual(t.replace(trial, attack=base.attack), base)
                self.assertEqual(t.positions(base), t.positions(trial))
                self.assertEqual(trial.epoch, base.epoch)
                self.assertEqual(t.s.cost(base.attack), t.s.cost(trial.attack))
            self.assertEqual(set(guns.attack), {t.s.TREBUCHET, t.s.PIKE})
            self.assertEqual(set(foot.attack), {t.s.GUN, t.s.PIKEMAN})
            self.assertEqual(set(both.attack), {t.s.TREBUCHET, t.s.PIKEMAN})


if __name__ == "__main__":
    unittest.main()
