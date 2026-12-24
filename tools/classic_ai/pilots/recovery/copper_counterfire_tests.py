"""Tests for matched post-Copper checks of siege tactics."""
import sys
from pathlib import Path
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_counterfire as cf
from playtest_pressure_tests import message


def order(ms, verb, ids="feed", who=1, result="ok"):
    return f"EE-AI {ms} p{who} next next.cmd {verb} n=2 a=5 b=0 ids={ids} first=5 result={result}"


class Combat(unittest.TestCase):
    def test_metal_counts_deliveries_in_the_last_ten_minutes(self):
        prior = dict(ms=1200111, gathered=120)
        series = {seat:{40:prior, 60:dict(ms=1800222)} for seat in (1, 2)}
        row = dict(sample_ms=1800222, deposited_gold=450, deposited_iron=100,
                   enemy_deposited_gold=200, enemy_deposited_iron=200)
        earlier = dict(deposited_gold=120, deposited_iron=0, enemy_deposited_gold=100, enemy_deposited_iron=0)
        run = SimpleNamespace(seat=2, game=(None, None, series))
        with patch.object(cf.audit.territory, "deliveries", return_value=earlier) as deliveries:
            result = cf.recent(run, row, [])
        self.assertEqual(deliveries.call_args.args[1:3], (2, 1200111))
        self.assertEqual(result, dict(recent_metal=430, enemy_recent_metal=300, metal_gap=130))
        series[1][40] = dict(prior, ms=1199000)
        with self.assertRaisesRegex(ValueError, "unmatched metal"):
            cf.recent(run, row, [])

    def test_siege_must_still_match_the_opening(self):
        with self.assertRaisesRegex(ValueError, "general group"):
            list(cf.compare(None, 1, 1, 0, "siege", "livegun", ("siege.lua",), {}, False, from_start=True))

    def test_move_must_follow_matching_accepted_attack_within_tick(self):
        lines = [order(1, "move"), order(1, "attack"), order(1, "move", "ef00"),
                 order(1, "move", who=2), order(1, "move", result="busy"), order(2, "move"),
                 order(3, "attack"), order(3, "move"), order(3, "move"), order(4, "attack"), order(4, "move")]
        self.assertEqual(cf.replacements(lines, 1, 4), dict(attack_then_move=1, moved_members=2))

    def test_tower_contact_requires_own_gun_and_damage_to_its_target(self):
        post = "fort.volley group=9 gun=32 target=90 type=b_guard_tower_bronze"
        lines = [message(1, post, seat=2), message(2, post, seat=1),
                 "EE-AI 3 p1 combat hit source=32 victim=91 owner=2 hp=250",
                 message(4, "fort.withdraw group=9 target=90 n=3", seat=1),
                 "EE-AI 5 p1 combat hit source=32 victim=90 owner=2 hp=125",
                 "EE-AI 6 p2 cp building.lost unit=b_guard_tower_bronze id=90 built=1 last_owner=1 last=32",
                 "EE-AI 7 p2 cp building.lost unit=b_guard_tower_bronze id=91 built=0 last_owner=1 last=32"]
        self.assertEqual(cf.plan(lines, 1), dict(contacts=1, first_ms=2, guard_towers=1))
        row = cf.combat(lines, 1, 5)
        self.assertEqual((row["withdrawn"], row["towers_hit"], row["gun_on_tower"]), (3, 0, 0))
        row = cf.combat(lines, 1, 8)
        self.assertEqual((row["gun_on_tower"], row["towers_hit"], row["attacked_taken"]), (125, 1, 1))
        self.assertEqual((row["towers_taken"], row["last_by_gun"]), (1, 1))

    def test_cases_cannot_count_a_seed_twice_for_one_seat_and_offset(self):
        r = dict(seed="2", seat="2", offset="5")
        self.assertEqual(list(cf.cases([r, dict(r, seat="1")])), [(2, 2, 5), (2, 1, 5)])
        for rows in ([], [r, r], [dict(r, seat="3")], [dict(r, offset="8")]):
            with self.assertRaises(ValueError):
                list(cf.cases(rows))


if __name__ == "__main__":
    unittest.main()
