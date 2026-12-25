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
    def test_extra_frontage_and_labels_do_not_duplicate_the_same_fight(self):
        a = s.Battle("one", 1, (s.PIKE,)*6, (s.HORSE,)*7, width=8)
        self.assertEqual(a.encounter(), replace(a, width=12, label="two").encounter())
        for other in (replace(a, width=4), replace(a, facing=-1), replace(a, seat=2),
                      replace(a, order="rush"), replace(a, response="hunt"), replace(a, seed=2)):
            self.assertNotEqual(a.encounter(), other.encounter())

    def test_trials_produce_pairs_in_both_seats_and_leave_the_other_controller_alone(self):
        for module, suite, axis, orders in (("militia", "relief", "response", ("hunt", "trial")),
                                             ("siege", "breach", "order", ("classic", "pilot"))):
            args = SimpleNamespace(replay=None, seeds=[1843], suite=suite, draws=1, both_seats=True,
                                   trial_militia=module=="militia", trial_siege=module=="siege")
            games = run.schedule(args)
            self.assertTrue(games)
            for i in range(0, len(games), 4):
                a, b, c, d = games[i:i+4]
                self.assertEqual(getattr(a, axis), orders[0])
                self.assertEqual(b, replace(a, seat=2))
                self.assertEqual(c, replace(a, **{axis:orders[1]}))
                self.assertEqual(d, replace(c, seat=2))
                self.assertEqual(tuple(c.slots()), tuple(a.slots()))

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
                     "flank", "relief", "few", "mixed", "fuzz"):
            games = list(s.cases(name, 1851))
            self.assertTrue(games)
            for b in games:
                with self.subTest(game=name, token=b.settings()["token"]):
                    self.assertEqual(b, s.Battle.read(json.loads(json.dumps(asdict(b)))))
                    self.assertEqual(Counter(u for seat,u,_,_ in b.slots() if seat == b.seat), Counter(b.attack))
                    self.assertEqual(Counter(u for seat,u,_,_ in b.slots() if seat != b.seat), Counter(b.defense))
                    self.assertEqual(b.settings()["orders"][b.seat-1], b.order)
                    self.assertEqual(b.epoch, 4 if name == "battery" else 3)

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
