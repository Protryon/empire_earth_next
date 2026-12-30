"""Compare the recorded plan with worker activity without carrying stale field counts forward."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import supply


def sample(ms):
    return (f"EE-GAME {ms} p2 sample epoch=3 citizens=96 boats=2 army=3 gather=6/77/0/6/5 "
            "stock=8/2384/84/9/12 got=35/139/0/3/0")


def decision(ms, body):
    return f"EE-AI {ms} p2 next next.print classic_lua {body} | f=8 w=2384"


class SupplyTests(unittest.TestCase):
    def test_guards_use_the_range_of_each_completed_armed_tower(self):
        mine = "supply.mines kind=iron want=12 assigned=8 limit=6 from=10,12 sites=23:10,20:6:full/24:11,21:2:open"
        cover = ("supply.guards class=tower price=148 stone=44 queued=1 count=5 part=1/1 "
                 "towers=6:10,25:500:armed/7:7,16:500:armed/8:10,21:600:pending/9:11,20:500:idle/10:12,20:125:armed")
        lines = [decision(30000, mine), decision(30000, cover)]
        a, b = supply.guarded_mines(supply.records(lines, 2))
        self.assertEqual((a["armed"], a["unfinished"], a["cover"], a["planned"]), (3, 1, 2, 1))
        self.assertEqual((a["nearest"], a["distance_sq"], a["range"]), (10, 4, 125))
        self.assertEqual((b["cover"], b["planned"]), (1, 1))
        self.assertEqual((b["price"], b["stone"], b["queued"]), (148, 44, 1))

    def test_missing_guard_trace_is_distinct_from_an_empty_tower_list(self):
        mine = "supply.mines kind=gold want=6 assigned=2 limit=6 from=10,12 sites=19:10,20:2:open"
        empty = "supply.guards class=tower price=175 stone=255 queued=0 count=0 part=1/1 towers=-"
        lines = [decision(10, mine), decision(10, empty), decision(11, mine),
                 decision(11, empty).replace("p2 ", "p1 ")]
        empty_row, old = supply.guarded_mines(supply.records(lines, 2))
        self.assertEqual(empty_row["cover"], 0)
        self.assertEqual(list(empty_row), list(old))
        self.assertIsNone(old["cover"])
        self.assertIsNone(old["price"])
        self.assertEqual(len(list(supply.mines(supply.records(lines, 2)))), 2)
        for bad in [empty.replace("count=0", "count=1"), empty.replace("towers=-", "towers=1:2,3:500:unknown"),
                    empty.replace("price=175 ", ""), empty.replace("count=0 ", ""), empty.replace("stone=255", "stone=")]:
            with self.assertRaises(ValueError):
                list(supply.guarded_mines(supply.records([decision(10, mine), decision(10, bad)], 2)))

    def test_guard_list_must_be_complete(self):
        mine = "supply.mines kind=stone want=6 assigned=1 limit=6 from=1,1 sites=75:80,65:1:open"
        head = "supply.guards class=tower price=175 stone=244 queued=0 count=2 "
        a = head + "part=1/2 towers=1:82,65:500:armed"
        b = head + "part=2/2 towers=2:80,60:600:pending"
        def read(*rows):
            return list(supply.guarded_mines(supply.records([decision(20, v) for v in (mine, *rows)], 2)))
        self.assertEqual(read(a, b)[0]["cover"], 1)
        self.assertEqual(read(a, b)[0]["planned"], 1)
        for rows in [(a,), (b,), (a, a), (a, b[:-1]), (a, b.replace("244", "208")), (a, b.replace("2:80", "1:80"))]:
            with self.assertRaises(ValueError):
                read(*rows)

    def test_training_is_a_separate_decision_in_the_same_interval_only(self):
        hiring = ("labor.train sites=3 free=2 food=122 price=50 room=9 enabled=0 "
                  "training=1 pending=5 due=3 paid=1 alert=1 why=reserve_food")
        events = [sample(60000), decision(60519, hiring), decision(60519, "labor.jobs land_target=124"),
                  decision(60520, hiring.replace("paid=1", "paid=2")).replace("p2", "p1"),
                  sample(90000), sample(120000), decision(120010, "labor.train sites=2")]
        first, second, partial = supply.timeline(supply.records(events, 2))
        self.assertEqual((first["train_ms"], first["jobs_land_target"], first["stock_food"]), (60519, 124, 8))
        self.assertEqual([first["train_" + k] for k in supply.TRAIN], [3, 2, 122, 50, 9, 0, 1, 5, 3, 1, 1])
        self.assertEqual(first["train_why"], "reserve_food")
        self.assertNotIn("train_ms", second)
        self.assertEqual(partial["train_sites"], 2)
        self.assertNotIn("train_paid", partial)
        self.assertNotIn("train_why", partial)
        self.assertFalse(first.keys() - set(supply.TIMELINE))

    def test_jobs_are_distinct_from_active_gatherers_and_requested_assignments(self):
        jobs = "labor.jobs patches=28 fields=32 hunt=2 wood=60 boats=2 spare=12 ceiling=200 land_target=134"
        lines = [sample(60000), decision(60011, jobs), decision(60112, "demand wanted=6/15/0/6/0 of=97"),
                 sample(90000), decision(90001, jobs.replace("wood=60", "wood=15")).replace("p2", "p1")]
        first, second = supply.timeline(supply.records(lines, 2))
        self.assertEqual((first["gather_wood"], first["want_wood"], first["jobs_wood"]), (77, 15, 60))
        self.assertEqual((first["jobs_ms"], first["jobs_land_target"]), (60011, 134))
        self.assertNotIn("jobs_land_target", second)
        self.assertFalse(set(first) - set(supply.TIMELINE))

    def test_count_only_vacancies_on_open_mines_in_complete_reports(self):
        lines = [sample(60000),
                 decision(60100, "supply.mines kind=iron limit=6 omitted=0 sites=1:12,11:3:open/2:1,2:0:enemy/"
                                 "3:12,21:6:full/4:15,11:0:unguarded/5:13,0:1:open"),
                 decision(60101, "supply.mines kind=gold limit=6 omitted=0 sites="),
                 decision(60102, "supply.mines kind=stone limit=6 omitted=0 sites=22:21,24:2:open"),
                 sample(90000), decision(90100, "supply.mines kind=gold limit=6 omitted=1 sites=7:1,2:0:open"),
                 sample(120000), decision(120005, "supply.mines kind=gold sites=7:1,2:0:open")]
        first, partial, legacy = supply.timeline(supply.records(lines, 2))
        self.assertEqual((first["iron_ms"], first["iron_open"], first["gold_open"]), (60100, 8, 0))
        self.assertEqual((first["stone_ms"], first["stone_open"]), (60102, 4))
        self.assertFalse(set(first) - set(supply.TIMELINE))
        self.assertNotIn("iron_open", partial)
        self.assertEqual(partial["gold_omitted"], 1)
        self.assertIsNone(partial["gold_open"])
        self.assertIsNone(legacy["gold_open"])

    def test_deliveries_require_an_accepted_build_and_matching_planting(self):
        def site(ms, x, store, result="ok", delay=400):
            return [decision(ms, f"granary.site x={x} y=25 plots=8"),
                    f"EE-AI {ms} p2 next next.cmd build n=1 a=52 b={store} result={result}",
                    f"EE-GAME {ms + delay} p2 granary x={x} y=25 planted=7"]

        def deposit(ms, worker=12, store=23, res=2):
            return f"EE-AI {ms} p2 - deposit unit={worker} store={store} res={res} amount=15 carried=20"

        lines = [*site(200, 1, 21, "refused"), *site(1000, 2, 22, delay=1001),
                 *site(2200, 3, 23), *site(3000, 4, 24), "EE-GAME 3500 p2 granary x=3 y=25 planted=0",
                 deposit(4000, store=21), deposit(5000, res=3), deposit(6000).replace("p2 ", "p1 "),
                 deposit(6100), deposit(302200), deposit(302201, worker=13), sample(400000)]
        a, b = supply.stores(lines, 2)
        self.assertEqual(a, dict(ms=2200, store=23, x=3, y=25, planted=7, through_ms=400000,
                                 first_ms=6100, carriers=2, deliveries=3, food=45, food_5m=30))
        self.assertEqual((b["store"], b["deliveries"], b["food_5m"]), (24, 0, 0))
        a, b = supply.stores(lines, 2, stop=6100)
        self.assertEqual((a["deliveries"], a["food_5m"]), (1, None))
        untraced, = supply.stores(lines, 2, start=3000, stop=3500)
        self.assertIsNone(untraced["food"])

    def test_separate_new_plantings_from_old_unfinished_fields_and_missed_checks(self):
        def census(ms, n):
            return decision(ms, f"supply.fields unfinished={n} open=0 hit=0 unsafe={n}")

        def plant(ms, n=8):
            return f"EE-GAME {ms} p2 granary x=69 y=54 planted={n}"

        events = supply.records([
            census(3000610, 0), plant(3007534), plant(3020000, 0), census(3030234, 8),
            plant(3035000), census(3060400, 8),  # Old fields outstanding
            census(3090200, 0), plant(3100000), census(3150000, 8),  # Missing check
            census(3180000, 0), plant(3180500), plant(3190000), census(3210000, 16),
            census(3240000, 0), plant(3250000), census(3270000, 7),  # One finished or lost
        ], 2)
        self.assertEqual(list(supply.granaries(events)), [
            dict(ms=3007534, x=69, y=54, planted=8, before_ms=3000610, check_ms=3030234,
                 open=0, recent=0, enemy=8)])

    def test_vacancy_decision_is_separate_from_the_end_of_step_census(self):
        line = "supply.plots vacant=2 partial=1 omitted=3 sites=27:56,29:enemy/29:57,31:recent/31:50,27:free"
        lines = [decision(49000, line), sample(60000), decision(62000, line),
                 decision(62000, line).replace("p2 ", "p1 "), decision(62001, line)]
        events = list(supply.records(lines, 2, 60000, 62000))
        rows = list(supply.plots(events))
        self.assertEqual([r["status"] for r in rows], ["enemy", "recent", "free"])
        self.assertEqual(rows[0], dict(ms=62000, plot=27, x=56, y=29, status="enemy", vacant=2,
                                       partial=1, omitted=3))
        self.assertEqual(list(supply.timeline(events)), list(supply.timeline(events[:1])))

    def test_old_log(self):
        rows = list(supply.timeline(supply.records([
            sample(4800004), "EE-GAME 4800004 p2 fields granaries=4 built=9 staffed=4 unfinished=5",
            decision(4802329, "demand wanted=6/15/0/6/0 of=97 vacant=0"), sample(4830004)
        ], 2)))
        self.assertEqual(len(rows), 2)
        first, second = rows
        self.assertEqual([first[k] for k in ("sample_ms", "demand_ms", "gather_wood", "want_wood",
                                             "unallocated", "vacant", "unfinished")],
                         [4800004, 4802329, 77, 15, 70, 0, 5])
        self.assertNotIn("check_free", first)
        self.assertNotIn("vacant", second)
        self.assertNotIn("built", second)

    def test_cutoff_and_player_apply_to_observations_inside_the_same_period(self):
        obs = decision(60100, "supply.fields staffed=4 free=1 recent=2 enemy=3 unfinished=5 open=1 hit=0 unsafe=4 spare=70")
        lines = [sample(60001), obs, obs.replace("p2", "p1").replace("free=1", "free=2"),
                 decision(60101, "demand wanted=6/15/0/6/0 of=97 vacant=1")]
        row, = supply.timeline(supply.records(lines, 2, 60001, 60100))
        self.assertEqual((row["check_ms"], row["check_free"], row["check_unsafe"]), (60100, 1, 4))
        self.assertNotIn("vacant", row)
        self.assertFalse(set(row) - set(supply.TIMELINE))

    def test_pressure_uses_live_land_workforce_and_keeps_observation_counts(self):
        first, = supply.timeline(supply.records([sample(30000)], 2))
        short = dict(first, stock_food=49, stock_wood=300, gather_wood=20, gather_food=10,
                     gather_gold=0, gather_iron=0, stock_gold=200, stock_iron=199)
        observed = dict(short, built=9, staffed=4, unfinished=5, unallocated=70, gather_food=5)
        rows = [short, observed, dict(short, epoch=1), dict(short, epoch=14), dict(short, citizens=2),
                dict(short, stock_food=150), dict(short, gather_food=11), dict(short, stock_wood=299)]
        self.assertEqual(supply.pressure(rows), dict(
            supply_samples=5, food_under_50=4, no_food_jobs=0, gold_gap=0, iron_gap=5, wood_heavy=2,
            four_to_one=1, wood_heavy_fields=1, empty_fields=1, waiting_fields=1, wood_heavy_plans=1, spare_ten=1))
        for key in ("empty_fields", "waiting_fields", "spare_ten"):
            self.assertIsNone(supply.pressure([short])[key])

    def test_warning_may_coexist_with_current_miners(self):
        header = "supply.mines kind=gold want=12 assigned=4 limit=6 from=79,69 sites="
        lines = [decision(60000, header), decision(90000, header + "222:76,64:1:warning/223:59,46:6:full")]
        first, second = supply.mines(supply.records(lines, 2))
        self.assertEqual(first, dict(ms=90000, kind="gold", patch=222, x=76, y=64, workers=1,
                                     limit=6, status="warning", origin="79,69", wanted=12, assigned=4, omitted=0, orders=7))
        self.assertEqual((second["patch"], second["status"]), (223, "full"))

    def test_truncated_site_list_and_granary_gate(self):
        lines = [sample(60000), decision(60010, "demand wanted=6/15/0/6/0 of=97 vacant=0 granary=unfinished"),
                 decision(60100, "supply.mines kind=iron want=0 assigned=6 limit=6 from=52,27 omitted=3 sites=301:61,28:5:open")]
        row, = supply.timeline(supply.records(lines, 2))
        self.assertEqual(row["granary"], "unfinished")
        patch, = supply.mines(supply.records(lines, 2))
        self.assertEqual((patch["patch"], patch["omitted"], patch["wanted"], patch["assigned"]), (301, 3, 0, 6))
        self.assertIsNone(patch["orders"])

    def test_orders_include_omitted_patches_and_distinguish_zero(self):
        header = "supply.mines kind=iron want=18 assigned=30 limit=6 from=60,23 "
        lines = [decision(60010, header + "orders=10 omitted=2 sites=316:57,17:6:full"),
                 decision(90010, header + "orders=0 omitted=2 sites=316:57,17:0:open")]
        busy, idle = supply.mines(supply.records(lines, 2))
        self.assertEqual((busy["assigned"], busy["orders"], busy["workers"]), (30, 10, 6))
        self.assertEqual(idle["orders"], 0)


if __name__ == "__main__":
    unittest.main()
