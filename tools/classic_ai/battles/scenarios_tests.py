"""Unit coverage for the engagement builder. No installed game or simulator required."""
from collections import Counter
from dataclasses import asdict, replace
import json
from pathlib import Path
from types import SimpleNamespace
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import scenarios as s
import run


class Tables(unittest.TestCase):
    def test_only_the_attacking_guns_can_start_far_behind(self):
        for seat in (1, 2):
            for direction in (1, -1):
                case = s.Battle("lag", 2459, (s.CATAPHRACT, s.GUN, s.GUN), (s.GUN, s.BOW),
                                seat=seat, facing=direction)
                delayed = replace(case, battery_lag=22)
                self.assertNotIn("battery_lag", case.record())
                self.assertEqual(s.Battle.read(delayed.record()), delayed)
                self.assertNotEqual(case.encounter(), delayed.encounter())
                self.assertNotEqual(case.settings()["token"], delayed.settings()["token"])
                for (p, u, x, y), unit in zip(case.slots(), delayed.settings()["units"], strict=True):
                    shift = 22 * direction if p == seat and u == s.GUN else 0
                    self.assertEqual(unit, (p, u, x-shift, y))
        for bad in (-1, True, 0.5, 33):
            with self.assertRaisesRegex(ValueError, "battery lag"):
                replace(case, battery_lag=bad)
        with self.assertRaisesRegex(ValueError, "battery lag"):
            replace(delayed, attack=(s.BOW,))

    def test_reinforcement_spacing_preserves_the_shared_field(self):
        base = list(s.cases("stable", 1919))
        widened = list(s.spaced_reinforcements(iter(base), 2))
        for i, (a, b) in enumerate(zip(base, widened, strict=True)):
            self.assertEqual(a.arrivals, b.arrivals)
            self.assertEqual(widened[i-i%3].footprint, b.footprint)
            self.assertEqual(s.Battle.read(b.record()), b)
            self.assertNotIn("arrival_spacing", a.record())
            for (p,u,x,y,t), row in zip(a.deployment(), b.deployment(), strict=True):
                self.assertEqual((p, u, x, 2*y if t else y, t), row)
        for value in [True, 4, -1]:
            with self.assertRaisesRegex(ValueError, "spacing"):
                list(s.spaced_reinforcements(base, value))
        with self.assertRaisesRegex(ValueError, "timed"):
            list(s.spaced_reinforcements(s.cases("smoke", 1919), 2))

    def test_fixed_budget_one_stable(self):
        games = list(s.cases("stable", 1879))
        self.assertEqual(len(games), 27)
        for a, b, c in zip(games[::3], games[1::3], games[2::3], strict=True):
            self.assertTrue(a.footprint)
            for attr in ("seed", "attack", "defense", "footprint"):
                self.assertEqual(len({getattr(x, attr) for x in (a, b, c)}), 1)
            self.assertEqual(tuple(t for t in a.arrivals if t), (43, 86, 129, 172))
            self.assertEqual(tuple(t for t in b.arrivals if t), (43, 86))
            self.assertEqual(c.arrivals, ())
            self.assertEqual(a.defense.count(s.LANCER), 6)

    def test_relief_mixes_ages_and_sizes(self):
        small = list(s.cases("mixed-relief", 1867))
        large = list(s.cases("town-relief", 1867))
        for group in (small, large):
            self.assertEqual(len(group), 36)
            self.assertEqual(len({b.encounter() for b in group}), 36)
            self.assertEqual({b.epoch for b in group}, {3, 5, 7})
            for b in group:
                self.assertEqual(b, s.Battle.read(b.record()))
                self.assertEqual(b.response, "hunt")
                self.assertIn(next(t for t in b.arrivals if t), (39, 58))
        self.assertEqual({len(b.arrivals) for b in small}, {7, 9})
        self.assertEqual({len(b.arrivals) for b in large}, {12, 18, 24})
        self.assertEqual(sum(bool(set(b.defense).intersection(s.WALLS)) for b in large), 18)
        self.assertTrue(all(len(b.attack) == 34 for b in large))

    def test_reinforcement_clocks_and_record_compatibility(self):
        group = list(s.cases("reinforcements", 1843))
        self.assertEqual(len(group), 30)
        for b in group:
            self.assertEqual(b, s.Battle.read(b.record()))
            self.assertEqual(s.cost(b.defense), s.cost(replace(b, response="trial").defense))
            if b.arrivals:
                self.assertEqual([p[-1] for p in b.settings()["units"] if p[4]], [1000*t for t in b.arrivals if t])
                self.assertFalse(any(due for p, _, _, _, due in b.deployment() if p == b.seat))
                self.assertTrue(all(not due or name not in s.BUILDINGS for _, name, _, _, due in b.deployment()))
            else:
                self.assertNotIn("arrivals", b.record())
                self.assertTrue(all(len(u) == 4 for u in b.settings()["units"]))
        b = group[2]
        later = replace(b, arrivals=b.arrivals[:-1]+(95,))
        self.assertEqual(list(later.slots()), list(b.slots()))
        self.assertNotEqual(later.encounter(), b.encounter())
        self.assertNotEqual(later.settings()["token"], b.settings()["token"])
        for delays in ((0,)*8, (0,)*7, (1,)*8, (0,)*7+(5,), (0,)*7+(181,),
                       (0,)*6+(45,14), (0,)*7+(39.0,), (False,)*7+(60,)):
            with self.subTest(delays=delays), self.assertRaises(ValueError):
                replace(b, arrivals=delays)
        for change in (dict(response="classic"), dict(order="rush"), dict(defense=(s.HORSE,)*8),
                       dict(defense=(s.TOWER,)+(s.HORSE,)*7+(s.GUN,))):
            with self.subTest(change=change), self.assertRaises(ValueError):
                replace(b, **change)

    def test_town_budget_replaces_soldiers_at_current_prices(self):
        games = list(s.cases("town-budget", 1913, 8))
        starts = list(s.cases("town-varied", 1913, 8))
        for fixed, original in zip(games, starts, strict=True):
            self.assertEqual(fixed, replace(original, attack=fixed.attack, footprint=fixed.footprint))
            guns = sum(u in s.GUNS for u in fixed.attack)
            gun, foot = fixed.attack[0], fixed.attack[-1]
            budget = s.cost((gun,)*4+(foot,)*35)
            self.assertLessEqual(s.cost(fixed.attack), budget)
            self.assertGreater(s.cost(fixed.attack+(foot,)), budget)
            if guns == 4:
                self.assertEqual(fixed.attack, (gun,)*4 + (foot,)*35)
            self.assertIn(guns, (2, 4, 6))

    def test_every_member_checks_all_tiles_needed_by_the_comparison(self):
        for suite in ("town-budget", "town-varied"):
            games = list(s.cases(suite, 1971, 8))
            for i in range(0, len(games), 3):
                triple = games[i:i+3]
                tiles = {(x, y) for game in triple for _, _, x, y in game.slots()}
                for game in triple:
                    self.assertEqual(set(game.settings()["footprint"]), tiles)
                    self.assertEqual(game, s.Battle.read(json.loads(json.dumps(game.record()))))
                    with self.assertRaises(ValueError):
                        replace(game, footprint=((0, 0),))

    def test_varied_towns_hold_the_approach_constant_per_triple(self):
        groups = list(s.cases("town-varied", 1913, 8))
        self.assertEqual(len(groups), 6*8*3)
        self.assertEqual(groups, list(s.cases("town-varied", 1913, 8)))
        for two, four, six in zip(groups[::3], groups[1::3], groups[2::3], strict=True):
            self.assertTrue(30 <= len(two.attack)-2 <= 40)
            self.assertEqual(two, replace(four, attack=four.attack[2:]))
            self.assertEqual(two, replace(six, attack=six.attack[4:]))
            slots = lambda b: [p for p in b.slots() if p[1] not in s.GUNS]
            self.assertEqual(slots(two), slots(six))
            self.assertEqual(sum(p[1] in s.GUNS for p in four.slots()), 4)

    def test_town_raids_use_period_equipment_on_both_sides(self):
        games = list(s.cases("town-ages", 1843))
        self.assertEqual(len({b.encounter() for b in games}), 96)
        seen = Counter()
        for b in games:
            self.assertEqual(b, s.Battle.read(b.record()))
            self.assertEqual(b.epoch, b.start_epoch)
            self.assertGreaterEqual(b.epoch, b.minimum_epoch)
            d = Counter(u for _, u, _, _ in b.slots())
            self.assertEqual(d, Counter(b.attack + b.defense))
            self.assertEqual(sum(d[n] for n in s.TOWERS), 3)
            self.assertEqual(sum(d[n] for n in s.WALLS), 9 if b.label.startswith("wall") else 0)
            guns = sum(u in s.GUNS for u in b.attack)
            self.assertEqual(len(b.attack)-guns, 35)
            seen[b.epoch, guns] += 1
        self.assertEqual(seen, {(e, g): 4 for e in range(3, 9) for g in (0, 2, 4, 6)})

    def test_start_epoch_is_explicit_only_when_needed(self):
        b = s.siege(1843)
        self.assertNotIn("start_epoch", b.record())
        later = replace(b, start_epoch=4)
        self.assertEqual((b.epoch, later.epoch), (3, 4))
        self.assertNotEqual(b.encounter(), later.encounter())
        self.assertNotEqual(b.settings()["token"], later.settings()["token"])
        for invalid in (3, 4, 5, 6, 7, len(s.EPOCHS), True, 8.0):
            with self.subTest(invalid=invalid), self.assertRaises(ValueError):
                replace(b, attack=(s.SERPENTINE,), start_epoch=invalid)

    def test_town_has_separate_artillery_guard_and_wall_controls(self):
        games = list(s.cases("town", 1843))
        self.assertEqual(len(games), 52)
        self.assertEqual(len({b.encounter() for b in games}), len(games))
        for label in ("wall-guard", "wall-static", "open-guard", "open-static"):
            panel = [b for b in games if b.label == label]
            [defense] = {b.defense for b in panel}
            self.assertEqual(defense.count(s.BARRACKS), 1)
            self.assertEqual(defense.count(s.TOWER), 3)
            self.assertEqual(defense.count(s.WALL), 9 if label.startswith("wall") else 0)
            self.assertEqual(sum(u in s.TROOPS for u in defense), 18 if label.endswith("-guard") else 0)
            self.assertEqual({(b.attack.count(s.PIKE), b.attack.count(s.GUN)) for b in panel},
                             {(n, g) for n in (30, 35, 40) for g in (0, 2, 4, 6)} | {(20, 4)})
            self.assertEqual({b.attack for b in panel if s.cost(b.attack) == 2400},
                             {s.army(0, 40), s.army(2, 30), s.army(4, 20)})

    def test_escort_sizes_include_the_same_number_of_fighters(self):
        games = list(s.cases("escort-size", 1843))
        self.assertEqual(len({b.encounter() for b in games}), 60)
        counts = Counter((b.label, len(b.attack)-b.attack.count(s.GUN), b.attack.count(s.GUN)) for b in games)
        self.assertEqual(counts, {(label, size, guns): 2 for label in ("mixed", "pike")
                                  for size in (6, 9, 12, 15, 18) for guns in (2, 4, 6)})

    def test_muster_controls_one_constraint_per_series(self):
        games = list(s.cases("muster", 1843))
        self.assertEqual(len(games), 38)
        self.assertEqual(len({b.encounter() for b in games}), 38)
        for label, key, expect in (("members", len, 16), ("escort", lambda a: a.count(s.PIKE), 13),
                                   ("small", s.cost, 1500), ("large", s.cost, 2100)):
            panel = [b for b in games if b.label == label]
            self.assertEqual({key(b.attack) for b in panel}, {expect})
            self.assertEqual(len({b.defense for b in panel}), 2)
            self.assertEqual({b.attack.count(s.GUN) for b in panel}, {0,1,2,4} if label == "small" else {0,1,2,4,6})

    def test_patrol_changes_only_the_size_of_the_battery(self):
        games = list(s.cases("patrol", 1843, 12))
        self.assertEqual(len(games), 36)
        self.assertEqual(games, list(s.cases("patrol", 1843, 12)))
        self.assertEqual({len(x.attack) for x in games[::3]}, {6, 12, 20, 28})
        for raid, single, battery in zip(games[::3], games[1::3], games[2::3], strict=True):
            self.assertEqual(raid.defense.count(s.CATAPHRACT), 6)
            self.assertNotIn(s.GUN, raid.attack)
            for b, n in [(single, 1), (battery, 5)]:
                self.assertEqual(b, replace(raid, label=b.label, attack=(s.GUN,)*n+raid.attack))

    def test_extra_frontage_and_labels_do_not_duplicate_the_same_fight(self):
        a = s.Battle("one", 1, (s.PIKE,)*6, (s.HORSE,)*7, width=8)
        self.assertEqual(a.encounter(), replace(a, width=12, label="two").encounter())
        for other in (replace(a, width=4), replace(a, facing=-1), replace(a, seat=2),
                      replace(a, order="rush"), replace(a, response="hunt"), replace(a, seed=2)):
            self.assertNotEqual(a.encounter(), other.encounter())

    def test_trials_produce_pairs_in_both_seats_and_leave_the_other_controller_alone(self):
        for module, suite, axis, orders in (("militia", "relief", "response", ("hunt", "trial")),
                                             ("guard", "counterbattery", "response", ("defend", "hold_trial")),
                                             ("siege", "breach", "order", ("classic", "pilot")),
                                             ("groups", "breach", "order", ("classic", "groups"))):
            args = SimpleNamespace(replay=None, seeds=[1843], suite=suite, draws=1, both_seats=True,
                                   trial_militia=module=="militia", trial_siege=module=="siege",
                                   trial_groups=module=="groups", trial_guard_siege=module=="guard")
            games = run.schedule(args)
            self.assertTrue(games)
            for i in range(0, len(games), 4):
                a, b, c, d = games[i:i+4]
                self.assertEqual(getattr(a, axis), orders[0])
                self.assertEqual(b, replace(a, seat=2))
                self.assertEqual(c, replace(a, **{axis:orders[1]}))
                self.assertEqual(d, replace(c, seat=2))
                self.assertEqual(tuple(c.slots()), tuple(a.slots()))

    def test_guard_trial_preserves_the_attacker_and_post_on_either_side(self):
        cases = list(s.counterbattery(161))
        for case in cases:
            if case.response == "classic":
                with self.assertRaises(ValueError):
                    replace(case, response="hold_trial")
                continue
            for seat in (1, 2):
                guard = replace(case, seat=seat, response="hold_trial")
                self.assertEqual(s.Battle.read(guard.record()), guard)
                self.assertEqual(guard.settings()["orders"][seat-1], "classic")
                self.assertEqual(guard.settings()["orders"][2-seat], "hold_trial")
                with self.assertRaises(ValueError):
                    replace(guard, order="pilot")
                with self.assertRaises(ValueError):
                    replace(guard, gun_levels=())

    def test_keep_attacking_group_and_defensive_militia_trials_separate(self):
        with self.assertRaisesRegex(ValueError, "one controller"):
            s.Battle("two", 1, (s.PIKE,), (s.HORSE,), order="groups", response="trial")

    def test_damage_is_the_target_family_column_for_the_attackers_ammunition(self):
        self.assertEqual(s.matchup(s.PIKE, s.HORSE)["family_pct"], 140)
        self.assertEqual(s.matchup(s.HORSE, s.PIKE)["family_pct"], 100)
        self.assertEqual(s.matchup(s.HORSE, s.GUN)["family_pct"], 125)

    def test_preferences_are_independent_of_damage(self):
        self.assertEqual(s.matchup(s.BOW, s.PIKE)["counter_weight"], 3)
        self.assertEqual(s.matchup(s.SWORD, s.PIKE)["counter_weight"], 0)
        self.assertEqual(s.matchup(s.PIKE, s.SWORD)["counter_weight"], 3)
        self.assertEqual(s.matchup(s.PIKE, s.GUN)["counter_weight"], 2)
        self.assertEqual(s.responses(s.GUN)[0], s.BOW)
        self.assertEqual(s.responses(s.HORSE)[0], s.PIKE)
        self.assertEqual(s.matchup(s.PIKE, s.LANCER)["counter_weight"], 0)

    def test_multiple_slots_for_a_kind_accumulate_but_empty_entries_do_not(self):
        row = dict(s.objects()[s.HORSE], mCounterKind1=6, mCounterKind2=0, mCounterKind3=6)
        with patch.dict(s.objects(), {s.HORSE: row}):
            self.assertEqual(s.matchup(s.PIKE, s.HORSE)["counter_weight"], 4)
            self.assertEqual(s.matchup(s.LANCER, s.HORSE)["counter_weight"], 4)

    def test_all_prices_and_pairings_available(self):
        self.assertEqual(s.cost(s.army(5, 25)), 3000)
        self.assertEqual(len(s.WEAPONS), len(set(s.WEAPONS)))
        for source in s.WEAPONS:
            for target in s.WEAPONS:
                r = s.matchup(source, target)
                self.assertGreater(r["price"], 0)
                self.assertGreaterEqual(r["family_pct"], 0)


