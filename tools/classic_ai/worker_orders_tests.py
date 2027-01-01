"""Verify the joins between the combat log, command receipts and order probes."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from worker_orders import order_summary


def event(ms, text, seat=1):
    return f"EE-AI {ms} p{seat} {text} | f=1 w=2 s=3 g=4 i=5"


def command(ms, action, worker, target, n=1, result="ok"):
    return event(ms, f"next next.cmd {action} n={n} a={target} b=9 ids=dd first={worker} result={result}")


def hit(ms, victim):
    return event(ms, f"combat hit source=91 victim={victim} owner=1 x=3 y=4 hp=4", 2)


def probe(ms, record):
    return event(ms, "- next.print J." + record)


DEATH = event(70000, "next next.death unit=citizen x=3 y=4 d=10 epoch=2 killer=2:spear:s now=move hit=5000")


class OrderTests(unittest.TestCase):
    def test_contact_during_intermediate_upgrade_points_to_original_build(self):
        events = [
            command(10, "build", 5, 62),
            event(31, "next next.print classic_lua tower.swap old=9 new=12 type=b_guard_tower_copper"),
            command(32, "repair", 6, 12),
            event(34, "next next.print classic_lua tower.swap old=12 new=14 type=b_guard_tower_bronze"),
            DEATH.replace("hit=5000", "hit=5000 id=6"),
        ]
        result = order_summary(events, 1, per_death=True, include_foundations=True)
        row, = result["foundations"]
        loss, = result["casualties"]
        self.assertEqual((row["id"], row["last_id"], row["deaths"]), (9, 14, 1))
        self.assertEqual((loss["site"]["id"], loss["foundation"]), (12, 9))
        plain, = order_summary(events, 1, per_death=True)["casualties"]
        self.assertNotIn("foundation", plain)

    def test_unfinished_tower_keeps_repairs_across_upgrades(self):
        events = [
            command(10, "build", 5, 62),
            command(30, "repair", 6, 12),
            event(31, "- next.print classic_lua tower.swap old=9 new=12 type=b_guard_tower_copper"),
            event(32, "next next.print classic_lua tower.swap old=12 new=14 type=b_guard_tower_bronze"),
            command(33, "move", 6, 17),
            event(33, "next next.print classic_lua builder.recall worker=6 kind=b_guard_tower_bronze at=4,5"),
            command(34, "repair", 7, 14),
            command(35, "repair", 8, 14, result="refused"),
            DEATH.replace("hit=5000", "hit=5000 id=5"),
            DEATH.replace("hit=5000", "hit=5000 id=7"),
            command(75000, "delete", 14, 0),
            event(75000, "cp building.lost unit=b_guard_tower_bronze id=14 x=4 y=5 built=0 hp=1"),
            command(76000, "build", 11, 62).replace("b=9 ", "b=18 "),
            event(77000, "cp building.lost unit=b_guard_tower_bronze id=18 x=4 y=5 built=1"),
        ]
        row, rebuilt = order_summary(events, 1, include_foundations=True)["foundations"]
        self.assertEqual((row["id"], row["upgrades"], row["last_id"]), (9, 2, 14))
        self.assertEqual((row["orders"], row["recalls"], row["last_ms"]), (3, 1, 34))
        self.assertEqual((row["deaths"], row["lost_ms"], row["delete_ms"]), (2, 75000, 75000))
        self.assertEqual((rebuilt["id"], rebuilt["built_at_loss"], rebuilt["orders"]), (18, 1, 1))

    def test_upgraded_loss_before_contact_ends_the_original_job(self):
        events = [command(10, "build", 5, 62),
                  event(12, "next next.print classic_lua tower.swap old=9 new=12 type=b_guard_tower_copper"),
                  event(20, "cp building.lost unit=b_guard_tower_copper id=12 x=4 y=5 built=1"),
                  DEATH.replace("hit=5000", "hit=5000 id=5")]
        row, = order_summary(events, 1, include_foundations=True)["foundations"]
        self.assertEqual((row["deaths"], row["lost_ms"]), (0, 20))
        events.insert(2, event(15, "next next.print classic_lua tower.swap old=12 new=9 type=b_guard_tower_bronze"))
        with self.assertRaises(ValueError):
            order_summary(events, 1, include_foundations=True)

    def test_foundation_report_tracks_one_site_across_retries_and_lost_workers(self):
        events = [
            command(10, "build", 5, 62), command(12, "repair", 6, 9, result="refused"),
            command(20, "move", 5, 14),
            event(20, "next next.print classic_lua builder.recall worker=5 kind=b_hospital at=4,5"),
            command(2000, "repair", 3, 9), command(66000, "move", 3, 12),
            DEATH.replace("hit=5000", "hit=5000 id=3").replace("spear:s", "b_guard_tower_bronze:t"),
            event(75000, "cp building.lost unit=b_hospital id=9 x=4 y=5 hp=1 built=0"),
            command(75000, "delete", 9, 0),
            command(76000, "build", 6, 60).replace("b=9 ", "b=18 "),
            event(77000, "cp building.lost unit=b_university id=18 x=4 y=5 built=1"),
        ]
        self.assertNotIn("foundations", order_summary(events, 1))
        a, b = order_summary(events, 1, include_foundations=True)["foundations"]
        self.assertEqual((a["id"], a["orders"], a["recalls"], a["last_ms"]), (9, 2, 1, 2000))
        self.assertEqual((a["hp_at_loss"], a["built_at_loss"], a["delete_ms"]), (1, 0, 75000))
        self.assertEqual((a["deaths"], a["tower_deaths"]), (1, 1))
        self.assertEqual((b["id"], b["orders"], b["deaths"], b["built_at_loss"]), (18, 1, 0, 1))
        self.assertNotIn("hp_at_loss", b)

    def test_foundations_only_count_accepted_receipts_and_identified_precontact_jobs(self):
        events = [
            command(1, "build", 4, 62, result="failed"),
            command(3, "build", 4, 62, n=3),
            command(4, "repair", 5, 9, n=2), command(5, "gather", 3, 19),
            command(6, "build", 3, 60).replace("b=9 ", "b=11 "),
            command(7, "gather", 3, 17),
            command(9, "repair", 7, 9), event(12, "cp building.lost unit=b_hospital id=9 x=4 y=5 built=1"),
            command(3000, "move", 4, 28),
            event(3000, "next next.print classic_lua builder.recall worker=4 kind=b_hospital at=4,5"),
            command(66000, "repair", 3, 11),
            DEATH.replace("hit=5000", "hit=5000 id=3"),
            DEATH.replace("hit=5000", "hit=5000 id=7"),
        ]
        a, b = order_summary(events, 1, include_foundations=True)["foundations"]
        self.assertEqual((a["orders"], a["start_ms"], a["deaths"], a["recalls"]), (3, 3, 0, 0))
        self.assertEqual((b["orders"], b["deaths"]), (2, 0))
        self.assertNotIn("built_at_loss", b)

    def test_previous_hits_do_not_turn_worker_deletion_into_combat(self):
        deaths = [DEATH + f" id={i}" for i in (1, 3, 5)]
        receipt = command(70000, "delete", 1, 0, 3).replace("ids=dd", "ids=78d1abc8")
        self.assertEqual(order_summary([*deaths, receipt], 1)["combat_deaths"], 0)
        self.assertEqual(order_summary([*deaths, receipt.replace("ok", "refused")], 1)["combat_deaths"], 3)

    def test_worker_history_includes_late_recall_labels_and_nonleading_members(self):
        lines = [
            command(10, "gather", 3, 42, result="failed"), command(12, "gather", 3, 43),
            event(15, "next next.members move ids=78d1abc8 units=1,3,5"),
            command(15, "move", 1, 8, n=3).replace("ids=dd", "ids=78d1abc8"),
            event(15, "next next.print classic_lua flee n=3"), hit(16, 3), hit(17, 5),
        ]
        self.assertNotIn("histories", order_summary(lines, 1))
        histories = order_summary(lines, 1, history_for=(3, 4))["histories"]
        self.assertEqual(set(histories), {3, 4})
        self.assertEqual(histories[4], dict(orders=[], hits=[]))
        self.assertEqual(histories[3]["hits"], [16])
        job, recall = histories[3]["orders"]
        self.assertEqual((job["action"], job["a"], recall["withdrawal"]), ("gather", 43, "danger_zone"))

    def test_crew_return_needs_the_exact_ordered_ids_and_destination(self):
        lines = [event(15, "next next.members move ids=78d1abc8 units=1,3,5"),
                 command(15, "move", 1, 8, n=3).replace("ids=dd", "ids=78d1abc8")]

        def move(body):
            log = [*lines, event(15, "next next.print classic_lua " + body)]
            return order_summary(log, 1, history_for=(3,))["histories"][3]["orders"][-1]

        self.assertEqual(move("fields.pull at=4,5 to=8,9 ids=1,3,5")["withdrawal"], "farm")

        def mine(ids):
            log = [*lines, event(15, "- next.print classic_lua mine.pull site=23 gun=45 tower=17 to=8,9 ids=" + ids)]
            return order_summary(log, 1, history_for=(3,))["histories"][3]["orders"][-1]

        self.assertEqual(mine("1,3,5")["withdrawal"], "mine")
        self.assertNotIn("withdrawal", mine("1,5,3"))
        self.assertEqual(move("cutters.pull to=8,9 n=3 ids=1,3,5")["withdrawal"], "wood")
        self.assertEqual(move("cutters.evade home=8,9 n=3 ids=1,3,5")["withdrawal"], "ship")
        self.assertNotIn("withdrawal", move("fields.pull to=8,9 ids=1,5,3"))
        self.assertNotIn("withdrawal", move("fields.pull to=8,6 ids=1,3,5"))
        self.assertNotIn("withdrawal", move("cutters.pull to=8,9 n=4 ids=1,3,5"))

    def test_orders_after_a_militia_pursuit(self):
        note = "next next.print classic_lua militia.pursuit selected=3 stopped=3 code=ok first=1 target=90 at=8,7 elapsed=10"
        lines = [
            command(10, "attack", 1, 90), command(10, "attack", 3, 91),
            event(20, "next next.members stop ids=78d1abc8 units=1,3,5"),
            command(20, "stop", 1, 0, n=3).replace("ids=dd", "ids=78d1abc8"),
            command(20, "stop", 7, 0).replace("p1 ", "p2 "), event(20, note),
            command(21, "gather", 1, 9, result="failed"), command(22, "gather", 1, 9),
            command(24, "gather", 1, 12), DEATH.replace("hit=5000", "hit=5000 id=3"),
            event(300020, "- deposit unit=1 res=2 amount=15"),
            event(300021, "- deposit unit=5 res=6 amount=12"),
        ]
        self.assertNotIn("pursuits", order_summary(lines, 1))
        result, = order_summary(lines, 1, include_pursuits=True)["pursuits"]
        self.assertEqual(result["first"], dict(worker=1, target=90, at=(8, 7), elapsed_ms=10))
        a, b, c = result["workers"]
        self.assertEqual([x["worker"] for x in (a, b, c)], [1, 3, 5])
        self.assertEqual((a["previous"]["a"], b["previous"]["a"], c["previous"]), (90, 91, None))
        self.assertEqual((a["gather_ms"], a["deposit_ms"], a["credited_5m"]), (22, 300020, 15))
        self.assertEqual((b["combat_death_ms"], b["until_ms"]), (70000, 70000))
        self.assertEqual((c["deposit_ms"], c["credited_5m"]), (300021, 0))

    def test_pursuit_receipts_and_partial_observations(self):
        note = "next next.print classic_lua militia.pursuit selected=1 stopped=1 code=ok"
        lines = [command(10, "stop", 7, 0), event(10, note), command(20, "stop", 7, 0), event(20, note),
                 command(21, "gather", 7, 2), command(22, "stop", 8, 0, n=2),
                 event(22, note.replace("=1", "=2")),
                 event(23, "next next.print classic_lua militia.pursuit selected=1 stopped=0 code=refused")]
        a, b, c, d = order_summary(lines, 1, include_pursuits=True)["pursuits"]
        self.assertEqual(a["workers"][0]["until_ms"], 20)
        self.assertIsNone(a["workers"][0]["gather_ms"])
        self.assertEqual(b["workers"][0]["gather_ms"], 21)
        self.assertIsNone(b["workers"][0]["credited_5m"])
        self.assertIsNone(c["workers"])
        self.assertEqual(d["workers"], [])
        with self.assertRaisesRegex(ValueError, "matching stop"):
            order_summary([command(9, "stop", 1, 0), event(10, note)], 1, include_pursuits=True)

    def test_fallback_needs_accepted_gather_but_no_deposit_trace(self):
        note = event(10, "next next.print classic_lua crew.fallback worker=2 kind=gold mine=307 tree=447 "
                         "crew=3 want=0 wood=52 wantwood=15 tail=build")
        rows = [command(10, "stop", 2, 0), command(10, "gather", 2, 447), note]
        report = order_summary(rows, 1, include_transfers=True)
        self.assertIsNone(report["mine_to_wood"])
        self.assertEqual(report["mine_fallbacks"], [dict(
            ms=10, worker=2, mine=307, tree=447, kind="gold", crew=3, want=0,
            wood=52, wantwood=15, tail="build", stopped=True, f=1, w=2, g=4, i=5)])
        self.assertFalse(order_summary(rows[1:], 1, include_transfers=True)["mine_fallbacks"][0]["stopped"])
        direct = order_summary(rows[:2] + [note.replace("crew.fallback", "crew.demand")], 1, include_transfers=True)
        self.assertEqual(direct["mine_wood_demand"], report["mine_fallbacks"])
        self.assertEqual((report["mine_wood_demand"], direct["mine_fallbacks"]), ([], []))
        with self.assertRaisesRegex(ValueError, "wood order without matching"):
            order_summary([command(10, "gather", 2, 448), note], 1, include_transfers=True)

    def test_mine_changes_require_repeated_deposits_and_same_update_stop(self):
        def load(ms, worker, kind):
            return event(ms, f"- deposit unit={worker} res={kind} amount=15")

        rows = [
            event(8, "next next.print classic_lua demand wanted=5/15/1/0/6"),
            command(10, "gather", 1, 307), load(11, 1, 3), load(12, 1, 5),
            command(14, "gather", 2, 307), command(16, "stop", 2, 0), command(16, "gather", 2, 447),
            command(16, "stop", 1, 0), command(17, "gather", 1, 447),
            event(18, "next next.print classic_lua demand wanted=5/15/1/6/6"),
            load(20, 1, 5), load(21, 2, 3),
        ]
        changes = lambda lines: order_summary(lines, 1, include_transfers=True)["mine_to_wood"]
        self.assertIsNone(changes(rows[:2]))
        self.assertEqual(changes(rows), [])
        rows.append(load(22, 2, 3))
        self.assertEqual(changes(rows), [dict(ms=16, worker=2, mine=307, tree=447, kind="gold",
                                              wanted=0, f=1, w=2, g=4, i=5)])
        self.assertEqual(changes(rows + [load(23, 1, 2)]), [])

    def test_target_trips_follow_individual_selections_through_a_retreat_and_a_job_change(self):
        rows = [
            command(10, "gather", 1, 308), command(10, "gather", 3, 308), command(10, "gather", 5, 307),
            command(11, "gather", 5, 308, result="refused"),
            command(12, "stop", 1, 0), command(12, "gather", 1, 447),
            event(15, "- next.print classic_lua militia run citizens=3"),
            event(15, "next next.members move ids=78d1abc8 units=1,3,5"),
            command(15, "move", 1, 42, 3).replace("ids=dd", "ids=78d1abc8"),
        ]
        report = order_summary(rows, 1, targets=[307, 308])
        self.assertEqual(report["unidentified_groups"], 0)
        a, b, c = report["target_trips"]
        self.assertEqual((a["worker"], a["reason"], a["after_stop"]["a"]), (1, "stop", 447))
        self.assertEqual((b["worker"], b["reason"], b["next"]["a"]), (3, "militia", 42))
        self.assertEqual((c["worker"], c["patch"], c["end"], c["reason"]), (5, 307, 15, "militia"))

    def test_resumed_and_dropped_plot_requests(self):
        rows = [
            command(15, "repair", 1, 99), event(15, "next next.print classic_lua build.resume b_farm"),
            command(21, "repair", 2, 99), event(21, "next next.print classic_lua build.drop b_farm reason=no_plot"),
        ]
        a, b = order_summary(rows, 1, targets=[99])["target_repairs"]
        self.assertEqual((a["build_start"], b["build_start"]), ("b_farm", None))

    def test_plot_repairs_link_adjacent_queue_records_and_displaced_jobs(self):
        start = "next next.print classic_lua build.start b_farm"
        rows = [
            command(10, "gather", 1, 308), command(15, "repair", 1, 99),
            event(15, start, 2), event(15, start),
            command(17, "move", 1, 44), event(17, "next next.print classic_lua flee n=1"),
            command(20, "repair", 2, 99, result="refused"), event(20, start),
            command(21, "repair", 3, 99), command(21, "repair", 3, 90), event(21, start),
            command(30, "repair", 4, 99), event(31, start),
        ]
        report = order_summary(rows, 1, targets=[99])
        self.assertEqual(report["target_trips"], [])
        a, b, c = report["target_repairs"]
        self.assertEqual((a["previous"]["a"], a["build_start"], a["reason"]), (308, "b_farm", "danger_zone"))
        self.assertEqual((b["previous"], b["build_start"], b["next"]["a"]), (None, None, 90))
        self.assertEqual((c["build_start"], c["reason"]), (None, "cutoff"))

    def test_target_trips_do_not_guess_unlogged_group_members_or_deaths(self):
        rows = [
            command(9, "gather", 2, 33), command(10, "gather", 3, 33),
            command(11, "move", 2, 42, 3), DEATH + " id=3",
        ]
        report = order_summary(rows, 1, targets=[33])
        self.assertEqual(report["unidentified_groups"], 1)
        self.assertEqual([t["reason"] for t in report["target_trips"]], ["cutoff", "death"])

    def test_reopened_jobs_stop_at_the_next_accepted_command(self):
        events = [
            command(10, "gather", 5, 77), event(10, "next next.print classic_lua food.return worker=5 id=77 pos=2,3"),
            command(10, "gather", 6, 301), event(10, "next next.print classic_lua tower.local worker=6 patch=301 kind=iron"),
            event(12, "- deposit unit=6 res=2 amount=10"), event(13, "- deposit unit=5 res=2 amount=15"),
            hit(15, 6), command(16, "stop", 6, 0, result="failed"), event(17, "- deposit unit=6 res=6 amount=20"),
            command(20, "move", 5, 10), event(20, "- next.print classic_lua flee n=1 zones=2"),
            hit(25, 5), event(25, "- deposit unit=5 res=2 amount=50"), DEATH.replace("hit=5000", "hit=5000 id=6"),
        ]
        farm, mine = order_summary(events, 1, include_returns=True)["returns"]
        self.assertEqual(farm, dict(start=10, end=20, worker=5, patch=77, resource="food",
                                    credited=15, loads=1, hits=0, reason="danger_zone"))
        self.assertEqual(mine, dict(start=10, end=70000, worker=6, patch=301, resource="iron",
                                    credited=20, loads=1, hits=1, reason="death"))
        self.assertNotIn("returns", order_summary(events, 1))

    def test_return_requires_receipt_and_keeps_missing_deposits_unknown(self):
        marker = event(15, "- next.print classic_lua food.return worker=8 id=52 pos=2,3")
        with self.assertRaisesRegex(ValueError, "matching gather"):
            order_summary([command(15, "gather", 8, 55), marker], 1, include_returns=True)
        events = [command(15, "gather", 8, 52), marker, hit(20, 8)]
        row, = order_summary(events, 1, include_returns=True)["returns"]
        self.assertEqual((row["end"], row["reason"], row["hits"], row["loads"], row["credited"]),
                         (20, "cutoff", 1, None, None))

    def test_repair_history_uses_the_original_id_and_only_earlier_hits(self):
        events = [
            command(10, "build", 5, 62),  # building class 62, foundation 9
            hit(1700, 9), command(1800, "repair", 4, 9, result="failed"),
            command(2000, "repair", 3, 9), hit(2000, 9), hit(3000, 9),
            command(4500, "repair", 2, 9), command(66000, "move", 3, 14),
            DEATH.replace("hit=5000", "hit=5000 id=3 doing=build own=0 tower=12 inc=7"),
            event(75000, "cp building.lost unit=b_hospital id=9 x=4 y=5 built=0"),
            event(76000, "cp building.lost unit=b_university id=11 x=4 y=5 built=1"),
        ]
        row, = order_summary(events, 1, per_death=True)["casualties"]
        self.assertEqual((row["inc"], row["doing"], row["own"], row["tower"]), (7, "build", 0, 12))
        self.assertEqual(row["before_death"]["action"], "move")
        self.assertEqual(row["site"], dict(id=9, prior_orders=1, previous_hit_age_ms=300,
                                           lost_ms=75000, unit="b_hospital", built_at_loss=0, x=4, y=5))

    def test_build_receipt_identifies_a_foundation_even_when_completion_is_unknown(self):
        events = [event(1, "cp building.lost unit=b_house id=9 x=8 y=9 built=1"),
                  command(10, "build", 3, 62), hit(11, 9), DEATH.replace("hit=5000", "hit=5000 id=3")]
        row, = order_summary(events, 1, per_death=True)["casualties"]
        self.assertEqual(row["site"], dict(id=9, prior_orders=0, previous_hit_age_ms=None))

    def test_normal_log_counts_each_accepted_repair_inside_the_window(self):
        report = order_summary([
            hit(0, 123), command(5, "repair", 2, 123), command(12345, "repair", 2, 123),
            command(9999, "repair", 3, 123, result="failed"), command(30000, "repair", 4, 123),
            hit(70000, 2), DEATH,
        ], 1)
        self.assertEqual(report["repairs_by_target"], {123: 2})
        self.assertEqual((report["workers_sent"], report["linked"]), (1, 1))
        self.assertEqual(report["died_after_repair_order"], 1)
        self.assertEqual(report["contact_within_minute"], 1)
        self.assertNotIn("mining", report)

    def test_ambiguous_tile_needs_victim_and_killer_evidence(self):
        lines = [hit(70000, 2), hit(70000, 3), DEATH]
        self.assertEqual(order_summary(lines, 1)["linked"], 0)
        self.assertEqual(order_summary(lines + [probe(70228, "death id=3 killer=0")], 1)["linked"], 0)
        self.assertEqual(order_summary(lines + [probe(70228, "death id=3 killer=91")], 1)["linked"], 1)
        self.assertEqual(order_summary(lines + [probe(70251, "death id=3 killer=91")], 1)["linked"], 0)

    def test_first_hit_and_last_order_can_be_different(self):
        lines = [
            probe(63000, "walk id=1 target=99"),
            probe(63000, "gather id=3 target=99 res=gold seen=5"),
            probe(63000, "cover id=3 target=99 guard=0,2,0 home=0,0,5 trip=1,1,6"),
            event(64000, "- deposit unit=3 cls=32 res=6 carried=15 amount=15"),
            probe(66000, "flee x=5 y=9 ids=6,3"), command(66000, "move", 6, 5, n=2),
            event(66500, "- deposit unit=3 cls=32 res=5 carried=15 amount=19"),
            hit(70000, 3), DEATH, probe(70228, "death id=3 killer=91"),
        ]
        result = order_summary(lines, 1)
        self.assertEqual(result["before_contact"], {"gold": 1})
        self.assertEqual(result["moving_after_flee"], 1)
        mining = result["mining"]
        self.assertEqual((mining["orders"], mining["fled_within_3s"], mining["credited"]), (1, 1, 0))
        self.assertEqual((mining["most_reserved"], mining["above_six"]), (7, 1))
        self.assertEqual(result["enemy_near_route"], mining)
        self.assertEqual(order_summary(lines, 1, capacity_patch=True)["mining"]["above_six"], 0)

    def test_ordinary_assignment_displaces_repair_and_unknown_credit_stays_unknown(self):
        lines = [hit(0, 123), command(5, "repair", 2, 123), command(6000, "gather", 2, 12),
                 probe(6000, "gather id=2 target=12 res=stone seen=1"), hit(70000, 2), DEATH]
        summary = order_summary(lines, 1)
        self.assertEqual(summary["died_after_repair_order"], 0)
        self.assertIsNone(summary["mining"]["without_delivery"])
        self.assertEqual(order_summary(lines + [event(12000, "- deposit unit=2 res=4 amount=19")], 1)
                         ["mining"]["credited"], 19)

    def test_returns_use_previous_departures_at_same_patch_and_exclude_first_load(self):
        lines = [
            probe(0, "gather id=1 target=10 res=gold seen=0 x=22 y=10"),
            probe(0, "cover id=1 target=10 base=10,10 guard=1,0,0 home=0,0,4 trip=0,0,2"),
            probe(1000, "flee ids=1"), command(1000, "move", 1, 5),
            probe(1000, "gather id=2 target=10 res=gold seen=0 x=22 y=10"),
            probe(1000, "cover id=2 target=10 base=10,10 guard=1,0,0 home=0,0,4 trip=0,0,2"),
            probe(2000, "gather id=3 target=20 res=iron seen=0 x=34 y=10"),
            probe(2000, "cover id=3 target=20 base=10,10 guard=0,2,0 home=1,0,8 trip=1,1,2"),
            probe(91000, "gather id=1 target=10 res=gold seen=3 x=22 y=10"),
            probe(91000, "cover id=1 target=10 base=10,10 guard=0,0,0 home=3,0,4 trip=1,2,3"),
            event(92000, "- deposit unit=1 res=5 amount=9"),
            event(94000, "- deposit unit=1 res=5 amount=15"),
            probe(95000, "gather id=4 target=10 res=gold seen=4 x=22 y=10"),
            probe(95000, "cover id=4 target=10 base=10,10 guard=0,0,0 home=-1,-1,-1 trip=-1,-1,-1"),
        ]
        self.assertNotIn("mine_sites", order_summary(lines, 1))
        rows = order_summary(lines, 1, per_mine=True)["mine_sites"]
        self.assertEqual(len(rows), 4)
        groups = {r["cover"]: r for r in rows}
        early = groups["route"]
        self.assertEqual((early["orders"], early["workers"], early["distance"]), (2, 2, "0_12"))
        self.assertEqual((early["returning"], early["open_orders"], early["route_threat"]), (False, 1, "none"))
        self.assertEqual((groups["site"]["distance"], groups["site"]["returning"]), ("13_24", False))
        self.assertEqual((groups["unknown"]["route_threat"], groups["unknown"]["returning"]), ("unknown", False))
        back = groups["exposed"]
        self.assertTrue(back["returning"])
        self.assertEqual((back["route_threat"], back["credited"], back["later_credited"]), ("seen", 24, 15))

    def test_death_after_flee_counts_once_for_the_most_recent_assignment(self):
        lines = [
            probe(0, "gather id=1 target=10 res=gold seen=0"),
            probe(2000, "gather id=1 target=20 res=iron seen=0 x=35 y=10"),
            probe(2000, "cover id=1 target=20 base=10,10 guard=1,0,0 home=1,0,6 trip=0,0,2"),
            probe(3000, "flee ids=1"), command(3000, "move", 1, 5),
            probe(62000, "death id=1 killer=9"),
            probe(63000, "gather id=2 target=30 res=stone seen=0"),
            probe(123001, "death id=2 killer=9"),
        ]
        first, second, third = order_summary(lines, 1, per_mine=True)["mine_sites"]
        self.assertIsNone(first["later_credited"])
        self.assertEqual(first["death_within_minute"], 0)
        self.assertEqual((second["cover"], second["distance"]), ("site", "25_plus"))
        self.assertEqual((second["died"], second["death_within_minute"]), (0, 1))
        self.assertEqual((third["died"], third["death_within_minute"]), (1, 0))

    def test_wood_uses_victim_tile_and_counts_only_matching_deliveries_before_a_new_job(self):
        lines = [
            probe(0, "run x=20 y=10 dest=40,20 raiders=7 citizens=3"),
            probe(29999, "gather id=1 target=88 res=wood x=40 y=20 seen=20"),
            probe(30000, "gather id=2 target=89 res=wood x=14 y=18 seen=2"),
            probe(30001, "gather id=3 target=90 res=wood x=20 y=10 seen=0"),
            event(31000, "- deposit unit=2 res=4 amount=30"),
            event(32000, "- deposit unit=2 res=3 amount=15"),
            probe(33000, "flee x=50 y=11 ids=2"), command(33000, "move", 2, 50),
            event(34000, "- deposit unit=2 res=3 amount=42"),
            probe(35000, "gather id=3 target=95 res=gold seen=1"),
            event(36000, "- deposit unit=3 res=3 amount=12"),
        ]
        result = order_summary(lines, 1)
        self.assertEqual(result["wood_near_withdrawal"],
                         dict(orders=1, fled=1, fled_within_3s=1, without_delivery=0, credited=15))
        self.assertEqual(result["wood"]["orders"], 3)
        self.assertEqual(result["wood"]["without_delivery"], 2)
        self.assertEqual(result["wood"]["credited"], 15)
        self.assertEqual(result["mining"]["credited"], 0)
        self.assertIsNone(order_summary(lines[:4], 1)["wood"]["credited"])

    def test_group_must_be_complete_and_accepted(self):
        group = probe(7, "flee x=5 y=9 ids=1,3")
        with self.assertRaisesRegex(ValueError, "incomplete"):
            order_summary([group], 1)
        with self.assertRaisesRegex(ValueError, "disagree"):
            order_summary([group, command(7, "move", 1, 5)], 1)
        ignored = command(7, "move", 1, 5, 2, result="refused")
        result = order_summary([group, ignored, hit(70000, 3), DEATH], 1)
        self.assertEqual(result["moving_after_flee"], 0)

    def test_direct_id_and_split_receipt_disambiguate_two_deaths_on_one_tile(self):
        events = [
            hit(0, 123), command(1, "repair", 3, 123), command(2, "attack", 4, 91),
            event(66000, "next next.members move ids=78d1abc8 units=1,3"),
            event(66000, "next next.members move ids=other units=4,7", seat=2),
            event(66000, "next next.members move ids=78d1abc8 units=5"),
            command(66000, "move", 1, 42, 3).replace("ids=dd", "ids=78d1abc8"),
            command(66001, "attack", 3, 93, result="refused"),
            hit(70000, 3), hit(70000, 4),
            DEATH.replace("hit=5000", "hit=5000 id=3"),
            DEATH.replace("hit=5000", "hit=5000 id=4").replace("now=move", "now=attack"),
        ]
        result = order_summary(events, 1, per_death=True)
        self.assertEqual(result["linked"], 2)
        self.assertEqual(result["died_after_repair_order"], 1)
        self.assertEqual(result["accepted_commands"], dict(
            identified=2, before_contact={"repair": 1, "attack": 1},
            before_death={"group_move": 1, "attack": 1}, moving_at_death={"group_move": 1}))
        worker = result["casualties"][0]
        self.assertEqual((worker["worker"], worker["contact_ms"]), (3, 65000))
        self.assertEqual(worker["before_death"], dict(action="move", ms=66000, n=3, a=42, b=9))

    def test_exploration_supersedes_an_old_gather_order_only_after_acceptance(self):
        death = DEATH + " id=3"
        for result, expected in (("ok", "explore"), ("refused", "gather")):
            with self.subTest(result=result):
                lines = [command(50, "gather", 3, 22), command(100, "explore", 3, 0, result=result),
                         command(200, "explore", 4, 0), command(68000, "move", 3, 15), death]
                orders = order_summary(lines, 1)["accepted_commands"]
                self.assertEqual(orders["before_contact"], {expected: 1})
                self.assertEqual(orders["before_death"], {"move": 1})

    def test_unknown_hit_time_does_not_hide_last_command_or_invent_a_first_hit(self):
        events = [command(200, "gather", 3, 22), command(70000, "stop", 3, 0),
                  DEATH.replace("hit=5000", "hit=-1 id=3")]
        result = order_summary(events, 1)
        self.assertEqual(result["accepted_commands"]["before_contact"], {})
        self.assertEqual(result["accepted_commands"]["before_death"], {"gather": 1})
        self.assertEqual(result["linked"], 0)
        self.assertNotIn("casualties", result)
        self.assertNotIn("accepted_commands", order_summary([DEATH], 1, per_death=True))

    def test_earlier_job_survives_repeated_recalls_before_contact(self):
        for action in ("repair", "move", "stop"):
            with self.subTest(action=action):
                row, = order_summary([
                    command(50, "repair", 3, 200),
                    command(55, action, 3, 201),
                    event(100, "- next.print classic_lua militia run citizens=1 soldiers=0 raiders=5"),
                    command(100, "move", 3, 42),
                    command(200, "move", 3, 30),
                    event(200, "next next.print classic_lua flee n=1 zones=3"),
                    command(220, "gather", 3, 300, result="refused"),
                    command(65000, "attack", 3, 101),
                    DEATH.replace("hit=5000", "hit=5000 id=3"),
                    event(75000, "cp building.lost unit=b_wall_bronze id=201 x=4 y=5 built=1"),
                ], 1, per_death=True)["casualties"]
                self.assertEqual(row["before_contact"]["withdrawal"], "danger_zone")
                self.assertEqual(row["before_recall"], dict(ms=55, action=action, a=201, b=9, n=1))
                self.assertIsNone(row["site"])
                if action == "repair":
                    self.assertEqual(row["site_before_recall"], dict(
                        id=201, prior_orders=0, previous_hit_age_ms=None, lost_ms=75000,
                        unit="b_wall_bronze", built_at_loss=1, x=4, y=5))
                else:
                    self.assertIsNone(row["site_before_recall"])
                self.assertEqual(row["before_death"]["action"], "attack")

    def test_split_militia_move_and_subsequent_danger_recall(self):
        result = order_summary([
            event(100, "- next.print classic_lua militia run citizens=3 soldiers=1 raiders=10"),
            event(100, "next next.members move ids=78d1abc8 units=1,3"),
            event(100, "next next.members move ids=78d1abc8 units=5"),
            command(100, "move", 1, 42, 3).replace("ids=dd", "ids=78d1abc8"),
            command(66000, "move", 3, 30),
            event(66000, "next next.print classic_lua flee n=1 zones=3"),
            DEATH.replace("hit=5000", "hit=5000 id=3"),
            DEATH.replace("hit=5000", "hit=5000 id=1").replace("now=move", "now=idle")
        ], 1, per_death=True)
        self.assertEqual(result["withdrawals"], dict(
            before_contact={"militia": 2}, before_death={"militia": 1, "danger_zone": 1},
            moving_at_death={"danger_zone": 1}))
        self.assertEqual(result["casualties"][0]["before_contact"]["withdrawal"], "militia")
        self.assertIsNone(result["casualties"][0]["before_recall"])
        self.assertEqual(result["casualties"][0]["before_death"]["withdrawal"], "danger_zone")

    def test_evacuations_preserve_the_eligible_count_and_link_only_the_last_move(self):
        lines = [
            event(10, "- next.print classic_lua militia.focus at=2,4 nearby=32 pulled=0"),
            event(10, "- next.print classic_lua militia run citizens=0 soldiers=3 raiders=8"),
            event(20, "- next.print classic_lua militia.focus at=2,4 nearby=30 pulled=2"),
            event(20, "- next.print classic_lua militia run citizens=2 soldiers=3 raiders=9"),
            event(20, "next next.members move ids=3f791ece units=3,8"),
            command(20, "move", 3, 47, 2).replace("ids=dd", "ids=3f791ece"),
            event(66000, "- next.print classic_lua militia run citizens=1 soldiers=0 raiders=20"),
            command(66000, "move", 3, 52),
            DEATH.replace("hit=5000", "hit=5000 id=3"),
        ]
        self.assertNotIn("evacuations", order_summary(lines, 1))
        report = order_summary(lines, 1, include_evacuations=True, per_death=True)
        safe, group, last = report["evacuations"]
        self.assertEqual((safe["nearby"], safe["pulled"], safe["result"]), (32, 0, None))
        self.assertEqual((group["nearby"], group["pulled"], group["x"], group["y"]), (30, 2, 47, 9))
        self.assertTrue(group["identified"])
        self.assertEqual(group["workers"], [3, 8])
        self.assertEqual(last["workers"], [3])
        self.assertEqual((group["before_contact"], group["before_death"]), (1, 0))
        self.assertIsNone(last["nearby"])
        self.assertEqual((last["before_contact"], last["before_death"]), (0, 1))
        death, = report["casualties"]
        self.assertEqual((death["before_contact"]["evacuation"], death["before_death"]["evacuation"]), (1, 2))

    def test_repeated_destinations_follow_workers_across_different_selections(self):
        def flee(t, worker, x):
            return [event(t, "- next.print classic_lua militia run citizens=1"),
                    command(t, "move", worker, x)]

        lines = [
            *flee(52000, 3, 47),
            command(55000, "move", 8, 48),
            event(55000, "next next.print classic_lua flee n=1 zones=1"),
            event(64000, "- next.print classic_lua militia run citizens=2"),
            event(64000, "next next.members move ids=3f791ece units=3,8"),
            command(64000, "move", 3, 47, 2).replace("ids=dd", "ids=3f791ece"),
            command(65500, "gather", 8, 20),
            *flee(66000, 8, 47),
            *flee(67000, 3, 49),
            DEATH.replace("hit=5000", "hit=5000 id=3"),
            *flee(78001, 8, 47),
        ]
        first, group, working, diverted, expired = order_summary(lines, 1, include_evacuations=True)["evacuations"]
        self.assertEqual((group["same_destination"], group["redirected"]), (1, 1))
        self.assertEqual((group["same_before_contact"], group["same_before_death"]), (1, 0))
        self.assertEqual((diverted["redirected"], diverted["before_death"], diverted["same_before_death"]), (1, 1, 0))
        for move in (first, working, expired):
            self.assertEqual((move["same_destination"], move["redirected"]), (0, 0))

    def test_evacuations_do_not_credit_unknown_members_or_unrelated_moves(self):
        lines = [
            event(10, "- next.print classic_lua militia.focus at=2,4 nearby=32 pulled=3"),
            event(10, "- next.print other"),
            event(10, "- next.print classic_lua militia run citizens=3"),
            command(10, "move", 3, 21, 3),
            event(12, "- next.print classic_lua militia run citizens=1"),
            command(12, "move", 3, 22, result="refused"),
            command(12, "move", 3, 23),
            DEATH.replace("hit=5000", "hit=5000 id=3"),
        ]
        report = order_summary(lines, 1, include_evacuations=True, per_death=True)
        group, refused = report["evacuations"]
        self.assertFalse(group["identified"])
        self.assertNotIn("workers", group)
        self.assertNotIn("workers", refused)
        self.assertNotIn("same_destination", group)
        self.assertNotIn("same_destination", refused)
        self.assertIsNone(group["nearby"])
        self.assertEqual((refused["result"], refused["x"]), ("refused", 22))
        self.assertEqual((group["before_contact"], refused["before_contact"]), (0, 0))
        self.assertNotIn("evacuation", report["casualties"][0]["before_contact"])

    def test_unidentified_militia_group_breaks_the_repeat_chain(self):
        lines = [
            event(100, "- next.print classic_lua militia run citizens=1"),
            command(100, "move", 3, 21),
            event(200, "- next.print classic_lua militia run citizens=5"),
            command(200, "move", 4, 8, 5),
            event(300, "- next.print classic_lua militia run citizens=1"),
            command(300, "move", 3, 21),
            command(350, "move", 90, 15, 4),
            event(400, "- next.print classic_lua militia run citizens=1"),
            command(400, "move", 3, 21),
            DEATH.replace("hit=5000", "hit=5000 id=3"),
        ]
        _, _, after_unknown, known = order_summary(lines, 1, include_evacuations=True)["evacuations"]
        self.assertEqual(after_unknown["same_destination"], 0)
        self.assertEqual((known["same_destination"], known["same_before_death"]), (1, 1))

    def test_turnback_needs_three_consecutive_withdrawals_to_alternating_tiles(self):
        def moves(first=1000, middle=13000, end=25000, y=9, gap=()):
            lines = [
                event(first, "- next.print classic_lua militia run citizens=1"),
                command(first, "move", 3, 21),
                *gap,
                command(middle, "move", 3, 42),
                event(middle, "- next.print classic_lua flee n=1 zones=1"),
                event(end, "- next.print classic_lua militia run citizens=1"),
                command(end, "move", 3, 21).replace("b=9", f"b={y}"),
            ]
            return order_summary(lines, 1, include_evacuations=True)["evacuations"][-1]

        self.assertEqual(moves()["turnbacks"], [
            dict(worker=3, first_ms=1000, first_reason="militia", via_ms=13000,
                 via_reason="danger_zone", via_x=42, via_y=9)
        ])
        for invalid in (moves(first=999), moves(end=25001), moves(y=10),
                        moves(gap=[command(4000, "gather", 3, 21)])):
            self.assertEqual(invalid["turnbacks"], [])

    def test_quick_recalls_include_survivors_and_check_hits_and_deliveries_by_worker(self):
        events = [
            command(100, "gather", 1, 7), command(100, "gather", 3, 8), hit(100, 3),
            command(101, "gather", 5, 9), command(200, "build", 5, 53),
            command(200, "move", 3, 6, result="refused"),
            event(300, "- deposit unit=1 res=3 amount=15"),
            event(301, "- deposit unit=3 res=3 amount=15", 2),
            event(3100, "next next.members move ids=78d1abc8 units=1,3,5"),
            command(3100, "move", 1, 42, 3).replace("ids=dd", "ids=78d1abc8"),
            event(3100, "next next.print classic_lua flee n=3 zones=2"),
            command(12099, "gather", 1, 7),
            event(15100, "- next.print classic_lua militia run citizens=1"),
            command(15100, "move", 1, 42),
        ]
        self.assertNotIn("interruptions", order_summary(events, 1))
        report = order_summary(events, 1, include_interruptions=True)
        rows = report["interruptions"]
        self.assertEqual(report["quick_recalls"], [
            dict(ms=3100, worker=1, reason="danger_zone", x=42, y=9, gather_ms=100,
                 target=7, recent_hit=False, no_delivery=False),
            dict(ms=3100, worker=3, reason="danger_zone", x=42, y=9, gather_ms=100,
                 target=8, recent_hit=True, no_delivery=True),
        ])
        self.assertEqual(rows["danger_zone"], dict(workers=3, identified=3, unidentified=0, repeat=0,
                                                   quick_recall=2, recent_hit=1, no_delivery=1))
        self.assertEqual(rows["militia"], dict(workers=1, identified=1, unidentified=0, repeat=1,
                                               quick_recall=0, recent_hit=0, no_delivery=0))

    def test_old_groups_do_not_manufacture_repeats_or_missing_deliveries(self):
        events = [
            command(100, "gather", 1, 8),
            event(200, "- next.print classic_lua militia run citizens=4"),
            command(200, "move", 1, 42, 4),
            command(300, "move", 1, 42, 3),
            event(300, "next next.print classic_lua flee n=3 zones=1"),
            command(400, "move", 1, 42),
            event(400, "next next.print classic_lua flee n=1 zones=1"),
        ]
        report = order_summary(events, 1, include_interruptions=True)
        rows = report["interruptions"]
        self.assertIsNone(report["quick_recalls"][0]["no_delivery"])
        self.assertEqual(rows["militia"]["unidentified"], 4)
        self.assertEqual(rows["militia"]["identified"], 0)
        self.assertEqual(rows["danger_zone"], dict(workers=1, identified=1, unidentified=3, repeat=0,
                                                   quick_recall=1, recent_hit=0, no_delivery=None))

    def test_only_the_adjacent_accepted_move_of_the_right_size_counts(self):
        run = event(2, "- next.print classic_lua militia run citizens=1")
        recall = event(2, "next next.print classic_lua tower.recall gather=0 build=1 other=0")
        move = command(2, "move", 3, 10)
        death = DEATH.replace("hit=5000", "hit=5000 id=3")
        result = order_summary([move, recall, death], 1)
        self.assertEqual(result["withdrawals"]["before_death"], {"enemy_tower": 1})
        for events in ([run.replace("p1", "p2"), move], [run.replace("=1", "=2"), move],
                       [run, command(2, "attack", 4, 42), move], [run, move.replace(" 2 ", " 3 ")],
                       [run, move.replace("result=ok", "result=failed"), move], [run, move, move],
                       [move, recall.replace("build=1", "build=2")], [move, recall.replace(" other=0", "")],
                       [move, recall.replace(" 2 ", " 3 ")], [move, command(2, "gather", 5, 9), recall]):
            with self.subTest(events=events):
                result = order_summary([*events, death], 1, per_death=True)
                self.assertEqual(result["withdrawals"]["before_death"], {})
                self.assertNotIn("withdrawal", result["casualties"][0]["before_death"])

    def test_corrupt_or_interrupted_receipt_never_assigns_partial_group(self):
        group = event(7, "next next.members move ids=78d1abc8 units=1,3,5")
        order = command(7, "move", 1, 42, 3).replace("ids=dd", "ids=78d1abc8")
        for trace in ([group], [group.replace("1,3,5", "1,5,3"), order],
                      [group, order.replace("n=3", "n=4")], [group, order.replace("first=1", "first=3")],
                      [group, order.replace(" 7 ", " 8 ")], [group, order.replace("move", "attack")],
                      [group, order.replace("result=ok", "result=refused")]):
            with self.subTest(trace=trace), self.assertRaisesRegex(ValueError, "incomplete|disagrees"):
                order_summary(trace, 1)

    def test_garrison_removal_does_not_implicate_a_prior_order(self):
        death = DEATH.replace("x=3 y=4 d=10", "x=-10000 y=-10000 d=14200").replace("hit=5000", "hit=5000 id=3")
        result = order_summary([command(100, "move", 3, 9), command(69000, "garrison", 3, 5), death], 1)
        self.assertEqual(result["combat_deaths"], 0)
        self.assertNotIn("accepted_commands", result)


if __name__ == "__main__":
    unittest.main()
