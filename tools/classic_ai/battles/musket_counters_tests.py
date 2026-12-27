"""Check counter hints, shared deployment, force prices and first contact in the field."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import imperial_escorts
import musket_counters as panel
import score

s = panel.s


class Engagements(unittest.TestCase):
    def test_counter_hints_and_damage_are_separate(self):
        for enemy, rider, field in [(s.MUSKETEER, s.ROYAL, s.CULVERIN),
                                    (s.GRENADIER, s.IMPERIAL, s.BRONZE_CANNON)]:
            ratings = [s.matchup(name, enemy) for name in (rider, field, s.SHARPSHOOTER)]
            self.assertEqual([r["counter_weight"] for r in ratings], [5, 1, 0])
            self.assertEqual([r["family_pct"] for r in ratings], [150, 100, 1200])
            self.assertNotIn(field, s.GUNS)

    def test_buy_whole_units_up_to_the_cap(self):
        for budget, size in ((1200, 5), (2400, 7)):
            games = list(panel.cases(3772, budget=budget))
            self.assertEqual(len(games), size * 4)
            for i in range(0, len(games), size):
                group = games[i:i+size]
                self.assertEqual(len({(b.seat, b.footprint, b.width, b.facing, b.defense) for b in group}), 1)
                for j, b in enumerate(group):
                    self.assertEqual(s.cost(b.defense), budget)
                    self.assertEqual(s.cost(b.attack), budget * 15 // 16 if j == 3 else budget)
                    self.assertEqual(s.Battle.read(b.record()), b)

    def test_orders_change_without_moving_the_force(self):
        for a, b in zip(panel.cases(3773), panel.cases(3773, response="defend"), strict=True):
            self.assertEqual(list(a.slots()), list(b.slots()))
            self.assertEqual(a.footprint, b.footprint)
            self.assertEqual((a.response, b.response), ("classic", "defend"))
        self.assertTrue(all(len(b.attack) == len(b.defense) == 1 for b in panel.cases(3770, single=True)))

    def test_charge_sizes_and_frontage(self):
        cases = list(panel.charges(3776, 30))
        self.assertEqual(len(cases), 28)
        self.assertEqual(len({b.footprint for b in cases}), 1)
        self.assertEqual({len(b.attack) for b in cases}, {4, 6, 8, 10, 12, 15, 20})
        self.assertEqual({b.width for b in cases}, {4, 10})
        self.assertTrue(all(b.defense == (s.MUSKETEER,) * 30 and b.attack == (s.ROYAL,) * len(b.attack)
                            for b in cases))

    def test_field_guns_leave_the_siege_battery_in_place(self):
        variants = list(imperial_escorts.attacks(3788, 1, field=True))
        self.assertEqual(len(variants), 10)
        self.assertEqual(len({b.footprint for b in variants}), 1)
        self.assertEqual([s.cost(b.attack) for b in variants[:5]], [3400, 3375, 3350, 3325, 3380])
        for i, b in enumerate(variants):
            self.assertEqual(b.attack.count(s.CULVERIN), i % 5)
            self.assertEqual(sum(n in s.GUNS for n in b.attack), 4)

    def test_escort_prices_and_placement(self):
        cases = list(imperial_escorts.attacks(3756, 8))
        self.assertEqual(len(cases), 64)
        self.assertEqual({s.cost(b.attack) for b in cases}, {3400})
        for i in range(0, len(cases), 4):
            group = cases[i:i+4]
            self.assertEqual([b.attack.count(s.MUSKETEER) for b in group], [0, 24, 18, 18])
            self.assertEqual(len({(b.defense, b.seat, b.footprint, b.attack[:4]) for b in group}), 1)
            self.assertEqual(group[0].attack[:4], (s.BASILISK, s.BOMBARD) * 2)


class Contact(unittest.TestCase):
    def test_before_first_return_hit_is_strict(self):
        roster = {1: (1,), 2: (1,), 3: (1,), 4: (2,)}
        hits = [(3, 4, 1, 10), (4, 4, 2, 12), (4, 3, 4, 11), (7, 2, 4, 11)]
        result = score.first_contact(1, roster, hits, {1: (3, 4), 2: (4, 4), 3: (8, 4)}, 6)
        self.assertEqual(result, dict(first_attack_hit_ms=4, attack_hitters=1, lost_before_contact=1,
                                      damage_before_contact=10, lost_without_hit=2))

    def test_no_return_fire(self):
        result = score.first_contact(1, {1: (1,), 2: (2,)}, [(3, 2, 1, 10)], {1: (3, 2)}, 3)
        self.assertEqual(result["damage_before_contact"], 10)
        self.assertEqual(result["lost_before_contact"], 1)
        self.assertIsNone(result["first_attack_hit_ms"])


if __name__ == "__main__":
    unittest.main()
