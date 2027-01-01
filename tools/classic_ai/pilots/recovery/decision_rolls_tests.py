"""Regressions for exact opening decisions, intervention receipts and passive soldier probes."""
from hashlib import sha256
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import decision_rolls as d
import recruit_followup as r


class Decisions(unittest.TestCase):
    def test_screen_callback_comes_from_the_original_receipt(self):
        screen = "EE-AI 4711850 p1 next next.print classic_lua militia.screen sent=1 at=52,55 raiders=14"
        hold = screen.replace("militia.screen ", "militia.hold ")
        interrupt = screen.replace("p1 next", "p1 -")
        self.assertEqual(d.militia_phase([screen, hold], 1, 4711850), "next")
        self.assertEqual(d.militia_phase([interrupt, hold], 1, 4711850), "-")
        for lines in ([hold], [interrupt, screen], [screen.replace("p1 next", "p1 bogus")]):
            with self.assertRaisesRegex(ValueError, "single reference"):
                d.militia_phase(lines, 1, 4711850)

    def test_intercept_on_hit_or_during_update(self):
        reference = "EE-AI 780 p2 - next.print classic_lua militia fight citizens=0 soldiers=14"
        tick = reference.replace("p2 -", "p2 next")
        self.assertEqual(d.militia_phase([reference], 2, 780), "-")
        self.assertEqual(d.militia_phase([reference.replace("p2", "p1"), tick], 2, 780), "next")
        for lines in ([reference, tick], [tick.replace("780", "781")], [tick.replace("fight", "hold")]):
            with self.assertRaisesRegex(ValueError, "single reference"):
                d.militia_phase(lines, 2, 780)

    def test_archer_paid_instead_of_a_spear(self):
        row = dict(policy="squadBow", original="train n=1 a=4029 b=1 result=ok",
                   changed="train n=1 a=5031 b=1 result=ok")
        self.assertEqual(d.event(row), d.HOOKS["standing"])
        rider = row | dict(original=row["original"].replace("4029", "5025"))
        with self.assertRaises(ValueError):
            d.event(rider)
        self.assertEqual(d.event(rider | dict(policy="rearRank")), d.HOOKS["standing"])
        with self.assertRaises(ValueError):
            d.event(row | dict(changed=row["changed"].replace("5031", "6020")))
        with self.assertRaises(ValueError):
            d.event(row | dict(original=row["original"].replace("ok", "refused")))

    def test_raid_waypoint_can_change_or_disappear(self):
        row = dict(policy="avoidLoss", original="move n=14 result=ok", changed="train n=1 result=ok")
        self.assertEqual(d.event(row), d.HOOKS["march"])
        with self.assertRaises(ValueError):
            d.event(row | dict(original="move n=14 result=failed"))

    def test_siege_transfer_at_departure(self):
        for verb in ("attack", "move"):
            row = dict(policy="poolGuns", original=f"{verb} n=3 result=ok")
            self.assertEqual(d.event(row), d.HOOKS["departure"])
        with self.assertRaises(ValueError):
            d.event(dict(policy="poolGuns", original="train n=1 result=ok"))

    def test_transfer_draws_precede_the_raid_update(self):
        row = dict(policy="backBattery", original="stop n=38 result=ok", changed="stop n=26 result=ok")
        self.assertEqual(d.event(row), d.HOOKS["rally"])
        for order in ("stop n=38 result=ok", "stop n=26 result=refused", "attack n=26 result=ok"):
            with self.assertRaises(ValueError):
                d.event(row | dict(changed=order))
        row = dict(policy="helpBattery", original="move n=22 result=ok", changed="attack n=1 result=ok")
        self.assertEqual(d.event(row), d.HOOKS["rally"])
        with self.assertRaises(ValueError):
            d.event(row | dict(original="train n=1 result=ok"))

    def test_battery_draws_once_per_view(self):
        name, hook = d.HOOKS["battery"]
        source = (Path(__file__).resolve().parents[4]/"data/ai/classic_lua"/name).read_bytes()
        variant = d.alter(source, hook, 200, 5)
        self.assertIn(b"if view.time == 200 and not view.test_draw then", variant)
        self.assertEqual(variant.count(b"view.test_draw = true"), 1)
        self.assertNotIn(b"memory.test_draw", variant)

    def test_forage_replay_starts_before_the_original_spend_or_assignment(self):
        for policy in ("plotCrew", "plotOnce", "plotSpare", "plotEdge"):
            row = dict(policy=policy, changed="move n=1 result=ok")
            paid = "build n=1 a=43 b=79 result=ok"
            self.assertEqual(d.event(row | dict(original=paid)), d.HOOKS["build"])
            self.assertEqual(d.event(row | dict(original="gather n=1 a=41 result=ok")), d.HOOKS["allocation"])
            for cmd in ("", paid.replace("43", "34"), paid.replace("ok", "refused"), "move result=ok"):
                with self.assertRaises(ValueError):
                    d.event(row | dict(original=cmd))

    def test_rally_must_move_the_same_single_responder(self):
        move = "move n=1 first=37 result=ok"
        row = dict(policy="soloPost", original="attack n=1 a=88 first=37 result=ok", changed=move)
        for name in ("soloPost", "soloTurn", "soloJoin", "soloTeam", "soloTwin", "soloLane", "soloRim"):
            self.assertEqual(d.event(row | {"policy": name}), d.HOOKS["siege"])
        for cmd in ("", move.replace("37", "54"), move.replace("n=1", "n=2"), move.replace("ok", "refused")):
            with self.assertRaises(ValueError):
                d.event(row | dict(changed=cmd))

    def test_grouped_defense_uses_the_original_siege_order(self):
        for policy in ("lineShot", "lineForce", "linePass", "lineRush", "lineRiders",
                       "lineHold", "lineSnap", "guardShots", "guardForce", "soloWait"):
            row = dict(policy=policy, original="attack n=2 a=3 first=1 result=ok", changed="move n=1")
            self.assertEqual(d.event(row), d.HOOKS["siege"])
            for cmd in ("", "attack result=refused", "move result=ok"):
                with self.assertRaises(ValueError):
                    d.event(row | dict(original=cmd))

    def test_bombardment_can_drop_or_replace_a_group_order(self):
        attack = "attack n=1 a=202 first=17 result=ok"
        for policy in ("keepDamage", "keepAim", "keepLead", "keepStation", "keepFiring", "keepCrew",
                       "splitPosts", "splitCrew", "shieldRider", "splitShield", "stayBorderAid"):
            for a, b in ((attack, ""), ("", attack), ("move n=3 result=ok", "train result=ok")):
                self.assertEqual(d.event(dict(policy=policy, original=a, changed=b)), d.HOOKS["march"])
            with self.assertRaises(ValueError):
                d.event(dict(policy=policy, original="attack result=refused", changed="train result=ok"))

    def test_check_the_separate_escort_receipt(self):
        move = "move n=7 a=12 b=9 first=44 result=ok"
        self.assertEqual(d.event(dict(policy="passTrail", changed=move)), d.HOOKS["march"])
        for bad in ("", move.replace("n=7", "n=2"), move.replace("move", "attack"), move.replace("ok", "no")):
            with self.assertRaises(ValueError):
                d.event(dict(policy="passTrail", changed=bad))

    def setUp(self):
        self.a = dict(seed="101", seat="2", offset="0", order_ms="", policy="home", sample_ms="9000000")
        self.b = self.a | dict(policy="pilot", order_ms="211", original="gather n=1 a=6 result=ok",
                               changed="gather n=1 a=5 result=ok reason=none")

    def test_only_selected_pairs_with_a_changed_order(self):
        pair = [self.a, self.b]
        expected = [(101, 2, 211, *pair)]
        self.assertEqual(list(d.cases(pair, {(101, 2)})), expected)
        silent = [self.a, self.b | dict(order_ms="")]
        self.assertFalse(list(d.cases(silent, set())))
        for cases, wanted in ((silent, {(101, 2)}), (pair, {(101, 1)}), (pair*2, set()),
                              (pair[::-1], set()), (pair[:-1], set())):
            with self.assertRaises(ValueError):
                list(d.cases(cases, wanted))
        for edits in (dict(seed="100"), dict(offset="1"), dict(seat="1"), dict(policy="home"),
                      dict(order_ms="0"), dict(order_ms="9000001"), dict(sample_ms="8999999")):
            with self.assertRaises(ValueError):
                list(d.cases([self.a, self.b | edits], set()))

    def test_exact_order_and_draw_point(self):
        actual = self.b | dict(order_ms=211)
        d.first_change(actual, self.b, 211)
        for edit in (dict(order_ms=212), dict(changed=self.b["original"]), dict(original="")):
            with self.assertRaises(ValueError):
                d.first_change(actual | edit, self.b, 211)
        for verb in ("train", "gather"):
            _, line = d.event(dict(changed=verb+" n=1 result=ok"))
            body = line.encode()+b"    return false\nend\n"
            code = d.alter(body, line, 211, 5)
            self.assertTrue(code.startswith(line.encode()))
            for marker in (b"view.time == 211", b"not memory.test_draw", b"for i = 1, 5", b"decision.roll "):
                self.assertEqual(code.count(marker), 1)
            for src, time, n in ((b"", 1, 1), (body*2, 1, 1), (code, 1, 1),
                                 (body, -1, 1), (body, 1, 0), (body, 1, 11)):
                with self.assertRaises(ValueError):
                    d.alter(src, line, time, n)
        for change in ("move result=ok", "train result=denied", "gather result=okay", ""):
            with self.assertRaises(ValueError):
                d.event(dict(changed=change))

    def test_same_hires_before_an_unrelated_move_on_both_sides(self):
        food = "train n=1 a=3018 result=ok"
        hire = "train n=1 a=4029 first=33554459 result=ok"
        second = "train n=1 a=4029 first=33554669 result=ok"
        move = "move n=25 result=ok"
        entry = dict(policy="fieldLine", original="stop n=1 result=ok", changed=hire)
        original = ([food], [food, hire, second])
        repeat = ([food, move], [food, hire, second, move])
        observed = entry | dict(order_ms=211, original=move)
        with patch.object(d, "turn_orders", side_effect=lambda orders, start: orders):
            d.first_change(observed, entry, 211, original=original, runs=repeat)
            for extra in ([food, hire, move], [food, hire, second], [food, hire, second, move, move],
                          [food, second, hire, move], [food, hire, second.replace("ok", "denied"), move]):
                with self.assertRaises(ValueError):
                    d.first_change(observed, entry, 211, original=original, runs=([food, move], extra))
            for change in (dict(order_ms=210), dict(changed=second)):
                with self.assertRaises(ValueError):
                    d.first_change(observed | change, entry, 211, original=original, runs=repeat)
            with self.assertRaises(ValueError):
                d.first_change(observed, entry | dict(policy="other"), 211, original=original, runs=repeat)

    def test_replay_unaffordable_infantry_without_counting_a_purchase(self):
        cmd = "train n=0 a=4029 result=refused reason=cannot_afford"
        row = dict(policy="fieldLine", changed=cmd)
        self.assertEqual(d.event(row), d.HOOKS["train"])
        self.assertIsNone(d.purchase_insert([], [cmd]))
        for edit in (dict(policy="other"), dict(changed=cmd.replace("4029", "1074")),
                     dict(changed=cmd.replace("cannot_afford", "busy"))):
            with self.assertRaises(ValueError):
                d.event(row | edit)

    def test_forest_draw_precedes_any_fallback(self):
        row = self.b | dict(policy="coastTimber", original="gather a=528 result=ok", changed="move n=1")
        for name in ("coastTimber", "treeLocal", "treePath"):
            self.assertEqual(d.event(row | dict(policy=name)), d.HOOKS["forest"])
        name, hook = d.event(row)
        src = (Path(__file__).resolve().parents[4]/"data/ai/classic_lua"/name).read_bytes()
        self.assertIn(b"if view.time == 16288208", d.alter(src, hook, 16288208, 5))
        with self.assertRaises(ValueError):
            d.event(row | dict(original="gather a=528 result=denied"))

    def test_recall_keeps_the_single_gun_order(self):
        row = dict(policy="gunRecall", original="attack n=1 result=ok", changed="move n=1 result=ok")
        self.assertEqual(d.event(row), d.HOOKS["march"])
        for cmd in ("attack n=1 result=ok", "move n=1 result=refused", "move n=2 result=ok"):
            with self.assertRaisesRegex(ValueError, "one engine"):
                d.event(row | dict(changed=cmd))

    def test_wall_screen_draws_after_attack(self):
        for name in ("wallEarly", "wallCover", "wallArchers"):
            row = dict(policy=name, changed="attack n=4 a=8 result=ok")
            self.assertEqual(d.event(row), d.HOOKS["march"])
            with self.assertRaisesRegex(ValueError, "worker at the wall"):
                d.event(row | dict(changed="move n=4 a=8 result=ok"))

    def test_breach_repeats_the_same_move_with_an_escort(self):
        a = "move n=2 a=11 b=2 first=5 result=ok"
        b = a.replace("n=2", "n=14")
        row = dict(policy="passLine", original=a, changed=b)
        self.assertEqual(d.event(row), d.HOOKS["march"])
        for cmd in (a, b.replace("move", "attack"), b.replace("ok", "blocked"),
                    b.replace("a=11", "a=12"), b.replace("first=5", "first=7")):
            with self.assertRaises(ValueError):
                d.event(row | dict(changed=cmd))

    def test_march_replays_the_actual_move(self):
        row = self.b | dict(policy="paidField", original="move n=3 result=ok", changed="move n=2 result=ok")
        name, hook = d.event(row)
        for policy in ("groupBattery", "escortRatio", "marchPair", "pairDirect"):
            self.assertEqual(d.event(row | dict(policy=policy, changed="train n=1 result=ok")),
                             d.HOOKS["march"])
        src = (Path(__file__).resolve().parents[4]/"data/ai/classic_lua"/name).read_bytes()
        self.assertIn(hook.encode()+b"    if view.time == 211", d.alter(src, hook, 211, 1))
        old = b"    G.step(view, a, U.tree_work(view), classic_land, classic_land and not TAC.opts.siege and SIEGE)\n"
        self.assertTrue(d.alter(old, hook, 211, 1).startswith(old + b"    if view.time == 211"))
        land = old[:-2] + b",\n           M.dispatch.objective_filter(memory))\n"
        self.assertTrue(d.alter(land, hook, 211, 1).startswith(land + b"    if view.time == 211"))
        with self.assertRaises(ValueError):
            d.alter(src + land, hook, 211, 1)
        with self.assertRaises(ValueError):
            d.alter(old + land, hook, 211, 1)
        with self.assertRaises(ValueError):
            d.alter(src + old, hook, 211, 1)
        with self.assertRaises(ValueError):
            d.event(row | dict(original="move n=3 result=refused"))

    def test_factory_limit_repeats_the_skipped_order(self):
        row = self.b | dict(policy="lineTwo", original="train n=1 a=7024 result=ok", changed="attack n=1")
        self.assertEqual(d.event(row), d.HOOKS["train"])
        for purchase in ("train n=1 a=4028 result=ok", "train a=7024 result=denied", "attack a=7024 result=ok"):
            with self.assertRaisesRegex(ValueError, "field weapon"):
                d.event(row | dict(original=purchase))

    def test_replay_a_build_purchase_before_the_builder_is_selected(self):
        row = self.b | dict(changed="build n=1 a=34 first=5 result=ok")
        filename, hook = d.event(row)
        self.assertEqual(filename, "build.lua")
        archived = b"function M.update(view, memory)\nend\n"
        self.assertIn(b"if view.time == 211", d.alter(archived, hook, 211, 1))
        filename, hook = d.PURCHASE_HOOKS[filename, hook]
        self.assertEqual(filename, "purchasing.lua")
        src = (Path(__file__).resolve().parents[4]/"data/ai/classic_lua"/filename).read_bytes()
        self.assertIn(b"if view.time == 211", d.alter(src, hook, 211, 1))
        with self.assertRaises(ValueError):
            d.event(row | dict(changed="build n=0 a=34 result=denied"))

    def test_existing_arms_are_immutable(self):
        with TemporaryDirectory() as name:
            folder = Path(name)
            data = {"units.lua":b"hello"}
            plans = [("", None, "home", 0, data, {}), ("", None, "branch", 1, data, {})]
            d.prepare(folder, plans)
            d.prepare(folder, plans)
            self.assertEqual(list(folder.iterdir()), [folder/"rngbranch00"])
            with self.assertRaisesRegex(ValueError, "conflicting"):
                d.write_arm(folder, "branch", {"units.lua":b"changed"})
            with self.assertRaisesRegex(ValueError, "extra modules"):
                d.write_arm(folder, "branch", {"main.lua":b"new"})
            self.assertEqual((folder/"rngbranch00"/"units.lua").read_bytes(), b"hello")
            self.assertFalse((folder/"rngbranch00"/"main.lua").exists())

    def test_militia_call_uses_event_time_before_the_next_update(self):
        row = dict(policy="stockWaveMeet", original="attack n=1 result=ok", changed="move n=1 result=ok")
        name, hook = d.event(row)
        self.assertEqual(name, "militia.lua")
        body = d.alter(hook.encode(), hook, 312, 2)
        self.assertIn(b"if time == 312", body)
        self.assertNotIn(b"view.time", body)
        for changes in (dict(policy="otherMeet"), dict(original="attack n=1 result=denied")):
            with self.assertRaises(ValueError):
                d.event(row | changes)

    def test_private_group_imports_match_the_staged_manifest_and_original_config(self):
        for seat in (1, 2):
            with self.subTest(seat=seat), TemporaryDirectory() as name:
                root = Path(name)
                game = root/"rngstayBorderAid00"/"101"
                module = d.cf.audit.bank.duel.ENGINES[seat-1]
                folder = game/"scripts"/module
                folder.mkdir(parents=True)
                content = {"main.lua": b'require("classic_lua.units")',
                           "army.lua": b'require("lib.groups")\n' + d.HOOKS["march"][1].encode(),
                           "lib/groups.lua": b"return {}"}
                original, staged = {}, {}
                for path, body in content.items():
                    original[path] = sha256(body).hexdigest()
                    actual = "trial_groups.lua" if path == "lib/groups.lua" else path
                    code = d.cf.audit.private_imports(body)
                    staged[actual] = sha256(code).hexdigest()
                    (folder/actual).write_bytes(code.replace(b"classic_lua.", module.encode()+b"."))
                cfg = dict(seeds=[101], candidate=original, seconds=9000, candidate_seat=seat)
                row = dict(policy="stayBorderAid", original="attack n=5 result=ok", changed="move n=9 result=ok")
                with patch.object(d.cf.audit, "verified_modules", return_value=staged):
                    (game/"config.json").write_text(json.dumps(cfg))
                    plan = next(d.plan(root, 101, seat, 211, row, row, [5]))
                    _, _, arm, _, data, checks = plan
                    d.write_arm(root, arm, data)
                    d.write_arm(root, arm, data)
                    self.assertEqual((root/f"rng{arm}00"/"lib/groups.lua").read_bytes(), b"return {}")
                    self.assertIn(b'require("lib.groups")', data["army.lua"])
                    self.assertEqual(checks["army.lua"],
                                     sha256(d.cf.audit.private_imports(data["army.lua"])).hexdigest())
                    for path in original:
                        cfg["candidate"] = original | {path:"invalid"}
                        (game/"config.json").write_text(json.dumps(cfg))
                        with self.assertRaises(ValueError):
                            d.template(root, 101, seat, "stayBorderAid")

    def test_reserve_can_start_after_a_prior_defense_change(self):
        row = dict(policy="holdTwelve", original="train n=1 a=4029 result=ok", changed="attack n=2 result=ok")
        for value in ("holdTwelve", "darkEight", "holdSlow", "stoneReserve"):
            self.assertEqual(d.event(row | dict(policy=value)), d.HOOKS["standing"])
            for cmd in ("train n=0 result=refused", "train n=2 result=ok", "train n=1 result=refused"):
                with self.assertRaises(ValueError):
                    d.event(row | dict(policy=value, original=cmd))
        self.assertEqual(d.event(row | dict(original="attack n=5 result=ok")), d.HOOKS["march"])
        with self.assertRaises(ValueError):
            d.event(row | dict(policy="darkTwelve", original="move n=2 result=ok"))

    def test_earlier_advance_perturbs_the_update_that_redirected_workers(self):
        row = dict(policy="stoneColumn", original="gather n=1 a=108 result=ok", changed="stop n=1 result=ok")
        module, hook = d.event(row)
        self.assertEqual((module, hook), d.HOOKS["development"])
        for policy in ("stoneDemand", "stoneShare", "stoneRates"):
            self.assertEqual(d.event(row | dict(policy=policy)), ("econ.lua", hook))
        with self.assertRaises(ValueError):
            d.event(row | dict(policy="stoneDemand", original="train n=1 result=ok", changed=""))
        self.assertIn(b"if view.time == 211", d.alter(hook.encode(), hook, 211, 1))
        with self.assertRaises(ValueError):
            d.event(row | dict(original="", changed="stop n=1 result=refused"))

    def test_source_seat_and_content(self):
        with TemporaryDirectory() as name:
            root = Path(name)
            game = root/"rngpilot00"/"101"
            module = d.cf.audit.bank.duel.ENGINES[1]
            folder = game/"scripts"/module
            folder.mkdir(parents=True)
            (folder/"main.lua").write_text(f'require("{module}.units")')
            source = b'require("classic_lua.units")'
            hashes = {"main.lua":sha256(source).hexdigest()}
            cfg = dict(seeds=[101], candidate=hashes, seconds=9000, candidate_seat=2)
            with patch.object(d.cf.audit, "verified_modules", return_value=hashes):
                for changes in ({}, {"seeds":[102]}, {"candidate_seat":1}, {"candidate":{"main.lua":"invalid"}},
                                {"seconds":18000}):
                    (game/"config.json").write_text(json.dumps(cfg | changes))
                    if changes.get("seconds") == 18000:
                        self.assertEqual(d.template(root, 101, 2, "pilot", 18000), (game, {"main.lua"}, hashes))
                    if changes:
                        with self.assertRaises(ValueError):
                            d.template(root, 101, 2, "pilot")
                    else:
                        self.assertEqual(d.template(root, 101, 2, "pilot"), (game, {"main.lua"}, hashes))
                        self.assertEqual(d.source(game, 2, "main.lua"), source)
                with self.assertRaises(ValueError):
                    d.template(root, 101, 2, "../pilot")

    def test_draw_receipts_must_agree_in_both_seats(self):
        with TemporaryDirectory() as name:
            a, b = (Path(name)/k for k in ("base", "pilot"))
            for root in (a, b):
                root.mkdir()
                (root/"ticks").write_bytes(b"ms=30 state=abc\n")
            (a/"game.log").write_text("original\n")
            marker = "EE-AI 211 p2 next next.print classic_lua decision.roll draws="
            history = {}
            def values(line, n):
                (b/"game.log").write_text("original\n"+line+"\n")
                return d.rolls.check_prefix(b, a, 211, n, history, d.TAG, marker)
            self.assertEqual(list(values(marker+"4", 1)), [4])
            self.assertEqual(list(values(marker+"4,9", 2)), [4, 9])
            for line in (marker+"5,9", marker+"4,65536", marker+"4", marker.replace("p2", "p1")+"4,9",
                         marker+"4,9\n"+marker+"4,9", "unexpected\n"+marker+"4,9"):
                with self.assertRaises(ValueError):
                    values(line, 2)

    def test_soldier_probe_runs_once_at_each_hook(self):
        body = "-- ordinary recruits.\n"+"".join(v for v, _ in r.HOOKS)
        code = r.observe(body.encode())
        for receipt in (b"classic_lua recruits.paid ", b"classic_lua recruits.seen ", b"classic_lua recruits.places "):
            self.assertEqual(code.count(receipt), 1)
        for invalid in (b"", body.encode()*2, code):
            with self.assertRaises(ValueError):
                r.observe(invalid)
        with self.assertRaisesRegex(ValueError, "incomplete"):
            r.panel(None, (101, 2, 8999999, self.a, self.b), None, (300000, 900000))

    def test_support_counts_the_previous_positions_and_excludes_the_recruit(self):
        def report(t, data):
            return f"EE-AI {t} p2 next next.print classic_lua recruits.places units={data} | f=100"
        rows = [report(90, "-"), report(110, "7:2:2/8:6:2/9:8:2/10:11:2/11:11:3"), report(132, "7:12:2")]
        positions = r.snapshots(rows, 2, 100, 90)
        soldier = dict(unit=7, first_received_ms=34, first_dealt_ms=30)
        self.assertEqual(r.support(positions, soldier),
                         dict(contact_ms=30, lag_ms=20, prior_x=2, prior_y=2, allies4=1, allies6=2, allies9=3))
        self.assertEqual(r.support(positions, soldier | dict(first_dealt_ms=None))["allies6"], 0)
        for edits in (dict(unit=1), dict(first_received_ms=0), dict(first_dealt_ms=None, first_received_ms=None),
                      dict(first_dealt_ms=None, first_received_ms=20000)):
            self.assertIsNone(r.support(positions, soldier | edits)["allies6"])
        for invalid in (rows*2, [], [report(100, "1:3:4/1:4:4")], [rows[0].replace("p2", "p1")]):
            with self.assertRaises(ValueError):
                r.snapshots(invalid, 2, 100, 90)

if __name__ == "__main__":
    unittest.main()
