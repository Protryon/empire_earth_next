"""Check reserve decisions before considering any combat outcomes."""
from collections import Counter
from dataclasses import replace
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import reserve_choice as choice
import reserve_marches as marches
import scenarios as s


class ReserveChoice(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.entries = list(choice.cases())

    def test_direct_hits_against_target_weapon_and_armor(self):
        # A bow hits a spear for 9 * 1.5, rounded to 14. Reverse direction
        # has no 50% bonus and the target absorbs 3 of the 24 damage.
        self.assertEqual(choice.rate(s.BOW, s.PIKE), 7)
        self.assertEqual(choice.rate(s.PIKE, s.BOW), 10.5)
        self.assertEqual(choice.rate(s.BOW, s.GUN), 0.5)
        self.assertEqual(choice.rate(s.GUN, s.PIKE), 85/8)

    def test_movement_cost_uses_mobile_reach_and_speed(self):
        hp, power, walk = choice.projection(Counter({s.PIKE: 3}), Counter({s.BOW: 8}))
        self.assertEqual((hp, power), (3*155, 3*10.5))
        self.assertAlmostEqual(walk, (4-0.5)/0.6)
        _, _, walk = choice.projection(Counter({s.BOW: 8}), Counter({s.PIKE: 3}))
        self.assertEqual(walk, 0)
        with self.assertRaises(ValueError):
            choice.projection(Counter({s.BARRACKS: 1}), Counter({s.BOW: 3}))

    def test_exactly_one_choice_before_each_combat(self):
        self.assertEqual(len(self.entries), 192)
        choices = choice.plans(self.entries)
        picked = Counter()
        for option, (_, battle) in zip(choices, self.entries, strict=True):
            self.assertEqual(option["budget"], s.cost(battle.defense[3:]))
            if option["picked"]:
                picked[battle.label, option["variant"]] += 1
        self.assertEqual(picked, {(label, variant): 8 for label, variant in zip(
            ("swords", "mixed", "riders", "chariots", "longbows", "knights"),
            ("dart", "bow", "foot", "bow", "bow", "bow"), strict=True)})

    def test_missing_repeated_or_different_formation_rejected(self):
        a, b = self.entries[0]
        for invalid in (self.entries[1:], self.entries+self.entries[:1],
                        [(a, replace(b, gap=16, footprint=()))]+self.entries[1:],
                        [(a | dict(budget=2300), b)]+self.entries[1:]):
            with self.assertRaises(ValueError):
                choice.plans(invalid)

    def test_unseen_rear_units_do_not_change_front_estimate(self):
        _, b = self.entries[0]
        self.assertNotIn(s.GUN, marches.front(b))
        self.assertEqual(marches.battery(b).count(s.GUN), 1)
        other = replace(b, attack=b.attack+(s.GUN,)*2, footprint=())
        self.assertEqual(choice.estimate(b, marches.front(b)), choice.estimate(other, marches.front(other)))
        self.assertNotEqual(choice.estimate(b), choice.estimate(other))

    def test_glimpses_are_paired_between_seats_and_complete(self):
        rows = marches.partial(self.entries[:16])
        self.assertEqual(rows[::2], rows[1::2])
        for start in range(0, 16, 8):
            for field, count in (("front", 1), ("battery", 1), ("samples", 32)):
                self.assertEqual(sum(r[field] for r in rows[start:start+8:2]), count)


if __name__ == "__main__":
    unittest.main()
