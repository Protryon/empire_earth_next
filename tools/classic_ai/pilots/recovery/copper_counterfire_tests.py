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
    def test_isolate_tower_visibility_at_raid_selection(self):
        files = ("lib/groups.lua",)
        self.assertEqual(cf.policies("sightNow", "spotNow", files, 0, False, False), (files, files))
        for modules, count in [(files, 1), (("army.lua",), 0), (files+("siege.lua",), 0)]:
            with self.assertRaisesRegex(ValueError, "destination check"):
                cf.policies("sightNow", "spotNow", modules, count, False, False)
        self.assertEqual(cf.policies("sightNow", "reuseGap", ("siege.lua",), 0, False, False),
                         (files, files+("siege.lua",)))

    def test_only_ranged_targeting_changes_on_top_of_rally(self):
        controller = ("lib/groups.lua",)
        self.assertEqual(cf.policies("nearCrew", "nearFocus", controller, 0, False, False),
                         (controller, controller))
        for name, files, n in (("nearFocus", controller, 1), ("nearCrew", controller, 0),
                               ("nearFocus", ("army.lua",), 0)):
            with self.assertRaisesRegex(ValueError, "ranged focus"):
                cf.policies("nearCrew", name, files, n, False, False)
        a = b"if g.focus then"
        b = b'if g.focus or (weapon and ranged and c.kind == "soldier") then'
        cf.ranged_focus(a, b)
        for x, y in ((a, a), (a, b+b" "), (a+a, b+b), (b, b)):
            with self.assertRaisesRegex(ValueError, "ranged focus"):
                cf.ranged_focus(x, y)

    def test_no_move_allows_only_the_planned_point_on_the_same_task_and_roster(self):
        common = "EE-AI 77 p1 next next.print classic_lua army."
        old = [common+"task id=11 mission=2 territory at=65,71 units=1 | w=10",
               common+"roster id=11 lost=3 at=65,71 units=99 | w=10"]
        new = [s.replace("65,71", "39,51") for s in old]
        self.assertTrue(cf.same_column(old, new, 1))
        for trial in [new[:1], [old[0], new[1]], [new[0], new[1].replace("39,51", "39,52")]]:
            self.assertFalse(cf.same_column(old, trial, 1))
        for key, value in [("p1", "p2"), ("territory", "peace"), ("=99", "=88"), ("w=10", "w=20"),
                           ("77", "78"), ("id=11", "id=12"), ("lost=3", "lost=4")]:
            self.assertFalse(cf.same_column(old, [s.replace(key,value) for s in new], 1))

    def test_report_only_reduction_requires_a_route_at_the_same_instant(self):
        head = "EE-AI 6420140 p1 next next.print classic_lua "
        jobs = head + "labor.jobs patches=46 fields=64 land_target=166 | f=3877"
        citizens = head + "t=6420 e=4 cit=158/179 pop=212/540 | f=3837"
        mines = head + "supply.mines kind=iron sites=339:83,44:5:open/338:39,70:0:enemy | f=3837"
        old = [jobs, citizens, mines]
        new = [jobs.replace("=46", "=45").replace("166", "165"), citizens.replace("179", "178"),
               mines.replace(":open", ":route")]
        self.assertTrue(cf.same_mine_report(old, new, 1))
        self.assertTrue(cf.same_mine_report([mines], new[2:], 1))
        self.assertFalse(cf.same_mine_report(old, new, 2))
        self.assertFalse(cf.same_mine_report(old[:2], new[:2], 1))
        self.assertFalse(cf.same_mine_report(old, new[:2], 1))
        self.assertFalse(cf.same_mine_report(old, [new[0], citizens, new[2]], 1))
        for a, b in (("178", "177"), ("=45", "=46"), ("165", "166"), ("158", "157"),
                     ("fields=64", "fields=65"), ("83,44", "83,45"), ("f=3837", "f=3800"),
                     ("6420140", "6420141"), ("p1", "p2"), (":enemy", ":open")):
            self.assertFalse(cf.same_mine_report(old, [line.replace(a, b) for line in new], 1))

    def test_blocked_candidate_can_leave_the_same_worker_order(self):
        head = "EE-AI 8398781 p2 next next.print classic_lua "
        notice = head + ("road.wait worker=33557547 site=259 from=69,28 to=52,47 hit=52,43 until=8455133"
                         " | f=5025 w=1927 s=28 g=8 i=3\n")
        report = head + "supply.mines kind=iron sites=259:52,47:0:open/261:69,57:6:full"
        order = "EE-AI 8398781 p2 next next.cmd gather n=1 a=424 first=33557547 result=ok"
        old, new = [report, order], [notice, report, order]
        self.assertTrue(cf.same_road_report(old, new, 2))
        self.assertFalse(cf.same_road_report(old, new, 1))
        self.assertFalse(cf.same_road_report(old, [notice, *new], 2))
        for a, b in (("worker=33557547", "worker=0"), ("8455133", "8398781"), ("8455133", "8458782"),
                     ("road.wait ", "road.order "), ("a=424", "a=425"), ("result=ok", "result=busy")):
            changed = [line.replace(a, b) for line in new]
            self.assertFalse(cf.same_road_report(old, changed, 2))
        new[1] = report.replace(":open", ":route")
        self.assertFalse(cf.same_road_report(old, new, 2))

    def test_field_weapons_leave_the_count_but_cannot_change_the_battery(self):
        line = ("EE-AI 700 p1 next next.print classic_lua fort.mix crew=135 had=0 held=0 rams=12 "
                "want=6 changes=12 gun=gun_siege04_catapult foot=inf04_phalanx | f=20")
        reduced = line.replace("crew=135", "crew=134")
        self.assertTrue(cf.same_battery([line], [reduced], 1))
        self.assertFalse(cf.same_battery([reduced], [line], 1))
        self.assertFalse(cf.same_battery([line], [reduced], 2))
        self.assertFalse(cf.same_battery([line], [line, reduced], 1))
        for original, changed in (("134", "32"), ("134", "3"), ("rams=12", "rams=10"),
                                  ("f=20", "f=15"), ("700", "701"), ("want=6", "want=5")):
            self.assertFalse(cf.same_battery([line], [reduced.replace(original, changed)], 1))

    def test_only_one_terminal_need_may_change_on_identical_ticks(self):
        old = ("EE-AI 9000017 p2 next next.print classic_lua t=9000 e=6 cit=135/143 stock=12797/5859/1809/28/9 "
               "centres=17 need=-10007/-18413/-3997/-28/2969 adv=false | f=12797")
        new = old.replace("-10007/-18413/-3997/-28/2969", "-9927/-18813/-3997/-28/2699")
        self.assertTrue(cf.same_battery([old], [new], 2, 9000))
        self.assertFalse(cf.same_battery([old], [new], 2))
        self.assertFalse(cf.same_battery([old], [new], 1, 9000))
        self.assertFalse(cf.same_battery([old], [new], 2, 18000))
        self.assertFalse(cf.same_battery([old, old], [new, new], 2, 9000))
        for a, b in (("f=12797", "f=12798"), ("cit=135", "cit=136"), ("false", "true"),
                     ("-9927/", ""), ("5859", "5860"), ("9000017", "9000018")):
            self.assertFalse(cf.same_battery([old], [new.replace(a, b)], 2, 9000))

    def test_queued_stable_accounts_for_exactly_its_wood_demand(self):
        prefix = "EE-AI 41 p1 next next.print classic_lua "
        queue = prefix+"build.queue b_stable e=2 | f=40 w=49"
        need = prefix+"t=41 e=3 need=100/-4630/20/0/0 adv=true | f=40 w=49"
        demand = prefix+"demand t1=750/175/225/0/0 wanted=1/1/0/0/0 | f=40 w=49"
        ref = [need, demand, "attack"]
        after = [queue, need.replace("-4630", "-4405"), demand.replace("/175/", "/400/"), "attack"]
        self.assertTrue(cf.pending_trainer(ref, ref, 1))
        self.assertTrue(cf.pending_trainer(ref, after, 1))
        self.assertFalse(cf.pending_trainer(ref, after, 1, barracks_only=True))
        barracks = [line.replace("b_stable", "b_barracks") for line in after]
        self.assertTrue(cf.pending_trainer(ref, barracks, 1, barracks_only=True))
        self.assertFalse(cf.pending_trainer(ref, after, 2))
        for old, new in (("400/", "401/"), ("-4405", "-4630"), ("750/", "755/"), ("attack", "move"),
                         ("b_stable", "b_granary"), ("w=49", "w=9")):
            self.assertFalse(cf.pending_trainer(ref, [line.replace(old, new) for line in after], 1))
        self.assertFalse(cf.pending_trainer(ref, after[:-1], 1))
        self.assertFalse(cf.pending_trainer(ref, after+[queue], 1))
        paid = prefix+"build.start b_stable | f=40 w=1"
        self.assertFalse(cf.pending_trainer(ref+[paid], after+[paid], 1))
        civ = "EE-GAME 21 p1 civ name=Rome upgrades=civ_bldgs_walls_towers.cost"
        original = [civ, need, demand, queue, demand, paid]
        earlier = [civ, queue, need.replace("-4630", "-4405"), demand.replace("/175/", "/366/"), demand, paid]
        self.assertTrue(cf.pending_trainer(original, earlier, 1))
        self.assertFalse(cf.pending_trainer(original, [line.replace("-4405", "-4439") for line in earlier], 1))
        self.assertFalse(cf.pending_trainer(original[1:], earlier[1:], 1))
        self.assertFalse(cf.pending_trainer(original, earlier[:-1]+["move"], 1))
        self.assertFalse(cf.pending_trainer(original, earlier[:4]+[earlier[3], paid], 1))
        self.assertTrue(cf.pending_trainer(original+original[1:], earlier+earlier[1:], 1))
        self.assertFalse(cf.pending_trainer(original[:-1]+original[1:], earlier[:-1]+earlier[1:], 1))
        both = [queue, barracks[0], need.replace("-4630", "-4180"), demand.replace("/175/", "/625/"), "attack"]
        self.assertTrue(cf.pending_trainer(ref, both, 1))
        self.assertFalse(cf.pending_trainer(ref, both, 1, barracks_only=True))
        self.assertFalse(cf.pending_trainer(ref, [queue]+both[1:2]+after[1:], 1))
        self.assertFalse(cf.pending_trainer(ref, [queue, queue]+both[2:], 1))

    def test_unchanged_reserve_orders_allow_only_the_logged_change_in_quota(self):
        header = "EE-AI 5148413 p2 next next.print classic_lua "
        original = header + "army.refill name=pike tech=4029 have=7 want=24 army=9 field=17 target=32 cap=540"
        marker = header + "watch.mix age=3 n=9 gun=1 pick=pike"
        after = original.replace("want=24", "want=32").replace("target=32", "target=36")
        self.assertTrue(cf.same_reserve([original], [marker, after], 2))
        self.assertTrue(cf.same_reserve([original], [marker, original], 2, fixed=True))
        self.assertFalse(cf.same_reserve([original], [marker, after], 2, fixed=True))
        self.assertFalse(cf.same_reserve([original], [marker, after.replace("target=", "want=")], 2))
        self.assertFalse(cf.same_reserve([original], [marker, after], 1))
        self.assertFalse(cf.same_reserve([original], [after], 2))
        self.assertFalse(cf.same_reserve([original], [marker.replace("5148413", "5148412"), after], 2))
        for invalid in ("pike", "4029", "have=7", "field=17", "target=36", "cap=540"):
            self.assertFalse(cf.same_reserve([original], [marker, after.replace(invalid, "")], 2))

    def test_only_known_checks_can_print_without_changing_an_order(self):
        marker = cf.passive_marker
        for arm, modules, name in (("oreTown", ["civ.lua"], "trial.mine"),
                                   ("oreCapital", ["civ.lua"], "trial.mine"),
                                   ("freeRiders", ["lib/groups.lua"], "fort.cover"),
                                   ("ahead", ["lib/groups.lua"], "fort.cover"),
                                   ("cutOff", ["lib/groups.lua"], "fort.cover"),
                                   ("wing", ["lib/groups.lua"], ("fort.cover", "fort.wing")),
                                   ("outrun", ["lib/groups.lua"], ("fort.cover", "fort.wing")),
                                   ("watchBronze", ["units.lua"], "watch.mix"),
                                   ("rateSites", ["army.lua", "lib/groups.lua"], "raid.offer")):
            self.assertEqual(marker("home", arm, modules), name)
            self.assertIsNone(marker("home", arm, ["army.lua"]))
            self.assertIsNone(marker("pikeLine", arm, modules))
        for base, arm in (("home", "keepCrew"), ("splitPosts", "splitCrew")):
            self.assertEqual(marker(base, arm, ["siege.lua"]), "fort.cover")
            self.assertIsNone(marker(base, arm, ["units.lua"]))
        self.assertIsNone(marker("home", "splitPosts", ["siege.lua"]))
        for arm in ("plotAudit", "plotCrew"):
            self.assertEqual(marker("home", arm, ["econ.lua"]), "forage.drop")
            self.assertIsNone(marker("home", arm, ["econ.lua", "units.lua"]))
        self.assertEqual(marker("lightTower", "oreIdle", ("units.lua",)), "defense.thin")
        self.assertEqual(marker("home", "oreSlot", ["units.lua"]), "defense.thin")
        self.assertEqual(marker("home", "oreStand", ["units.lua"]), "defense.thin")
        self.assertEqual(marker("lightTower", "oreHead", ["units.lua"]), "defense.thin")
        self.assertEqual(marker("home", "oreSingle", ["units.lua"]), "defense.thin")
        self.assertEqual(marker("oreSingle", "copperSync", ["units.lua"]), "defense.copper")
        self.assertEqual(marker("oreSingle", "copperForce", ["units.lua"]), "defense.copper")
        self.assertIsNone(marker("home", "copperSync", ["units.lua"]))
        self.assertEqual(marker("lightTower", "workerPace", ["units.lua"]), ("budget.target", "budget.offer"))
        self.assertIsNone(marker("home", "workerPace", ["units.lua"]))
        self.assertIsNone(marker("lightTower", "workerPace", ["militia.lua"]))
        self.assertEqual(marker("freeFoot", "wageMines", ["units.lua"]), ("budget.target", "budget.offer"))
        self.assertIsNone(marker("freeFoot", "sixGuards", ["militia.lua"]))
        self.assertIsNone(marker("home", "oreHead", ["units.lua"]))
        self.assertEqual(marker("pikeLine", "bankWood", ["units.lua"]), "fort.lumber")
        self.assertIsNone(marker("lightTower", "oreIdle", ("militia.lua",)))
        self.assertIsNone(marker("lightTower", "other", ("units.lua",)))
        self.assertIsNone(marker("other", "oreStand", ("units.lua",)))

    def test_bronze_defense_keeps_the_parent_farm_policy(self):
        self.assertEqual(cf.policies("safePlots", "bronzeSpare", ["units.lua"], 0, True, False),
                         (("econ.lua",), ("econ.lua", "units.lua")))
        for modules, offset in ((["units.lua"], 1), (["econ.lua"], 0), (["militia.lua"], 0)):
            with self.assertRaises(ValueError):
                cf.policies("safePlots", "bronzeSpare", modules, offset, True, False)

    def test_stone_treatment_keeps_the_parent_worker_policy(self):
        files = ("units.lua",)
        for base, tag, original in (("home", "stockField", ()), ("steadyIron", "stoneGuard", ("econ.lua",))):
            self.assertEqual(cf.policies(base, tag, files, 0, True, False), (original, original+files))
            self.assertEqual(cf.passive_marker(base, tag, files), "defense.stone")
            with self.assertRaises(ValueError):
                cf.policies(base, tag, files, 1, True, False)
        for base, tag in (("home", "stoneGuard"), ("steadyIron", "stockField"), ("home", "oreSlot")):
            self.assertFalse(cf.stone_receipt(base, tag, files))
            with self.assertRaises(ValueError):
                cf.policies(base, tag, files, 0, True, False)

    def test_stone_assembly_keeps_paid_orders_and_staffing(self):
        modules = ("militia.lua",)
        for base, anchor in (("home", ()), ("stockWave", ("units.lua",)), ("stoneField", ("econ.lua", "units.lua"))):
            for tag in (base+"Pause", base+"Meet", base+"Post", base+"Shield"):
                self.assertEqual(cf.policies(base, tag, modules, 0, True, False), (anchor, anchor+modules))
                self.assertEqual(cf.passive_marker(base, tag, modules), "militia.assemble")
                with self.assertRaises(ValueError):
                    cf.policies(base, tag, modules, 1, True, False)
        with self.assertRaises(ValueError):
            cf.policies("stockField", "stockWaveMeet", modules, 0, True, False)
        order = ("units.lua", "militia.lua")
        for name in ("skipCrew", "waitCrew"):
            self.assertEqual(cf.policies("stockWaveMeet", name, modules, 0, True, False,
                                         replace_after="militia.lua"), (order, order))

    def test_woodcutter_pilots_start_before_copper_and_keep_the_original_crew(self):
        for base, arm, old in (("home", "stoneTrees", ()), ("stockWave", "waveTrees", ("units.lua",)),
                               ("stockWaveMeet", "meetTrees", ("units.lua", "militia.lua"))):
            module = ("resource.lua",)
            self.assertEqual(cf.policies(base, arm, module, 0, True, False), (old, old+module))
            with self.assertRaises(ValueError):
                cf.policies(base, arm, module, 1, True, False)
        with self.assertRaises(ValueError):
            cf.policies("stockWave", "meetTrees", ("resource.lua",), 0, True, False)

    def test_factory_queue_and_relief_replacements_are_independent(self):
        unit = ("units.lua",)
        for arm in ("clearIdle", "clearSingle"):
            self.assertEqual(cf.policies("clearHire", arm, unit, 0, False, False, replace_after="units.lua"),
                             (unit, unit))
            self.assertEqual(cf.passive_marker("clearHire", arm, unit), "defense.thin")
            self.assertIsNone(cf.passive_marker("clearHire", arm, ("militia.lua",)))
        for arm in ("clearSingle", "visibleSingle", "visibleFree"):
            self.assertEqual(cf.policies("oreSingle", arm, unit, 0, False, False, replace_after="units.lua"),
                             (unit, unit))
            self.assertIsNone(cf.passive_marker("oreSingle", arm, unit))
        self.assertEqual(cf.policies("visibleSingle", "lineTwo", unit, 0, False, False,
                                     replace_after="units.lua"), (unit, unit))
        for arm in ("freeFoot", "freeTrainers"):
            self.assertEqual(cf.policies("visibleFree", arm, unit, 0, False, False,
                                         replace_after="units.lua"), (unit, unit))
        self.assertEqual(cf.policies("freeFoot", "sixGuards", ("militia.lua",), 0, False, False),
                         (unit, unit+("militia.lua",)))
        self.assertEqual(cf.policies("oreSlot", "guardHire", unit, 0, False, False, replace_after="units.lua"),
                         (unit, unit))
        with self.assertRaises(ValueError):
            cf.policies("oreSlot", "guardHire", ("militia.lua",), 0, False, False, replace_after="militia.lua")
        pair = ("militia.lua", "units.lua")
        for base, arm, file in (("oreSlot", "queueSlot", "units.lua"),
                                ("queueSlot", "coverSlot", "militia.lua")):
            self.assertEqual(cf.policies(base, arm, (file,), 0, False, False, replace_after=file), (pair, pair))
            with self.assertRaises(ValueError):
                cf.policies(base, arm, pair, 0, False, False, replace_after=file)

    def test_factory_placement_keeps_recruitment_fixed(self):
        self.assertEqual(cf.policies("pikeLine", "compact", ("build.lua",), 0, False, False),
                         (("army.lua",), ("army.lua", "build.lua")))
        with self.assertRaises(ValueError):
            cf.check_reference(("army.lua",), {"army.lua":"base"}, {"army.lua":"other"})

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

    def test_a_short_forage_screen_cannot_use_a_full_length_control(self):
        short, full = [SimpleNamespace(seat=2, seconds=n) for n in (1800, 9000)]
        for runs, seconds in (([full, short], 1800), ([short, full], 9000)):
            with patch.object(cf.audit, "load", side_effect=runs), self.assertRaisesRegex(ValueError, "duration"):
                list(cf.compare(None, 1, 2, 0, "plotSpare", "home", ("econ.lua",), {}, False,
                                from_start=True, seconds=seconds))

    def test_army_planning_can_change_the_opening_without_extra_draws(self):
        original, changed = cf.policies("standoff", "stockCount", ("army.lua",), 0, True, False)
        self.assertEqual(original, cf.BASELINES["standoff"])
        self.assertEqual(changed, original + ("army.lua",))
        for names, offset in ((("army.lua", "siege.lua"), 0), (("army.lua",), 1)):
            with self.assertRaises(ValueError):
                cf.policies("livegun", "stockCount", names, offset, True, False)

    def test_early_advance_only_changes_civ_against_the_opening(self):
        module = ("civ.lua",)
        self.assertEqual(cf.policies("home", "stoneCrew", module, 0, True, False), ((), module))
        for base, names, offset in (("home", module, 1), ("home", module + ("units.lua",), 0),
                                    ("livegun", module, 0)):
            with self.assertRaises(ValueError):
                cf.policies(base, "stoneCrew", names, offset, True, False)
        arms = ("army.lua", "lib/groups.lua")
        self.assertEqual(cf.policies("stayBorderAid", "holdTwelve", ("units.lua",), 0, False, False),
                         (arms, arms + ("units.lua",)))
        both = ("civ.lua", "units.lua")
        self.assertEqual(cf.policies("home", "stoneReserve", both, 0, True, False), ((), both))
        for arm in ("stoneShielded", "stoneCredit", "stoneResponse"):
            self.assertEqual(cf.policies("home", arm, both, 0, True, False), ((), both))
            with self.assertRaises(ValueError):
                cf.policies("home", arm, both, 1, True, False)
        self.assertEqual(cf.policies("stoneColumn", "stoneReserve", ("units.lua",), 0, False, False),
                         (module, both))
        self.assertEqual(cf.policies("stoneColumn", "stoneCredit", ("units.lua",), 0, True, False),
                         (module, both))
        with self.assertRaises(ValueError):
            cf.policies("home", "other", both, 0, True, False)

    def test_raid_response_can_change_before_copper_without_extra_draws(self):
        module = ("militia.lua",)
        self.assertEqual(cf.policies("home", "stay", module, 0, True, False), ((), module))
        for base, names, offset in (("home", module, 1), ("home", module + ("army.lua",), 0),
                                    ("livegun", module, 0)):
            with self.assertRaises(ValueError):
                cf.policies(base, "stay", names, offset, True, False)

    def test_mine_jobs_use_an_unmodified_reference_from_pre(self):
        modules = ("resource.lua", "econ.lua", "militia.lua")
        self.assertEqual(cf.policies("home", "walkMine", modules, 0, True, False), ((), modules))
        for base, names, offset in (("home", modules, 1), ("livegun", modules, 0),
                                    ("home", modules + ("army.lua",), 0), ("home", modules[:-1], 0)):
            with self.assertRaises(ValueError):
                cf.policies(base, "walkMine", names, offset, True, False)

    def test_miner_and_counterattack_policies_require_matched_openings(self):
        module = ("militia.lua",)
        def trial(names=module, offset=0, start=True, base="steadyLabor"):
            return cf.policies(base, "dodge", names, offset, start, False, replace_after="militia.lua")
        for base in ("steadyLabor", "turnMiner", "logRiders", "earlyChase", "lightTower"):
            self.assertEqual(trial(base=base), (module, module))
            for kwargs in (dict(names=("army.lua",)), dict(offset=1), dict(start=False)):
                with self.subTest(base=base, **kwargs), self.assertRaises(ValueError):
                    trial(base=base, **kwargs)

    def test_replace_army_changes_one_private_planner_only(self):
        names = ("army.lua",)
        self.assertEqual(cf.policies("helpBattery", "helpTown", names, 0, False, False, replace_after="army.lua"),
                         (names, names))
        self.assertEqual(cf.policies("stockCount", "new", names, 0, True, False, True),
                         (cf.BASELINES["stockCount"],)*2)
        for ref, mods, offset, start, siege in [
                ("stockCount", names, 1, True, False), ("stockCount", names, 0, False, False),
                ("standoff", names, 0, True, False), ("stockCount", names, 0, True, True),
                ("stockCount", ("army.lua", "units.lua"), 0, True, False)]:
            with self.assertRaisesRegex(ValueError, "existing army"):
                cf.policies(ref, "new", mods, offset, start, siege, True)

    def test_subgroup_receipt_translates_only_size_and_goal(self):
        line = ("EE-AI 300 p2 next next.print classic_lua army.attack id=1 kind=0 mission=2 target=1 "
                "size=8 held=3 slots=5 str=12 sea=1 air=0 airslots=0 goal=13 carriers=0 navy | f=1")
        former = line.replace("size=8", "size=13").replace(" goal=13", "")
        self.assertEqual(cf.old_group_line(line, 2), former)
        self.assertEqual(cf.old_group_line(former, 2), former)
        self.assertEqual(cf.old_group_line(line, 1), line)
        with self.assertRaisesRegex(ValueError, "subgroup size"):
            cf.old_group_line(line.replace("held=3", "held=2"), 2)

    def test_purchase_can_precede_first_unit_order(self):
        logs = [[], ["EE-AI 50 p2 next next.print classic_lua army.improve bought=2 | f=5",
                     "EE-AI 60 p1 next next.print classic_lua army.upgrade class=bow price=140 | f=4"]]
        self.assertEqual(list(cf.improvements(logs[1], 1)), [(60, "upgrade class=bow price=140")])
        game = SimpleNamespace(game=(None, None, {1: {100: None}}), seat=1)
        values = dict(order_ms=95, tick_ms=65, opponent_ms=99)
        with patch.object(cf.audit, "position", return_value={"sample_ms": 100}), \
                patch.object(cf.audit, "compare", return_value=values):
            result = cf.opening_rows([game, game], logs)
            self.assertEqual(result[1]["improve_ms"], 60)
            with self.assertRaisesRegex(ValueError, "before the first"):
                cf.opening_rows([game, game])
            values["tick_ms"] = 59
            with self.assertRaisesRegex(ValueError, "before the first"):
                cf.opening_rows([game, game], logs)

    def test_change_a_crossing_with_upgrade_reports_on_both_sides(self):
        army = ("army.lua", "units.lua")
        whole = army+("siege.lua",)
        for name in ("swapEarly", "swapCover"):
            self.assertEqual(cf.policies(name, "passLine", ("siege.lua",), 0, False, True),
                             (whole, whole))
        for name, trial in (("keepDamage", "keepAim"), ("keepAim", "keepStation")):
            self.assertEqual(cf.policies(name, trial, ("siege.lua",), 0, False, True), (whole, whole))
            with self.assertRaises(ValueError):
                cf.policies(name, trial, ("siege.lua",), 0, False, False)
        self.assertEqual(cf.policies("swapCrew", "passForm", ("siege.lua",), 0, False, False),
                         (army, whole))

    def test_replace_only_militia_against_an_existing_copper_control(self):
        files = ("militia.lua",)
        self.assertEqual(cf.policies("saveTown", "flank", files, 5, False, False, False, "militia.lua"),
                         (files, files))
        for base, trial, changed, start, siege, army in (
                ("home", "flank", files, False, False, False),
                ("saveTown", "saveTown", files, False, False, False),
                ("saveTown", "flank", files+("army.lua",), False, False, False),
                ("saveTown", "flank", files, True, False, False),
                ("saveTown", "flank", files, False, True, False),
                ("saveTown", "flank", files, False, False, True)):
            with self.assertRaisesRegex(ValueError, "militia module"):
                cf.policies(base, trial, changed, 0, start, siege, army, "militia.lua")

    def test_orders_after_copper_share_production_and_builders(self):
        for name in ("receipt", "crewGuns", "crewLate", "fieldLine", "escortRatio", "shipPair"):
            files = (("army.lua", "units.lua") if name in ("fieldLine", "escortRatio", "shipPair")
                     else ("army.lua", "build.lua", "units.lua"))
            self.assertEqual(cf.policies(name, "escort", ("army.lua",), 0, False, False,
                                         replace_after="army.lua"), (files, files))
            for changed, start in ((("army.lua",), True), (("army.lua","units.lua"), False), ((), False)):
                with self.assertRaises(ValueError):
                    cf.policies(name, "escort", changed, 0, start, False, replace_after="army.lua")

    def test_only_replace_production_after_copper(self):
        both = ("army.lua", "build.lua", "units.lua")
        self.assertEqual(cf.policies("buyPair", "more", ("units.lua",), 0, False, False,
                                     replace_after="units.lua"), (both, both))
        for module in ("build.lua", "militia.lua", "army.lua"):
            with self.assertRaises(ValueError):
                cf.policies("buyPair", "more", (module,), 0, False, False, replace_after=module)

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
        for base in ("keepCrew", "splitPosts"):
            self.assertEqual(cf.policies(base, "splitCrew", ("siege.lua",), 0, False, True),
                             (("siege.lua",), ("siege.lua",)))
        self.assertEqual(cf.policies("splitCrew", "splitShield", ("siege.lua",), 0, False, True),
                         (("siege.lua",), ("siege.lua",)))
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
        parts = ("siege.lua", "army.lua")
        original, changed = cf.policies("standoff", "estimate", parts, 0, False, True)
        self.assertEqual(changed, original + ("army.lua",))
        self.assertIn("lib/groups.lua", original)
        for invalid in (parts[::-1], parts + ("lib/groups.lua",), parts + ("army.lua",)):
            with self.assertRaisesRegex(ValueError, "existing siege module"):
                cf.policies("standoff", "estimate", invalid, 0, False, True)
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
