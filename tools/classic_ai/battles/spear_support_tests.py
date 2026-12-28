"""Budget and replay checks for the Dark Age defense panel."""
from collections import Counter
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import spear_support as study


class SpearSupport(unittest.TestCase):
    def test_costs_and_age(self):
        for label, team in study.defenders():
            change = {"cross": 40, "sniper": 80}.get(label, 0)
            self.assertEqual(study.s.cost(team), study.BUDGET - change)
            for name in team:
                self.assertLessEqual(study.s.EPOCHS.index(study.s.objects()[name]["mEpoch"]), 4)
        for age in (4, 5):
            for _, enemy in study.enemies(age):
                self.assertEqual(study.s.cost(enemy), study.BUDGET)

    def test_both_seats_and_real_defense(self):
        seen = Counter()
        for b in study.battles([3932], [4, 5]):
            self.assertEqual(study.s.Battle.read(b.record()), b)
            self.assertEqual((b.order, b.response), ("groups", "defend"))
            seen[b.seed, b.epoch, b.seat, b.label] += 1
        self.assertEqual(len(seen), 96)
        self.assertEqual(set(seen.values()), {1})

    def test_same_counter_kind_different_weapons(self):
        for enemy in (study.s.PIKE, study.s.PILUM, study.s.PIKEMAN):
            values = [study.s.matchup(name, enemy) for name in (study.s.COMPOSITE, study.CROSSBOW)]
            self.assertEqual([v["counter_weight"] for v in values], [3, 3])
            self.assertGreater(values[1]["family_pct"], values[0]["family_pct"])
            self.assertGreater(values[1]["reload_s"], values[0]["reload_s"])


if __name__ == "__main__":
    unittest.main()
