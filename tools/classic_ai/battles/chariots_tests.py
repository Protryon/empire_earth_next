"""Check the Dark Age chariot panel against the unit catalog."""
from collections import Counter
from dataclasses import replace
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import chariots as study


class ChariotDefense(unittest.TestCase):
    def test_price_and_age(self):
        armies = [*study.attackers(), *study.defenders(), *study.support.enemies(4),
                  *study.replacements(), *study.raiders(), *study.standing_lines()]
        for label, units in armies:
            with self.subTest(label=label):
                self.assertEqual(study.s.cost(units), study.support.BUDGET)
                for name in set(units):
                    age = study.s.objects()[name]["mEpoch"]
                    self.assertLessEqual(study.s.EPOCHS.index(age), 4)

    def test_controls_add_opponents_without_replacing_the_pilot(self):
        pilot = list(study.battles([3861]))
        complete = list(study.battles([3861], controls=True))
        self.assertEqual(len(pilot), 64)
        self.assertEqual(len(complete), 112)
        # The deployment footprint grows to fit the larger control armies.
        paired = {(b.label, b.seat): b for b in complete}
        for b in pilot:
            other = paired[b.label, b.seat]
            self.assertLessEqual(set(b.footprint), set(other.footprint))
            self.assertEqual(b, replace(other, footprint=b.footprint))
        seen = Counter()
        for b in complete:
            self.assertEqual(study.s.Battle.read(b.record()), b)
            self.assertEqual((b.epoch, b.order, b.response), (4, "groups", "defend"))
            seen[b.label, b.seat] += 1
        self.assertEqual(len(seen), 112)
        self.assertEqual(set(seen.values()), {1})

    def test_refills_on_both_sides_of_the_upgrade(self):
        cases = list(study.battles([3871], refill=True, controls=True))
        self.assertEqual(len(cases), 108)
        pairs = {b.label: b for b in cases if b.seat == 1}
        self.assertEqual(len(pairs), 54)
        for name, b in pairs.items():
            if "-simple_" in name:
                after = pairs[name.replace("-simple_", "-composite_")]
                upgraded = tuple(study.s.COMPOSITE if n == study.SIMPLE else n for n in b.defense)
                self.assertEqual(replace(b, defense=upgraded, label=after.label), after)

    def test_same_ground_for_each_lineup(self):
        for panel in ({}, {"standing": True}, {"refill": True}, {"field": True}):
            with self.subTest(panel=panel):
                cases = list(study.battles([3883], controls=True, **panel))
                tiles = {(x, y) for b in cases for _, _, x, y in b.slots()}
                self.assertEqual({b.footprint for b in cases}, {tuple(sorted(tiles))})

    def test_full_army_uses_the_same_ground_and_budget(self):
        cases = list(study.battles([3883], field=True, controls=True))
        self.assertEqual(len(cases), 144)
        self.assertEqual(len({b.footprint for b in cases}), 1)
        pairs = Counter((b.attack, b.gap, b.facing, b.width, b.seat) for b in cases)
        self.assertEqual(len(pairs), 18)
        self.assertEqual(set(pairs.values()), {8})
        for b in cases:
            self.assertEqual(study.s.Battle.read(b.record()), b)
            self.assertEqual(study.s.cost(b.defense), 2720)
            self.assertEqual(study.s.cost(b.attack), 2720)
            self.assertLessEqual(len(b.defense), 36)
            if b.label.endswith("_base"):
                self.assertEqual(len(b.defense), 36)
                self.assertEqual(b.defense.count(study.s.CATAPHRACT), 8)

    def test_standing_pairs(self):
        cases = list(study.battles([3875], standing=True, controls=True))
        self.assertEqual(len(cases), 88)
        self.assertEqual(len({b.footprint for b in cases}), 1)
        pairs = Counter((b.attack, b.gap, b.facing, b.width, b.seat) for b in cases)
        self.assertEqual(len(pairs), 22)
        self.assertEqual(set(pairs.values()), {4})


if __name__ == "__main__":
    unittest.main()
