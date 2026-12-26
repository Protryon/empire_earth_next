"""Regression checks for the Copper tower fixtures and health validation."""
from collections import Counter
from dataclasses import replace
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import sampsons as study
import scenarios as s
import score


class EarlyFights(unittest.TestCase):
    def test_troops_and_ages(self):
        b = next(study.cases())
        self.assertEqual((b.minimum_epoch, b.epoch), (2, 2))
        self.assertEqual(s.Battle.read(b.record()), b)
        with self.assertRaises(ValueError):
            replace(b, start_epoch=1)
        with self.assertRaises(ValueError):
            replace(b, attack=(s.PIKE,))
        with self.assertRaises(ValueError):
            replace(b, defense=(s.TOWER,))
        older = replace(b, start_epoch=None)
        self.assertNotIn("start_epoch", older.record())
        self.assertEqual(s.Battle.read(older.record()).epoch, 3)

    def test_schedule(self):
        cases = list(study.cases())
        self.assertEqual(len(cases), 672)
        self.assertEqual(len({b.encounter() for b in cases}), len(cases))
        self.assertEqual(Counter(b.seat for b in cases), {1:336, 2:336})
        self.assertEqual(sum("citizen" in b.defense for b in cases), 336)
        for b in cases:
            if b.repair:
                self.assertIn(replace(b, label=b.label.replace("_repair", "_idle"), repair=False), cases)

    def test_substitution(self):
        for ident, troops in study.ROSTERS.items():
            n = troops.count(study.SAMPSON)
            self.assertEqual(study.line(ident, n), troops)
            self.assertEqual(study.line(ident, 0),
                             tuple(study.MACE if unit == study.SAMPSON else unit for unit in troops))
            for wrong in (n+1, -1, 0.5):
                with self.assertRaises(ValueError):
                    study.line(ident, wrong)

    def test_crew_stats_depend_on_age_and_defending_seat(self):
        for epoch, seat, hp, maximum, attack in ((2,1,65,65,5), (2,2,84,84,5), (3,1,110,110,8), (3,2,130,129,8)):
            b = replace(next(study.cases()), start_epoch=epoch, seat=3-seat)
            data = dict(hp=hp, max=maximum, attack=attack)
            self.assertEqual(score.crew_start(b, seat, data), hp)
            for key in data:
                for delta in (-1, 1):
                    with self.assertRaises(ValueError):
                        score.crew_start(b, seat, data | {key:data[key]+delta})
            with self.assertRaises(ValueError):
                score.crew_start(b, 3-seat, data)

    def test_exception_does_not_extend_to_other_battles(self):
        b = replace(next(study.cases()), attack=(s.PIKE,), start_epoch=3)
        with self.assertRaises(ValueError):
            score.crew_start(b, 2, dict(hp=130, max=129, attack=8))
        self.assertEqual(score.crew_start(b, 2, dict(hp=129, max=129, attack=8)), 129)


if __name__ == "__main__":
    unittest.main()
