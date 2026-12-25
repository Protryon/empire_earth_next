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
    def test_single_tower_death_writes_a_numeric_worker_count(self):
        lost = "EE-AI 50 p1 cp unit.death unit=infantry id=3 killer=2:b_guard_tower_middle:t"
        result = cf.combat([lost], 1, 80)
        self.assertEqual((result["fallen"], str(result["fallen_workers"])), (1, "0"))

    def test_longer_games_require_the_right_seat_and_the_right_kind_of_timeout(self):
        b, c = (Path("a"), Path("b")), (Path("late1"), Path("late2"))
        a = dict(seed=2, seat=2, offset=0, policy="home", sample_ms=8, result="win")
        d = dict(a, policy="test", result="cap")
        with patch.object(cf.winners, "checked_finish", return_value={"final_result": "loss"}) as follow:
            self.assertEqual(list(cf.finishes([a, d], b, c))[0]["policy"], "test")
            run, path = follow.call_args.args
            self.assertEqual((run.path, path), (Path("b/rngtest00/2"), c[1]))
            self.assertEqual(list(cf.finishes([dict(a, result="cap"), d], b, c)), [])
            self.assertEqual(len(list(cf.finishes([dict(a, result="cap"), d], b, c, all_caps=True))), 2)
            with self.assertRaisesRegex(ValueError, "unmatched"):
                list(cf.finishes([a, dict(d, seat=1)], b, c))

    def test_first_control_member_is_followed_only_after_the_order_and_until_the_shared_stop(self):
        def hit(ms, seat=1, src=5, target=7):
            return f"EE-AI {ms} p{seat} combat hit source={src} victim={target} owner={3-seat} x=1 y=2 hp=9"
        stream = [order(1, "attack").replace("a=5", "a=7"), order(1, "move", result="busy"), hit(1), hit(2, src=15),
                  hit(5), hit(7, 2, 7, 5), hit(8, target=9), "EE-AI 9 p1 cp unit.death id=5", hit(10)]
        row = cf.first_move(stream, 1, order(1, "move").partition("next.cmd ")[2], 1, 10)
        self.assertEqual((row["member"], row["selected"], row["lead_attack"], row["lead_move"]), ("5", 2, 1, 0))
        self.assertEqual((row["first_hit"], row["received"], row["dealt"], row["died"]), (4, 9, 18, 1))
        self.assertEqual((row["lead_overwrite"], row["lead_target"], row["to_target"]), (0, "7", 9))
        stream.insert(1, order(1, "move"))
        self.assertEqual(cf.first_move(stream, 1, order(1, "move").partition("next.cmd ")[2],
                                       1, 10)["lead_overwrite"], 1)
        self.assertIsNone(cf.first_move(stream, 1, "train n=1", 1, 10)["member"])

    def test_maps_share_the_same_seats_and_draws_and_have_equal_weight(self):
        games = [dict(seed=n, seat=s, offset=i, policy=policy, sample_ms=600, jobs=delta if policy=="b" else 0)
                 for s in (2, 1) for i in (1, 0)
                 for n, delta in enumerate((1, 2, 60)) for policy in ("a", "b")]
        def effect(rows):
            return next(cf.map_effects(rows, "a", "b", ("jobs",)))
        r = effect(games)
        self.assertEqual((r["average"], r["median_map"], r["min_without_one"], r["max_without_one"]),
                         (21, 2, 1.5, 31))
        for rows in (games[:-1], games[:-2], games + games[:1], [r for r in games if r["seat"] == 1],
                     games[:-1] + [dict(games[-1], sample_ms=590)]):
            with self.assertRaises(ValueError):
                effect(rows)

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
        with self.assertRaisesRegex(ValueError, "general group"):
            list(cf.compare(None, 1, 1, 5, "groups", "safeplant", ("lib/groups.lua",), {}, False, from_start=True))

    def test_combined_treatment_and_replacement_have_different_controls(self):
        original, changed = cf.policies("livegun", "both", ("lib/groups.lua", "siege.lua"), 0, True, False)
        self.assertEqual(original, ("units.lua",))
        self.assertEqual(set(changed), set(cf.BASELINES["bothorders"]))
        original, changed = cf.policies("bothorders", "rescue", ("siege.lua",), 1, False, True)
        self.assertEqual(original, changed)
        for base in ("scopepost", "catSight", "wideStep"):
            original, changed = cf.policies(base, "safeplant", ("siege.lua",), 5, False, True)
            self.assertEqual(original, ("units.lua", "siege.lua"))
            self.assertEqual(original, changed)
        parts = ("siege.lua", "lib/groups.lua")
        original, changed = cf.policies("scopepost", "standoff", parts, 5, False, True)
        self.assertEqual(changed, original + ("lib/groups.lua",))
        original, changed = cf.policies("fieldPost", "holdLine", parts, 0, False, True)
        self.assertEqual(original, ("siege.lua",))
        self.assertEqual(changed, ("siege.lua", "lib/groups.lua"))
        for name in ("fieldShelter", "holdLine"):
            original, changed = cf.policies(name, "escort", ("siege.lua",), 0, False, True)
            self.assertEqual(original, ("siege.lua", "lib/groups.lua"))
            self.assertEqual(original, changed)
            with self.assertRaisesRegex(ValueError, "existing siege module"):
                cf.policies(name, "escort", parts, 0, False, True)
        with self.assertRaisesRegex(ValueError, "existing siege module"):
            cf.policies("standoff", "other", parts, 5, False, True)
        for base, names, start in (("livegun", ("siege.lua",), False),
                                   ("bothorders", ("lib/groups.lua",), False),
                                   ("safeplant", ("siege.lua", "army.lua"), False),
                                   ("safeplant", ("siege.lua",), True)):
            with self.assertRaisesRegex(ValueError, "existing siege module"):
                cf.policies(base, "rescue", names, 0, start, True)
        self.assertIsNone(cf.first_move([], 1, None, None, 12000)["member"])

    def test_group_reference_preserves_exact_private_module(self):
        anchor = {"trial_groups.lua": "baseline"}
        cf.check_reference(("lib/groups.lua",), anchor, dict(anchor, **{"units.lua": "changed"}))
        with self.assertRaisesRegex(ValueError, "reference module changed"):
            cf.check_reference(("lib/groups.lua",), anchor, {"trial_groups.lua": "changed"})
        for modules in (("lib/groups.lua",), ("siege.lua", "siege.lua")):
            with self.assertRaisesRegex(ValueError, "separate treatment"):
                list(cf.compare(None, 1, 1, 0, "both", "keepaim", modules, {}, False))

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