class Roster(unittest.TestCase):
    def test_all_presets_match_rosters_and_replay(self):
        for name in ("smoke", "battery", "field", "frontage", "escorts", "siege", "breach",
                     "flank", "relief", "few", "columns", "feint", "mixed", "fuzz"):
            games = list(s.cases(name, 1851))
            self.assertTrue(games)
            for b in games:
                with self.subTest(game=name, token=b.settings()["token"]):
                    self.assertEqual(b, s.Battle.read(json.loads(json.dumps(asdict(b)))))
                    self.assertEqual(Counter(u for seat,u,_,_ in b.slots() if seat == b.seat), Counter(b.attack))
                    self.assertEqual(Counter(u for seat,u,_,_ in b.slots() if seat != b.seat), Counter(b.defense))
                    self.assertEqual(b.settings()["orders"][b.seat-1], b.order)
                    self.assertEqual(b.epoch, 4 if name == "battery" else 3)

    def test_non_siege_attacks_offer_no_gun_to_chase(self):
        games = list(s.cases("feint", 6))
        self.assertEqual(len({b.encounter() for b in games}),16)
        self.assertEqual({b.defense.count(s.TOWER) for b in games},{0,2})
        for b in games:
            self.assertNotIn(s.GUN,b.attack)
            self.assertEqual(b.response, "hunt")
            self.assertEqual(s.cost(b.attack),s.cost([u for u in b.defense if u != s.TOWER]))

    def test_fixed_budgets(self):
        self.assertEqual(len(list(s.cases("field", 1))), 36)
        for b in s.cases("field", 1):
            self.assertEqual((s.cost(b.attack), s.cost(b.defense)), (840, 840))
        for b in s.cases("mixed", 1):
            self.assertEqual((s.cost(b.attack), s.cost(b.defense)), (1680, 1680))
            self.assertEqual(b.defense[:14], (s.PIKE,)*14)
        for b in s.cases("escorts", 1):
            self.assertEqual((s.cost(b.attack), s.cost(b.defense)), (3180, 2030))
        self.assertEqual([s.cost(b.attack) for b in s.lineup(1)][:6], [3000]*6)
        self.assertEqual([s.cost(b.attack) for b in s.cases("battery", 1)], [3600, 2240, 3600, 2240, 2240])

    def test_seat_swap_leaves_coordinates_unchanged_and_facing_reverses_them(self):
        b = s.siege(1843, strong=True)
        self.assertEqual(list(replace(b, seat=2).slots()), [(3-p,u,x,y) for p,u,x,y in b.slots()])
        self.assertEqual(list(replace(b, facing=-1).slots()), [(p,u,-x,-y) for p,u,x,y in b.slots()])
        self.assertEqual(replace(b, seat=2).settings()["orders"], ["defend", "classic"])
        self.assertNotEqual(b.settings()["token"], replace(b, order="rush").settings()["token"])

    def test_frontage_keeps_each_matchup_and_price_while_varying_its_geometry(self):
        games = list(s.cases("frontage", 91))
        self.assertEqual(len(games), 216)
        for b in s.cases("field", 91):
            matches = [g for g in games if (b.attack, b.defense) == (g.attack, g.defense)]
            self.assertEqual({(g.width, g.facing) for g in matches},
                             {(w, f) for w in (4, 8, 12) for f in (-1, 1)})
            for g in matches:
                self.assertEqual((g.order, g.response, g.gap), (b.order, b.response, b.gap))

    def test_towers_in_front_of_wall_and_guns_behind_the_escort(self):
        b = s.siege(1843, strong=True)
        def xs(name):
            return [x for _,u,x,_ in b.slots() if u == name]
        self.assertLess(max(xs(s.GUN)), min(xs(s.PIKE)))
        self.assertLess(max(xs(s.TOWER)), min(xs(s.WALL)))

    def test_columns_change_only_the_guns_behind_the_same_approach(self):
        games = list(s.cases("columns", 1843, 18))
        self.assertEqual(len(games), 36)
        self.assertEqual(games, list(s.cases("columns", 1843, 18)))
        self.assertNotEqual(games, list(s.cases("columns", 1858, 18)))
        self.assertEqual(Counter(g.attack.count(s.GUN) for g in games), {0:18, 4:6, 5:6, 6:6})
        for a, b in zip(games[::2], games[1::2], strict=True):
            self.assertEqual(tuple(a.slots()), tuple(r for r in b.slots() if r[1] != s.GUN))
            self.assertEqual(a.response, "hunt")
            self.assertEqual(a.defense, b.defense)

    def test_fuzz_is_deterministic_and_pairs_are_identical_before_treatment(self):
        for i in range(1, 101):
            roster = list(s.cases("fuzz", i, 10))
            self.assertEqual(roster, list(s.cases("fuzz", i, 10)))
            self.assertEqual(len(roster), 20)
            for a,b in zip(roster[::2], roster[1::2], strict=True):
                self.assertEqual(replace(a, order="rush"), b)
                sites = list(a.slots())
                self.assertEqual(len({r[2:] for r in sites}), len(a.attack)+len(a.defense))

    def test_invalid_cases_fail_before_entering_the_sim(self):
        b = s.siege(1)
        for key, value in (("seat", 3), ("gap", 13), ("seed", 0), ("width", 3), ("order","unknown"),
                           ("facing",True), ("attack",()), ("attack",(s.TOWER,)), ("defense",(s.WALL,)),
                           ("attack",(s.GUN,)*49), ("defense",(s.TOWER,)*4), ("defense",("unlisted",)),
                           ("defense",(s.WALL,)*12+(s.TOWER,)), ("defense",(s.BARRACKS,)*2+(s.TOWER,))):
            with self.subTest(key=key,value=value), self.assertRaises(ValueError):
                replace(b, **{key:value})
        with self.assertRaises(ValueError):
            s.Battle.read({"attack": [], "defense": "not an army"})


