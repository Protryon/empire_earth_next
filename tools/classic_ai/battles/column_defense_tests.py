"""Exercises for the equal-price mounted reserve comparison."""

from dataclasses import replace
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import column_defense as cd
import scenarios as s


class ColumnDefenseTests(unittest.TestCase):
    def test_schedule(self):
        for columns, count, riders, sizes in ((False, 12, cd.RIDERS, (8, 16)),
                                             (True, 24, cd.ARMORED, (4, 8, 16))):
            games = list(cd.schedule(columns))
            expected = [(kind, n) for kind in riders for n in sizes]
            width = 1 + len(expected)
            self.assertEqual(len(games), count * width)
            for i in range(0, len(games), width):
                start = games[i]
                self.assertEqual(start.defense.count(s.PIKE), 44)
                forts = tuple(u for u in start.defense if u in s.BUILDINGS)
                for game, (kind, n) in zip(games[i+1:i+width], expected, strict=True):
                    self.assertEqual(game, s.Battle.read(game.record()))
                    self.assertEqual(game.attack, start.attack)
                    self.assertEqual(game.defense, forts + (s.PIKE,)*(44 - 2*n) + (kind,)*n)
                    self.assertEqual(s.cost(game.defense), s.cost(start.defense))
                    self.assertEqual(game.footprint, start.footprint)
                    self.assertEqual((game.response, game.guard_upgrades, game.epoch), ("hunt", "line", 5))

    def test_paid_line_stays_present(self):
        first = next(cd.schedule())
        for defense in ((s.KNIGHT,), (s.PIKE, s.TREBUCHET)):
            with self.assertRaisesRegex(ValueError, "Phalanx defense"):
                replace(first, defense=defense, footprint=())

    def test_unsupported_budget_fails_before_deployment(self):
        first = next(cd.schedule())
        with self.assertRaisesRegex(ValueError, "prices"):
            list(cd.group(replace(first, defense=(s.PIKE,)*42, footprint=())))


if __name__ == "__main__":
    unittest.main()
