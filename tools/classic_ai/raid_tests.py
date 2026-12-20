"""Check raid attribution without starting the simulator."""
from collections import Counter
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from raids import fleets, gold, metrics, report, timing


def event(at, msg, seat=2):
    return f"debugstring EE-AI {at} p{seat} {msg} | f=0"


class RaidTests(unittest.TestCase):
    def test_timing_swap_checks_order_and_actual_prefix(self):
        with tempfile.TemporaryDirectory() as root:
            before, after = Path(root) / "before", Path(root) / "after"
            before.mkdir()
            after.mkdir()
            (after / "trace").write_text("\n".join((
                event(1000, "trial.timing due=1500 force=2000 army=11 workers=51 k=250"),
                event(2000, "next next.print classic_lua epoch.advance from=1 to=2 order"),
            )))
            trace = "CT 1 ms=900 hash=a\nCT 2 ms=1500 hash=b\nCT 3 ms=2100 hash=c\n"
            (before / "ticks").write_text(trace)
            (after / "ticks").write_text(trace.replace("hash=c", "hash=d"))
            row = timing.compare(before, after, 1000, 2000)
            self.assertEqual((row["pre_order_ticks"], row["matching_ticks"], row["first_change_ms"]),
                             (1, 2, 2100))
            with self.assertRaisesRegex(ValueError, "intervention failed"):
                timing.compare(before, after, 1000, 1500)
            (after / "ticks").write_text(trace.replace("hash=a", "hash=z"))
            with self.assertRaisesRegex(ValueError, "before intervention"):
                timing.compare(before, after, 1000, 2000)
            (after / "ticks").write_text(trace.split("CT 3")[0])
            with self.assertRaisesRegex(ValueError, "unequal checksum"):
                timing.compare(before, after, 1000, 2000)

    def test_report_splits_by_seed_and_keeps_both_seats(self):
        template = dict.fromkeys(report.TOTALS + (
            "economy", "damage", "strength", "army", "citizens", "bronze_ms", "end_citizens", "end_strength",
            "sent", "healed", "hit_again", "dead", "dead_in_5s", "timeout", "pending", "intercepts",
            "idle_samples", "citizen_samples", "cutoff_ms",
        ), 0)
        rows = [dict(template, seed=s, seat=p, policy=name, result="cap", raids=p, net_advantage=d)
                for s in (30, 48) for p in (2, 3) for name, d in (("verified", 0), ("fixed", 40 - s))]
        summary = list(report.summarize(rows, {30}))
        self.assertEqual([(r["sample"], r["net_advantage_diff"], r["raids"]) for r in summary[1::2]],
                         [("pilot", 20, 5), ("fresh", -16, 5), ("all", 4, 10)])
        self.assertEqual((summary[-1]["median_seed_diff"], summary[-1]["net_excluding_best"],
                          summary[-1]["net_excluding_worst"]), (2, -16, 20))
        for subset, pilot in ((rows[:-2], {30}), (rows + rows[:2], {30}), (rows, {31})):
            with self.assertRaises(ValueError):
                list(report.summarize(subset, pilot))
        legacy = [{k: v for k, v in row.items() if k not in metrics.HELM_FIELDS} for row in rows]
        self.assertNotIn("naval_reached", list(report.summarize(legacy, {30}))[0])
        early = [{k: v for k, v in row.items() if k not in metrics.FLAG_FIELDS} for row in rows]
        subtotal = list(report.summarize(early, {30}))[0]
        self.assertIn("naval_reached", subtotal)
        self.assertNotIn("naval_flagged_tasks", subtotal)
        with self.assertRaises(ValueError):
            list(report.summarize(early[:2] + rows[2:], {30}))
        with self.assertRaises(ValueError):
            list(report.summarize(legacy[:2] + rows[2:], {30}))

    def test_only_live_raid_hit_sources_count(self):
        hit = "combat hit source=2 victim=10 owner=3 x=1 y=1 hp=5"
        lines = [event(0, hit), event(1, "trial.roster id=9 units=1"),
                 event(1, "trial.roster id=9 units=2,3"), event(1, "army.raid sent=3"),
                 event(2, hit, 3), event(2, hit.replace("source=2", "source=4")),
                 event(2, hit), event(3, hit), event(4, "group flee id=9 enemy=5"),
                 event(5004, "army.raid done ms=5003 sent=3 back=3 why=fled"),
                 event(5004, "next next.cmd stop n=3 a=0 b=0 first=1 result=ok reason=none"), event(5005, hit)]
        r = metrics.inspect(lines, 2, 6000)
        self.assertEqual((r["raid_damage"], r["attackers"], r["dispatched"]), (10, 1, 3))
        self.assertEqual((r["fled"], r["stopped_within_5s"], r["ended_no_damage"]), (1, 1, 0))
        self.assertEqual(metrics.inspect(lines, 2, 3)["ended"], 0)

    def test_release_is_distinct_from_a_successful_stop(self):
        lines = [event(0, "trial.roster id=4 units=7"), event(0, "army.raid sent=1"),
                 event(1, "group flee id=4 enemy=9"), event(2, "army.raid done ms=2 back=1 why=fled")]
        wrong = event(2, "next next.cmd stop n=2 a=0 b=0 first=1 result=ok reason=none")
        for trace in (lines, lines + [wrong]):
            r = metrics.inspect(trace, 2, 5000)
            self.assertEqual((r["released_within_5s"], r["stopped_within_5s"]), (1, 0))

    def test_fast_homecoming_is_not_an_interrupted_escape(self):
        for suffix, expected in (("", (0, 0)), (" task=defend", (1, 0)), (" task=retreat", (0, 1))):
            lines = [event(0, "trial.roster id=4 units=7"), event(0, "army.raid sent=1"),
                     event(1, "group flee id=4 enemy=9"),
                     event(2, "army.raid done ms=2 back=1 why=fled" + suffix),
                     event(2, "next next.cmd stop n=1 a=0 b=0 first=7 result=ok reason=none")]
            r = metrics.inspect(lines, 2, 5000)
            self.assertEqual(r["stopped_within_5s"], 1)
            self.assertEqual((r["stopped_at_home_5s"], r["stopped_retreating_5s"]), expected)

    def test_slow_march_requires_one_goal_and_uninterrupted_samples(self):
        start = [event(0, "trial.roster id=4 units=7"), event(0, "army.raid sent=1")]
        def sample(i, state="moving", goal=47):
            return event(i * 30000, f"group id=4 task=raid state={state} units=1 str=65 x=5 y=3 tx={goal} ty=3")
        first = [sample(i) for i in range(1, 5)]
        for last in (sample(5, "fighting"), sample(5, goal=48), sample(6)):
            self.assertEqual(metrics.inspect(start + first + [last], 2, 180000)["low_progress_raids"], 0)
        self.assertEqual(metrics.inspect(start + first + [sample(5), sample(6)], 2, 180000)["low_progress_raids"], 1)

    def test_only_assigned_naval_tasks_count_and_only_once(self):
        order = event(1, "classic_lua army.task id=7 mission=1 unit at=32,82 units=3 navy")
        def sample(i, task="attack"):
            return event(i * 30000, f"group id=7 task={task} state=moving units=3 str=500 x=25 y=46 tx=32 ty=82")
        lines = [sample(i) for i in range(1, 7)]
        for trace in (lines, [order] + lines[:4] + [sample(5, "defend")]):
            self.assertEqual(metrics.inspect(trace, 2, 180000)["low_progress_naval_tasks"], 0)
        r = metrics.inspect([order] + lines, 2, 180000)
        self.assertEqual((r["naval_tasks"], r["low_progress_naval_tasks"], r["low_progress_raids"]), (1, 1, 0))

    def test_assignments_match_first_arrival_for_original_point(self):
        order = "classic_lua army.task id=7 mission=1 sea at=32,82 units=3 navy"
        arrival = "trial.arrive id=7 at=32,82"
        lines = [event(1, arrival), event(2, order), event(3, arrival, 3),
                 event(4, arrival.replace("32,82", "80,40")), event(7, arrival), event(10, arrival),
                 event(12, order), event(13, order.replace("32,82", "70,40")), event(14, arrival),
                 event(20, arrival.replace("32,82", "70,40"))]
        r = metrics.inspect(lines, 2, 20)
        self.assertEqual((r["naval_tasks"], r["naval_reached"], r["naval_arrival_ms"]), (3, 2, 12))
        self.assertEqual((r["naval_replaced"], r["naval_gone"], r["naval_pending"]), (1, 0, 0))

    def test_lost_reassigned_and_pending_fleets_are_separate(self):
        order = "classic_lua army.task id=7 mission=1 sea at=32,82 units=3 navy"
        lines = [event(1, order), event(2, "group gone id=7 task=defend lost=3"),
                 event(3, order.replace("id=7", "id=8")), event(4, order.replace("id=7", "id=9")),
                 event(5, "army.task id=8 mission=2 location at=33,90 units=2"),
                 event(6, "trial.arrive id=8 at=32,82"), event(9, "trial.arrive id=9 at=32,82")]
        r = metrics.inspect(lines, 2, 8)
        self.assertEqual((r["naval_tasks"], r["naval_reached"], r["naval_replaced"], r["naval_gone"],
                          r["naval_pending"]), (3, 0, 1, 1, 1))

    def test_bad_rally_goal_and_intermediate_leg_do_not_overlap(self):
        lines = [event(i, "trial.sail id=7 " + msg) for i, msg in enumerate((
            "phase=wait goal=0 leg=0", "phase=gather goal=0 leg=1", "phase=task goal=1 leg=0",
            "phase=task goal=0 leg=0", "phase=task goal=1 leg=1"))]
        r = metrics.inspect(lines, 2, 4)
        self.assertEqual((r["naval_moves"], r["naval_wrong_rally"], r["naval_wrong_goal"],
                          r["naval_wrong_leg"]), (5, 2, 1, 1))

    def test_flagged_move_can_arrive_and_replacement_drops_the_flag(self):
        order = "classic_lua army.task id=6 mission=1 sea at=70,91 units=3 navy"
        flag = "trial.sail id=6 phase=task goal=0 leg=0"
        arrival = "trial.arrive id=6 at=70,91"
        messages = [flag, order, flag, flag, arrival, arrival, order, flag, order, arrival]
        result = metrics.inspect([event(i, m) for i, m in enumerate(messages)], 2, 10)
        self.assertEqual((result["naval_wrong_goal"], result["naval_flagged_tasks"],
                          result["naval_flagged_reached"], result["naval_reached"]), (4, 2, 1, 2))

    def test_fleet_assignments_and_repeated_idle_orders_have_separate_denominators(self):
        counts = Counter(naval_tasks=5, naval_reached=2, naval_replaced=1, naval_gone=1,
                         naval_pending=1, naval_arrival_ms=51000)
        trips = [dict(seed=seed, player=2, unit=42, start_ms=i * 10000, x=3, y=5,
                      status="ended", next_activity="Idle", seconds=1,
                      distance=9, remaining=8, travel=1, longest_stop_s=0, repeat_attack=False, peak_wait_rate=0)
                 for i, seed in enumerate((2, 2, 2, 3))]
        result = fleets.summarize("sample", "sea", "ALL", counts, trips)
        self.assertEqual((result["task_arrival_pct"], result["mean_task_seconds"]), (40, 25.5))
        self.assertEqual((result["idle"], result["idle_units"], result["most_idle_endings_per_unit"]),
                         (4, 2, 3))
        self.assertEqual(result["all_progress_tiles_s"], 1)
        for trip in trips[:3]:
            trip.update(remaining=9, travel=0.01)
        repeated = fleets.summarize("sample", "sea", "ALL", counts, trips)
        self.assertEqual((repeated["units"], repeated["motionless_idle"], repeated["motionless_idle_units"]),
                         (2, 3, 1))
        self.assertEqual((repeated["motionless_retry_runs"], repeated["motionless_retries"],
                          repeated["longest_retry_span_s"]), (1, 2, 21))
        counts["naval_tasks"] += 1
        with self.assertRaisesRegex(ValueError, "unaccounted fleet task"):
            fleets.summarize("sample", "sea", 2, counts, [])

    def test_idle_retries_require_one_ship_at_one_spot_and_no_intervening_trip(self):
        def order(ms, **changes):
            return dict(dict(seed=4, player=2, unit=42, status="ended", next_activity="Idle",
                             x=4, y=9, travel=0, start_ms=ms, seconds=0.875), **changes)

        orders = [order(0), order(9000, seed=8), order(10000, player=3), order(11000, unit=43),
                  order(12000, x=4.15), order(15000, x=4.3), order(16000, status="arrived"),
                  order(18000, x=4.3), order(20000, x=4.3, travel=0.25), order(21000, x=4.3)]
        self.assertEqual(fleets.idle_retries(orders),
                         dict(motionless_retry_runs=1, motionless_retries=1, longest_retry_span_s=12.875))

    def test_steering_rates_pool_observations_and_search_cost_requires_all_games(self):
        counts = Counter(moving_samples=100, reverse=2, near_pairs=50, close_cross=1, steps=200)
        counts.update(moving_samples=400, reverse=1, near_pairs=200, close_cross=1, steps=300)
        row = fleets.summarize("candidate", "sea", "ALL", counts, [])
        self.assertEqual((row["reverse_per_1000"], row["close_cross_per_1000_pairs"], row["match_steps"]),
                         (6, 8, 500))
        counts.update(missing_search_logs=1)
        row = fleets.summarize("candidate", "sea", "ALL", counts, [])
        self.assertIsNone(row["match_steps"])
        self.assertEqual(row["reverse_per_1000"], 6)

    def test_first_contact_and_unfinished_raids(self):
        contact = "trial.contact id=4 front=1 rear=1 siege=1 front2=36 rear2=4"
        lines = [event(0, "trial.roster id=4 units=7,8"), event(0, "army.raid sent=2"),
                 event(1, contact), event(2, contact), event(3, "group gone id=4 task=raid"),
                 event(4, "trial.roster id=5 units=11"), event(4, "army.raid sent=1")]
        r = metrics.inspect(lines, 2, 5)
        self.assertEqual((r["mixed_contacts"], r["rear_closer"], r["siege_contacts"]), (1, 1, 1))
        self.assertEqual((r["raids"], r["ended"], r["ended_no_damage"]), (2, 1, 1))

    def test_tower_losses_are_seat_specific(self):
        death = "cp unit.death unit=arch03_bow x=4 y=3 killer=3:b_guard_tower_paleo:t kd=3"
        lines = [event(1, death), event(2, death, 3), event(3, death, 3),
                 event(4, "next next.death unit=citizen x=10 tower=-1 drop=7"),
                 event(4, "next next.death unit=citizen x=10 tower=8 drop=7")]
        r = metrics.inspect(lines, 2, 4)
        self.assertEqual((r["land_tower_deaths"], r["enemy_land_tower_deaths"]), (1, 2))
        self.assertEqual(r["citizen_deaths_far_from_tower"], 1)

    def test_fishing_and_land_worker_deaths_are_distinct(self):
        boat = "next next.death unit=boat x=3 y=2 killer=3:s03_copper_frigate:n kd=4"
        worker = boat.replace("unit=boat", "unit=citizen")
        lines = [event(1, boat), event(1, worker), event(2, worker.replace("3:s03_copper_frigate:n", "0:lion:a")),
                 event(2, worker.replace("3:s03_copper_frigate:n", "2:inf01_clubman:s"), 3), event(4, boat)]
        r = metrics.inspect(lines, 3, 3)
        self.assertEqual((r["worker_deaths"], r["boat_deaths"], r["enemy_worker_deaths"],
                          r["enemy_boat_deaths"], r["naval_worker_kills"], r["naval_boat_kills"]),
                         (1, 0, 2, 1, 1, 1))

    def test_missing_roster(self):
        with self.assertRaises(ValueError):
            metrics.inspect([event(10, "army.raid sent=4")], 2, 20)

    def test_worksite_response_is_distinct_from_a_direct_assault(self):
        response = "classic_lua army.raid response id=4 tower=42,42"
        lines = [event(0, response, 3), event(1, "trial.roster id=4 units=7,8"),
                 event(1, response), event(1, "classic_lua army.raid sent=2")]
        r = metrics.inspect(lines, 2, 5)
        self.assertEqual((r["raids"], r["response_raids"], r["counter_raids"]), (1, 1, 0))
        with self.assertRaises(ValueError):
            metrics.inspect([event(1, response)], 2, 5)

    def test_upgrades_during_raid_and_after_release(self):
        hit = "combat hit source={} victim=11 owner=3 x=1 y=1 hp=1"
        lines = [event(0, "trial.roster id=4 units=7,8"), event(0, "trial.counter id=4 tower=11 x=1"),
                 event(0, "army.raid sent=2"), event(0, "trial.volley id=4 tower=11 n=2 hp=200 code=ok"),
                 event(1, hit.format(7)), event(1, hit.format(99)),
                 event(2, "trial.swap old=7 new=42"), event(2, "trial.swap old=42 new=9", 3),
                 event(3, hit.format(7)), event(3, hit.format(42)), event(4, "trial.cleared id=4 tower=11 left=2"),
                 event(4, "group flee id=4 enemy=9"), event(6000, "army.raid escape id=4 units=2"),
                 event(16000, "army.raid done ms=16000 why=fled"), event(16001, "trial.swap old=42 new=55"),
                 event(16002, "combat hit source=33 victim=55 owner=2 x=12 y=3 hp=5", 3),
                 event(16002, "cp unit.death unit=inf02_soldier x=12 y=3 d=20 killer=3:b_guard_tower_copper:t kd=3")]
        r = metrics.inspect(lines, 2, 31000)
        self.assertEqual((r["raid_upgrades"], r["raid_damage"], r["attackers"]), (1, 2, 1))
        self.assertEqual((r["counter_raids"], r["counter_damage"], r["counter_cleared"]), (1, 2, 1))
        self.assertEqual((r["counter_first_orders"], r["counter_first_refused"], r["counter_attackers"],
                          r["counter_hits"]), (1, 0, 1, 2))
        self.assertEqual((r["escapes"], r["released_tower_deaths"], r["flee_tower_deaths"]), (1, 1, 1))

    def test_mine_and_income_metrics_respect_seat_and_end(self):
        income = "cp income got=150/80/20/33/7 stock=0"
        lines = [event(1, "classic_lua tower.mine id=184 tower=42,42"), event(2, income),
                 event(3, income, 3), event(4, income),
                 event(4, "next next.death unit=citizen x=45 y=42 d=37 killer=3:b_guard_tower_copper:t "
                          "kd=3 doing=gold now=move tower=23 drop=22"), event(5, income)]
        r = metrics.inspect(lines, 2, 4)
        self.assertEqual((r["gold_income"], r["gold_tower_deaths"], r["mine_warnings"]), (66, 1, 1))

    def test_flee_window_includes_released_units_but_not_nearby_units(self):
        hit = "combat hit source=33 victim=7 owner=2 x=12 y=3 hp=5"
        death = "cp unit.death unit=inf02_soldier x=12 y=3 d=20 goal=move killer=3:b_guard_tower_copper:t kd=3"
        lines = [event(0, "trial.roster id=4 units=7,8"), event(0, "army.raid sent=2"),
                 event(1, "group flee id=4 enemy=9"), event(1001, "army.raid done ms=1001 why=fled"),
                 event(1100, hit.replace("x=12", "x=11"), 3), event(1100, death),
                 event(1200, hit.replace("victim=7", "victim=22"), 3), event(1200, death),
                 event(1300, hit, 3), event(1300, death),
                 event(30002, hit.replace("victim=7", "victim=8"), 3), event(30002, death)]
        row = metrics.inspect(lines, 2, 31000)
        self.assertEqual((row["land_tower_deaths"], row["matched_land_tower_deaths"]), (4, 3))
        self.assertEqual((row["released_tower_deaths"], row["flee_tower_deaths"]), (2, 1))
        self.assertEqual(metrics.inspect(lines, 2, 2000)["complete_flee_windows"], 0)

    def test_selected_unit_can_die_before_dispatch(self):
        lines = [event(0, "trial.roster id=8 units=1,2"), event(0, "army.raid sent=3")]
        r = metrics.inspect(lines, 2, 5)
        self.assertEqual((r["requested"], r["dispatched"]), (3, 2))

    def test_no_free_units_does_not_consume_first_contact(self):
        empty = event(2, "trial.contact id=9 front=0 rear=0 siege=0 front2=-1 rear2=-1")
        lines = [event(0, "trial.roster id=9 units=1,2"), event(1, "army.raid sent=2"),
                 empty, empty, event(3, "trial.contact id=9 front=1 rear=1 siege=0 front2=1 rear2=9")]
        r = metrics.inspect(lines, 2, 3)
        self.assertEqual((r["blocked_contacts"], r["contacts"], r["mixed_contacts"],
                          r["single_melee_contacts"], r["rear_closer"]), (1, 1, 1, 1, 0))

    def test_worksite_gets_only_its_own_hits(self):
        hit = "combat hit source=17 victim=11 owner=3 x=2 y=8 hp=10"
        death = "cp unit.death unit=inf01_clubman x=2 y=8 d=3 killer=2:b_guard_tower_copper:t kd=4"
        lines = [event(0, "next next.cmd build n=1 a=461 b=17 ids=1 first=2 result=ok reason=none"),
                 event(0, "trial.worksite x=1 y=2 workers=5"),
                 event(0, "classic_lua build.start b_guard_tower_copper"),
                 event(2, hit.replace("source=17", "source=18")), event(2, death, 3),
                 event(3, hit), event(4, hit), event(4, death, 3)]
        r = metrics.inspect(lines, 2, 4)
        self.assertEqual((r["new_towers"], r["worksite_starts"], r["worksite_towers_hit"]), (1, 1, 1))
        self.assertEqual((r["worksite_damage"], r["worksite_land_kills"], r["enemy_land_tower_deaths"]),
                         (20, 1, 2))

    def test_route_into_remembered_tower_with_clear_straight_line(self):
        hit = event(2, "combat hit source=13 victim=7 owner=2 x=45 y=42 hp=50", 3)
        death = event(2, "next next.death unit=citizen x=45 y=42 d=37 killer=3:b_guard_tower_copper:t "
                         "kd=3 doing=gold now=move tower=23 drop=22")
        order = event(1, "probe.gold unit=7 from=43,70 mine=184 to=26,50 known=42,42,5")
        r = gold.inspect([order, hit, death], 2)["184 at 26,50"]
        self.assertEqual((r["deaths"], r["clear_with_memory"], r["died_inside_remembered_radius"]),
                         (1, 1, 1))
        other = event(1, "next next.cmd gather n=1 a=99 b=0 ids=1 first=7 result=ok reason=none")
        self.assertEqual(gold.inspect([order, other, hit, death], 2)["unlinked"]["deaths"], 1)
        self.assertTrue(gold.risk((0, 0), (10, 0), (5, 1, 1)))
        self.assertTrue(gold.risk((0, 0), (10, 0), (11, 0, 1)))
        self.assertFalse(gold.risk((0, 0), (10, 0), (-1, 0, 1)))


if __name__ == "__main__":
    unittest.main()