class Isolation(unittest.TestCase):
    def test_literal_rejects_lua_fragments_and_unknown_types(self):
        self.assertEqual(run.literal([1, ("attack", -1)]), '{1,{"attack",-1}}')
        for invalid in (False, 1.5, None, {}, 'foo";print(1)', "foo\n", "x=y"):
            with self.assertRaises(ValueError):
                run.literal(invalid)

    def test_independent_entry_points_keep_fog_and_controller_bytes(self):
        with TemporaryDirectory() as d:
            target = Path(d)/"scripts"
            games = list(s.cases("smoke", 1))
            run.manifest(target, games, {"engagement.lua": b"-- test"})
            self.assertEqual((target/"engagement.lua").read_bytes(), b"-- test")
            data = json.loads((target/"ais.json").read_text())
            for i, case in enumerate(games):
                name = f"match{i}"
                rec, = (v for v in data["ais"] if v["id"] == name)
                self.assertEqual(rec["script"], name)
                self.assertFalse(rec["sees_all"] or rec["fills_garrison"])
                self.assertIn(case.settings()["token"], (target/f"{name}.lua").read_text())
            with self.assertRaises(ValueError):
                run.manifest(Path(d)/"large", games*22, {})

    def test_clear_ground_replaces_the_staged_hardlink_only(self):
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            path = root/"Data"/"Random Map Scripts"/"Plains.rmv"
            path.parent.mkdir(parents=True)
            source = root/"original"
            original = (b"MaxIntElevation 6\nForestsPerPlayer 9\nPlayerTreePercentage 3\n"
                        b"InnerNeutralTreePercentage 4\nOuterNeutralTreePercentage 2\n"
                        + b"ResourcePerPlayer (Iron, 2)\nResourcePerNeutralLand (Gold, 3)\n"*6)
            source.write_bytes(original)
            path.hardlink_to(source)
            layout = path.parent/"Plains"/"Plains Small.rmv"
            layout.parent.mkdir()
            size_source = root/"original-size"
            commands = (b"  PlaceWorldUnitInRing (Res-Tiger, 12, 12)\r\n"*14 +
                        b"PlaceResourceInRing (Iron, 15, 17)\r\n"*10)
            size_source.write_bytes(commands + b"PlaceNewResource (Iron, 15, 17)\n")
            layout.hardlink_to(size_source)
            with self.assertRaisesRegex(ValueError, "unexpected placement"):
                run.clear_ground(root)
            self.assertTrue(path.samefile(source))
            self.assertTrue(layout.samefile(size_source))
            size_source.write_bytes(commands + b"ResourcePlacementLimit (Iron, 10, 12)\n")
            initial = path.parent/"Common"/"Tourney Common Initial Units.rmv"
            initial.parent.mkdir()
            initial_source = root/"original-initial"
            mixed = ((b"RandomHerdPerNeutral 2\nRandomHerdPerPlayer 1\n"*3) +
                     b"PlaceUnit (bCapitol, -0.5, -0.5)\n" + b"PlaceUnit (FemaleCitizen, 2, 1, 90)\n"*20)
            initial_source.write_bytes(mixed)
            initial.hardlink_to(initial_source)
            digests = run.clear_ground(root)
            self.assertEqual(set(digests), {path.name, layout.name, initial.name})
            self.assertEqual(initial_source.read_bytes(), mixed)
            self.assertEqual(initial.read_bytes().strip(), b"PlaceUnit (bCapitol, -0.5, -0.5)")
            self.assertFalse(layout.samefile(size_source))
            self.assertTrue(size_source.read_bytes().startswith(commands))
            self.assertEqual(layout.read_bytes().strip(), b"ResourcePlacementLimit (Iron, 10, 12)")
            self.assertFalse(path.samefile(source))
            self.assertEqual(source.read_bytes(), original)
            self.assertIn(b"MaxIntElevation 1\n", path.read_bytes())
            self.assertEqual(path.read_bytes().count(b", 0)"), 12)
            path.write_bytes(b"changed map format")
            with self.assertRaises(ValueError):
                run.clear_ground(root)
            self.assertEqual(path.read_bytes(), b"changed map format")


if __name__ == "__main__":
    unittest.main()
