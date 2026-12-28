"""Check formations against their shared territory, price limits and actual counter kinds."""
from dataclasses import replace
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import line_support as study

s = study.s


class Lines(unittest.TestCase):
    def test_support_prices(self):
        for age in study.UNITS:
            for name, team in [*study.attackers(age), *study.guards(age)]:
                self.assertEqual(s.cost(team), study.LIMIT - (40 if name in ("mounted", "horse") else 0))
            groups = dict(study.attackers(age))
            for n in (4, 6, 10):
                self.assertEqual(groups[f"lead{n}"], groups[f"rear{n}"][::-1])

    def test_counter_kinds_and_reach(self):
        for gun, heavy, ranged in study.UNITS.values():
            self.assertGreater(s.matchup(heavy, gun)["counter_weight"], 0)
            self.assertGreater(s.matchup(ranged, heavy)["counter_weight"], 0)
            self.assertGreater(s.matchup(ranged, heavy)["reach"], s.matchup(heavy, ranged)["reach"])

    def test_common_footprint(self):
        for age, count in [(6, 96), (7, 100), (8, 64)]:
            cases = list(study.cases(3820, age, "classic"))
            self.assertEqual(len(cases), count)
            self.assertEqual(len(set(cases)), count)
            for name, guards in study.guards(age):
                group = [b for b in cases if b.defense == guards]
                self.assertEqual({b.seat for b in group}, {1, 2})
                self.assertEqual(len({b.footprint for b in group}), 1)
                self.assertEqual({b.epoch for b in group}, {age})
                self.assertEqual({b.response for b in group}, {"classic"})
                self.assertTrue(all(b.label.startswith(name+"-") for b in group))
            for b in cases:
                self.assertEqual(s.Battle.read(b.record()), b)

    def test_groups_change_orders_only(self):
        cases = list(study.screened(3826, 7))
        self.assertEqual(len(cases), 120)
        for a, b in zip(cases[::2], cases[1::2], strict=True):
            self.assertIn(s.ROYAL, a.attack)
            self.assertIn(s.MUSKETEER, a.attack)
            self.assertEqual(replace(a, order="groups"), b)

    def test_cavalry_mix_obeys_the_same_budget_and_footprint(self):
        for age, (gun, close, mounted) in study.UNITS.items():
            for heavy in (False, True):
                games = list(study.cavalry_cases(3808, age, "classic", "groups", heavy))
                self.assertEqual(len(games), 100)
                for riders in (0, 4, 10, 14, 20):
                    batch = [b for b in games if b.defense.count(close) == riders]
                    self.assertEqual(len(batch), 20)
                    self.assertEqual(len({b.footprint for b in batch}), 1)
                for battle in games:
                    self.assertEqual(s.cost(battle.defense), study.LIMIT)
                    self.assertLessEqual(s.cost(battle.attack), study.LIMIT)
                    self.assertGreater(s.cost(battle.attack) + s.prices()[gun], study.LIMIT)
                    self.assertEqual((battle.order, battle.response), ("groups", "classic"))
                    self.assertEqual(s.Battle.read(battle.record()), battle)
            team = study.formation(age, 4, 8)
            self.assertEqual((team.count(gun), team.count(close), team.count(mounted)), (10, 4, 8))
            with self.assertRaises(ValueError):
                study.formation(age, 20, 1)


if __name__ == "__main__":
    unittest.main()
