"""Recombine an opening and a replay without double counting the inherited losses."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import opening_handoff as handoff


def row(**updates):
    base = {side + key: 0 for side in handoff.SIDES for key in handoff.TOTALS + handoff.SNAPSHOT}
    base.update(sample_ms=120_000, end_ms=140_000, result="cap")
    return dict(base, **updates)


class Accounting(unittest.TestCase):
    def setUp(self):
        self.full = row(deposited=900, military_cost=160, worker_cost=100, land_combat_deaths=2,
                        workers=30, army=6, enemy_deposited=450, enemy_military_cost=70,
                        enemy_support_cost=40, enemy_army=4)
        self.replay = row(deposited=300, military_cost=100, worker_cost=50, land_combat_deaths=1,
                          workers=30, army=6, enemy_deposited=200, enemy_military_cost=30, enemy_army=4)
        self.trial = row(deposited=400, military_cost=60, workers=32, army=11,
                         enemy_deposited=250, enemy_military_cost=110, enemy_army=3,
                         result="win", end_ms=125_000)

    def test_absolute_scores_charge_the_opening_once(self):
        a = handoff.combine("first", "second", self.full, self.replay, self.trial)
        self.assertEqual((a["deposited"], a["enemy_deposited"]), (1000, 500))
        self.assertEqual((a["military_cost"], a["enemy_military_cost"]), (120, 150))
        self.assertEqual((a["land_combat_deaths"], a["worker_cost"], a["enemy_support_cost"]), (1, 50, 40))
        self.assertEqual(a["deposit_net_advantage"], (1000 - 120 - 50) - (500 - 150 - 40))
        self.assertEqual((a["military_exchange"], a["relative_military_exchange"]), (30, 120.0))
        self.assertEqual((a["result"], a["end_ms"], a["army"], a["enemy_army"]), ("win", 125_000, 11, 3))

    def test_unchanged_replay_recovers_the_original_game(self):
        r = handoff.combine("a", "a", self.full, self.replay, self.replay)
        self.assertEqual(self.full, {k: r[k] for k in self.full})

    def test_control_mismatch(self):
        for field, value in (("workers", 31), ("enemy_army", 7), ("military_cost", 300), ("sample_ms", 121000)):
            with self.subTest(field=field), self.assertRaises(ValueError):
                handoff.combine("a", "b", self.full, dict(self.replay, **{field: value}), self.trial)


class CrossedPolicies(unittest.TestCase):
    def setUp(self):
        settings = dict(seat=2, seed=9, at=119_000, first=119_050, setup={"resources": "low"})
        self.a = dict(settings, original="first", trial="later B", last=210000)
        self.b = dict(settings, original="second", trial="later A", last=240000)
        self.seats = {"first": ["enemy", "A"], "later B": ["enemy", "B"],
                      "second": ["enemy", "B"], "later A": ["enemy", "A"]}

    def check(self):
        with patch.object(handoff.territory_rows, "modules", side_effect=lambda f, p: self.seats[f][p - 1]):
            handoff.validate(self.a, self.b)

    def test_different_finishes_can_share_a_cutoff(self):
        self.check()

    def test_both_openings_must_switch_at_the_same_tick(self):
        self.b["at"] += 1
        with self.assertRaises(ValueError):
            self.check()

    def test_both_trials_must_actually_swap_the_policies(self):
        self.seats["later B"][1] = "A"
        with self.assertRaises(ValueError):
            self.check()

    def test_opponent_must_be_identical_across_openings(self):
        self.seats["second"][0] = self.seats["later B"][0] = "other"
        with self.assertRaises(ValueError):
            self.check()


if __name__ == "__main__":
    unittest.main()
