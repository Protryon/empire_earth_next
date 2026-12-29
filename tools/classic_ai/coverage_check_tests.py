"""Coverage checks should distinguish simulated activity, passive survivors and the profiler."""
import io
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import coverage_check as coverage


class CoverageCheck(unittest.TestCase):
    def test_terminal_frame_at_the_next_sample_boundary(self):
        # On 49246, the driver's final tick and report agreed at 4230086.
        end = 4230086
        report = dict(game_ms=end, outcome="game-end", samples=[dict(game_ms=end)])
        series = [(t + 47, {}) for t in range(0, 4200001, 30000)]
        samples = {1: series, 2: series}
        check = coverage.samples_reach_finish
        seats = [1, 2]
        self.assertTrue(check(report, samples, seats, None))
        self.assertFalse(check(report, samples, seats, end + 1))
        self.assertFalse(check(report, samples, seats, end))
        self.assertFalse(check(dict(report, outcome="time-cap"), samples, seats, None))
        self.assertFalse(check(dict(report, samples=[]), samples, seats, None))
        self.assertFalse(check(dict(report, samples=[dict(game_ms=end-1)]), samples, seats, None))
        self.assertFalse(check(dict(report, game_ms=4231000, samples=[dict(game_ms=4231000)]), samples, seats, None))
        for bad in (series[:-1], series[1:], series[:-2] + series[-1:], series + [series[-1]]):
            self.assertFalse(check(report, {1: bad, 2: bad}, seats, None))
        self.assertFalse(check(report, {1: series}, seats, None))
        self.assertFalse(check(report, {1: series, 2: series[:-1]}, seats, None))
        self.assertFalse(check(report, {1: series, 2: [(45, {})] + series[1:]}, seats, None))

        # An ordinary cap with no marker, and a natural final sample.
        self.assertTrue(check(dict(report, outcome="time-cap", game_ms=4230000), samples, seats, None))
        final = {p: series + [(end, {})] for p in seats}
        self.assertTrue(check(report, final, seats, end))
        self.assertFalse(check(dict(report, game_ms=end-1), final, seats, None))

    def test_opening_actions_cannot_change_the_opponent_civilization(self):
        from types import SimpleNamespace
        args = SimpleNamespace(output=Path("games"), profile=True)
        for label, name in (("Ancient_Greece", "Classical Greece"), ("Russia", "Russia"),
                            ("Kingdom_of_Israel", "Kingdom of Israel")):
            with patch.object(coverage, "run", return_value=0) as run, patch.object(
                    coverage.duel.game_log, "read", return_value=({}, {2: {"civ": label}})) as read:
                self.assertEqual(coverage.matched_pair(args, 48108), 0)
                read.assert_called_once_with(args.output / "48108/prior/game.log")
                self.assertEqual([(c.args[2:], c.kwargs) for c in run.call_args_list], [
                    (("prior", False), {}), (("current", False), {"opponent_civ": name}),
                    (("prior", True), {}), (("current", True), {"opponent_civ": name})])

    def test_no_fallback_draw_if_a_comparison_cannot_be_matched(self):
        with self.assertRaisesRegex(ValueError, "two players"):
            coverage.matched_pair(None, 48102)
        with self.assertRaisesRegex(ValueError, "missing civilization"):
            coverage.opponent_file("-")
        with patch.object(coverage, "run", return_value=2) as run:
            self.assertEqual(coverage.matched_pair(None, 48108), 2)
            run.assert_called_once_with(None, 48108, "prior", False)

    def test_preparing_both_variants_keeps_json_output_clean(self):
        with tempfile.TemporaryDirectory() as temp, patch("sys.stdout", new_callable=io.StringIO) as out:
            for profile in (False, True):
                root = Path(temp) / str(profile)
                root.mkdir()
                coverage.prepare(root, coverage.duel.pair.AI / "classic_lua", profile)
            self.assertEqual(out.getvalue(), "")

    def test_only_the_selected_seat_changes_with_a_fixed_opponent(self):
        import json
        import shutil
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            prior = coverage.duel.pair.AI / "classic_lua"
            new = root / "new"
            shutil.copytree(prior, new)
            with (new / "purchasing.lua").open("ab") as stream:
                stream.write(b"\n-- trial\n")
            for seat in (1, 2):
                for profile in (False, True):
                    folder = root / f"{seat}-{profile}"
                    coverage.prepare(folder, new, profile, True, prior, seat)
                    scripts = folder / "scripts"
                    self.assertEqual(json.loads((scripts / "sources.json").read_text())["changed"], ["purchasing.lua"])
                    for pos, controller in enumerate(coverage.duel.ENGINES, 1):
                        module = scripts / controller
                        self.assertEqual(b"-- trial" in (module / "purchasing.lua").read_bytes(), seat == pos)
                        self.assertEqual(b"coverage.hangar" in (module / "main.lua").read_bytes(), profile)

    def test_teams_are_seat_numbers_and_era_uses_the_lobby_index(self):
        flags = coverage.flags(Path("example"), 48102, coverage.STARTS[48102])
        self.assertEqual(flags[flags.index("--ai")+1], "3")
        self.assertEqual([flags[i+1] for i, token in enumerate(flags) if token == "--lobby"],
                         ["181=Standard - High", "183=#3", "62=1", "63=1", "64=2", "65=2"])

    def test_only_receipts_reset_the_clock_and_boats_are_not_a_live_town(self):
        commands = ["EE-AI 1000 p1 next next.cmd move result=ok | f=10",
                    "EE-AI 350000 p1 next next.cmd train result=failed | f=0"]
        sample = "p1 sample result=0 buildings=2 citizens=3 boats=1"
        lines = [*commands, "EE-AI 400000 p1 - deposit amount=10",
                 "EE-GAME 630000 " + sample, "EE-GAME 700000 " + sample.replace("boats=1", "boats=3"),
                 "EE-GAME 900000 " + sample, "EE-GAME 2000000 " + sample.replace("result=0", "result=2")]
        rows, calls = coverage.activity(lines, [1], False)
        self.assertEqual(calls, commands)
        self.assertEqual((rows[1]["orders"], rows[1]["deposits"]), (1, 1))
        self.assertEqual((rows[1]["order_gap"], rows[1]["deposit_gap"]), (629000, 230000))

    def test_distinguish_fleet_reports_from_ordinary_retirement_and_deployment(self):
        lines = [f"EE-AI 1 p1 next next.print classic_lua {body}" for body in (
            "army.kill naval citizens=55", "army.kill space citizens=2",
            "army.kill citizens=6 surplus=6", "fleet.paid class=s10_u_boat n=2")]
        rows, _ = coverage.activity(lines, [1, 2], False)
        self.assertEqual(rows[1]["reported_fleet_retirements"], 57)
        self.assertEqual(rows[1]["fleet_paid_at_cap"], 2)
        self.assertIsNone(rows[1]["ship_ms"])
        self.assertEqual(rows[2]["reported_fleet_retirements"], 0)

    def test_fleet_requires_a_live_combat_ship(self):
        dock = "p2 next next.print classic_lua fleet docks=3 carriers=1 corvettes=0 fighters=0 capitals=0"
        lines = ["EE-AI 1000 " + dock, "EE-AI 3000 " + dock.replace("fighters=0", "fighters=2")]
        rows, _ = coverage.activity(lines, [1, 2], False)
        self.assertEqual(rows[2]["ship_ms"], 3000)
        self.assertIsNone(rows[1]["ship_ms"])

    def test_count_callbacks_under_their_own_budgets(self):
        profile = ["EE-AI 1 p1 next next.print coverage.call init used=600 budget=2000000",
                   "EE-AI 1 p1 next next.print coverage.call step used=1300000 budget=2000000",
                   "EE-AI 1 p1 - next.print coverage.call micro used=900 budget=300000",
                   "EE-AI 2 p1 - next.print coverage.call micro used=500 budget=300000"]
        rows, _ = coverage.activity(profile, [1], True)
        self.assertEqual((rows[1]["step_calls"], rows[1]["step_peak"]), (1, 1300000))
        self.assertEqual((rows[1]["micro_calls"], rows[1]["micro_peak"]), (2, 900))
        with self.assertRaisesRegex(ValueError, "incomplete"):
            coverage.activity(profile[1:], [1], True)
        with self.assertRaisesRegex(ValueError, "unexpected"):
            coverage.activity([l.replace("300000", "400000") for l in profile], [1], True)

    def test_flights_require_the_same_parked_id_and_an_on_map_position(self):
        prefix = "p1 next next.print coverage."
        lines = ["EE-AI 1 " + prefix + f"call {name} used=200 budget={budget}"
                 for name, budget in [("init", 2000000), ("step", 2000000), ("micro", 300000)]]
        lines.append("EE-AI 1 " + prefix + "hangar count=4")

        def plane(ms, uid, name, inside, x, y):
            lines.append(f"EE-AI {ms} {prefix}plane id={uid} unit={name} inside={inside} base=4 x={x} y={y}")

        space = "sp15_space_fighter"
        plane(1, 1, space, 4, 1, 1)
        plane(1, 2, "nebula", 5, -10000, -10000)
        plane(2, 3, space, 0, 7, 8)
        plane(2, 2, "heli", 0, 7, 8)
        plane(3, 1, space, 0, 1, -10000)
        plane(4, 2, "nebula", 0, 8, 8)
        plane(5, 1, space, 0, 7, 8)
        plane(6, 1, space, 0, 6, 8)
        rows, _ = coverage.activity(lines, [1], True)
        row = rows[1]
        self.assertEqual((row["air_parked"], row["air_launched"], row["air_first_ms"]), (1, 1, 4))
        self.assertEqual((row["space_parked"], row["space_launched"], row["space_first_ms"]), (1, 1, 5))
        with self.assertRaisesRegex(ValueError, "unexpected aircraft"):
            coverage.activity(lines[4:], [1], True)

    def test_identify_aircraft_after_departure_from_the_opponents_hit_events(self):
        lines = [f"EE-AI 1 p{s} next next.print coverage.call {name} used=200 budget={limit}"
                 for s in [1, 2] for name, limit in [("init", 2000000), ("step", 2000000), ("micro", 300000)]]
        lines += [
            "EE-AI 1 p1 next next.print coverage.hangar count=2",
            "EE-AI 1 p1 next next.print coverage.plane id=1 unit=nebula inside=5 x=-10000 y=-10000",
            "EE-AI 1 p1 next next.print coverage.plane id=2 unit=nebula inside=5 x=-10000 y=-10000",
            "EE-AI 8 p1 next next.print coverage.plane id=1 unit=nebula inside=0 x=1 y=1",
            "EE-AI 8 p1 next next.print coverage.plane id=2 unit=nebula inside=0 x=1 y=1",
            "EE-AI 9 p1 next next.print coverage.plane id=1 unit=nebula inside=0 x=1 y=2",
            "EE-AI 9 p1 next next.print coverage.hit ms=9 source=2 player=1 target=3",
            "EE-AI 9 p2 next next.print coverage.hit ms=7 source=2 player=1 target=3",
            "EE-AI 9 p2 next next.print coverage.hit ms=9 source=1 player=1 target=3",
            "EE-AI 9 p2 next next.print coverage.hit ms=9 source=1 player=1 target=4",
        ]
        rows, _ = coverage.activity(lines, [1, 2], True)
        self.assertEqual((rows[1]["air_launched"], rows[1]["air_moving"], rows[1]["air_engaged"]), (2, 1, 1))
        self.assertEqual(rows[2]["air_engaged"], 0)

    def test_flight_meter_can_first_see_a_parked_plane_on_the_order_tick(self):
        roster = coverage.Flights()
        for uid, ms in ((1, 4000), (2, 4000), (3, 4000), (4, 4001)):
            roster.explore(ms, uid)
            if uid == 3:
                roster.explore(ms, 12)
            row = dict(id=uid, unit="sp15_space_fighter", x=3, y=7)
            roster.sample(ms + int(uid == 2), dict(row, inside=27))
            roster.sample(ms + (30001 if uid == 4 else 5000), dict(row, inside=0))
        self.assertEqual({uid for uid, _ in roster.scouts}, {1, 3})

    def test_scout_requires_a_recent_parked_observation_before_its_order(self):
        roster = coverage.Flights()
        for uid in range(1, 6):
            def reading(ms, inside):
                roster.sample(ms, dict(id=uid, unit="nebula", inside=inside, x=7, y=5))
            reading(100, 77)
            if uid == 2:
                reading(420, 0)
            roster.explore(6201 if uid == 3 else 1000, uid if uid != 5 else 18)
            reading(31001 if uid == 4 else 6202, 0)
        row = roster.report()
        self.assertEqual((row["air_parked"], row["air_launched"], row["air_scouts"]), (5, 5, 1))

    def test_sea_carrier_fighters_are_a_subset_of_conventional_flights(self):
        roster = coverage.Flights()
        for uid, name in enumerate(("a_carrierfighter13_avenger", "a_carrierfighter11_corsair1",
                                    "a_carrierfighter12_f_14", "a_carrier_fighter11_zero",
                                    "sp15_space_fighter", "a_fighter14_f_96_nebula"), 1):
            roster.sample(100, dict(id=uid, unit=name, inside=7, x=-1, y=-1))
            roster.sample(150, dict(id=uid, unit=name, inside=0, x=8, y=9))
        roster.hits = [(1, 130), (2, 160), (5, 201), (6, 220)]
        row = roster.report()
        self.assertEqual((row["air_launched"], row["deck_launched"], row["space_launched"]), (5, 4, 1))
        self.assertEqual((row["air_engaged"], row["deck_engaged"], row["space_engaged"]), (2, 1, 1))

    def test_upgrade_and_field_count_follow_the_actual_seat(self):
        observations = [
            "EE-AI 5 p1 next next.print coverage.fields era=13 robot=0 plan=0 ordinary=7 automatic=0 want=5",
            "EE-AI 6 p1 next next.print coverage.fields era=14 robot=0 plan=0 ordinary=7 automatic=0 want=4",
            "EE-AI 7 p1 next next.print coverage.fields era=14 robot=0 plan=0 ordinary=7 automatic=0 want=0",
            "EE-AI 8 p1 next next.print coverage.fields era=14 robot=1 plan=0 ordinary=0 automatic=7 want=0",
        ]
        with self.assertRaisesRegex(ValueError, "unexpected farm"):
            coverage.activity(observations, [1], False)
        calls = [f"EE-AI 1 p1 next next.print coverage.call {name} used=100 budget={limit}"
                 for name, limit in (("init", 2000000), ("step", 2000000), ("micro", 300000))]
        row = coverage.activity(calls + observations, [1], True)[0][1]
        self.assertEqual((row["field_samples"], row["field_mismatch"]), (4, 1))
        self.assertEqual((row["field_manual"], row["field_automatic"]), (0, 7))
        self.assertEqual((row["field_unupgraded"], row["field_wanted"]), (2, 1))

    def test_collection_includes_robotic_food_but_never_sums_the_cumulative_series(self):
        samples = [
            (30000, dict(got="30/0/15/5/2", collected_total="10/0/15/5/2")),
            (60000, dict(got="11/7/0/0/9", collected_total="21/7/15/5/3")),
        ]
        values = coverage.resources_at_finish(samples)
        self.assertEqual(values["credits_food"], 41)
        self.assertEqual(values["credits_iron"], 11)
        self.assertEqual([values["collected_" + k] for k in ("food", "wood", "stone", "gold", "iron")],
                         [21, 7, 15, 5, 3])

    def test_older_matches_have_no_collection_statistic(self):
        row = coverage.resources_at_finish([(1000, dict(got="37/4/20/0/2"))])
        self.assertIsNone(row["collected_food"])
        self.assertEqual(row["credits_food"], 37)
        with self.assertRaises(ValueError):
            coverage.resources_at_finish([(1000, dict(got="1/2/3/4/5", collected_total="1/2/3/4"))])

    def test_farm_income_includes_food_credited_outside_deposits(self):
        sample = dict(result="0", stock="10/99/1/1/1", buildings="2", citizens="5", army="3", unfinished="1")
        vals = coverage.farm_economy([(30000, dict(sample, got="11/20/10/5/1")),
                                     (600000, dict(sample, got="90/10/0/4/2"))])
        self.assertEqual((vals["food"], vals["metal"], vals["low_food"], vals["economy_samples"]), (101, 12, 1, 1))
        orders = [
            "EE-AI 56 p1 next next.cmd build n=1 a=52 b=76 result=ok reason=none",
            "EE-AI 57 p1 next next.cmd build n=1 a=52 b=77 result=failed reason=none",
            "EE-AI 66 p2 next next.death unit=female_citizen",
        ]
        rows = coverage.activity(orders, [1, 2], False)[0]
        self.assertEqual((rows[1]["granaries"], rows[2]["granaries"], rows[2]["citizen_deaths"]), (1, 0, 1))

    def test_promoted_worker_with_an_old_fighter_hit_is_not_a_kill(self):
        # 50608, first seat. The stored attacker survived the garrison transfer.
        lines = [
            "EE-AI 3618220 p2 next next.death unit=citizen x=-10000 y=-10000 killer=1:sp15_space_fighter:o",
            "EE-AI 3618221 p2 next next.death unit=female_citizen x=14 y=21 killer=1:sp15_space_fighter:o",
            "EE-AI 3618222 p2 cp unit.death unit=inf15_watchman killer=1:sp15_space_corvette:s",
            "EE-AI 3618223 p2 - next.death unit=citizen x=12 y=24 killer=-1:-:-",
            "EE-AI 3618224 p1 cp unit.death unit=sp15_space_fighter killer=2:b_aa15_missile_tower:b",
            "EE-AI 3618225 p1 cp unit.death unit=sp15_space_fighter killer=-1:-:-",
            "EE-AI 3618226 p1 cp unit.death unit=sp15_space_carrier killer=2:sp15_capital_ship:s",
            "EE-AI 3618227 p2 cp unit.death unit=sp15_space_corvette killer=2:sp15_capital_ship:s",
        ]
        rows, _ = coverage.activity(lines, [1, 2], False)
        self.assertEqual(rows[2]["citizen_deaths"], 2)
        self.assertEqual(rows[2]["citizen_combat_deaths"], 1)
        self.assertEqual(rows[2]["citizens_off_map"], 1)
        self.assertEqual((rows[1]["space_kills"], rows[1]["space_worker_kills"]), (2, 1))
        self.assertEqual((rows[1]["space_losses"], rows[1]["space_combat_losses"]), (2, 1))
        self.assertEqual((rows[2]["space_kills"], rows[2]["space_worker_kills"]), (1, 0))
        self.assertEqual((rows[2]["space_losses"], rows[2]["space_combat_losses"]), (1, 0))

    def test_paid_queues_use_accepted_quantities_and_the_same_window(self):
        receipts = []
        for ms, tech, paid in [(0, 15010, 3), (7, 15005, 1), (12, 15001, 1), (15, 15006, 1),
                               (1200000, 1074, 2), (1200001, 1074, 3), (220, 13205, 2)]:
            receipts.append(f"EE-AI {ms} p3 next next.cmd train n={paid} a={tech} b=5 result=ok reason=none")
        receipts.append("EE-AI 5 p3 next next.cmd train n=0 a=15010 b=5 result=refused reason=cannot_afford")
        rows = {3: {}}
        coverage.purchases(receipts, rows)
        self.assertEqual(rows[3], dict(citizen_20=2, non_space_20=2, fighter_20=3, carrier_20=1, warship_20=1))

    def test_profile_must_match_both_commands_and_ticks(self):
        def fake(ticks, orders):
            return "start", {1: {"step_peak": 123, "orders": 5, "air_launched": 0}}, [ticks], [orders]

        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for name in ("prior", "current", "prior-profile", "current-profile"):
                (root / name).mkdir()
                (root / name / "log").write_text("")
            base = fake(42, 5)
            with patch.object(coverage, "inspect", side_effect=[base, fake(41, 5), base, fake(42, 4)]):
                rows = coverage.compare(root, 48101)
            self.assertEqual([r["profile_match"] for r in rows], [False, False])
            self.assertTrue(all("step_peak" not in r for r in rows))
            with patch.object(coverage, "inspect", return_value=base):
                self.assertTrue(all("air_launched" not in r for r in coverage.compare(root, 48101)))
                self.assertTrue(all(r["air_launched"] == 0 for r in coverage.compare(root, 48501)))
                self.assertTrue(all("air_launched" not in r for r in coverage.compare(root, 48501, profile=False)))
            failure = "SIM next.error p1 t=42000 in=micro status=6 msg=budget_exceeded"
            (root / "current/log").write_text(failure)
            with patch.object(coverage, "inspect", return_value=base):
                rows = coverage.compare(root, 48101)
            self.assertEqual((rows[0]["step_peak"], rows[1]["error"]), (123, failure))


if __name__ == "__main__":
    unittest.main()
