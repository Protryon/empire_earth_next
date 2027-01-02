"""Verify the pairing and perspective of the territory CSVs."""
import csv
import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import territory_rows as report


class BalanceTests(unittest.TestCase):
    rows = [(500, dict(stock="20/50/10/3/1", value="350")), (1000, dict(stock="0/0/0/0/0", value="70"))]

    def test_only_matching_cutoff(self):
        self.assertEqual(report.balances_at(self.rows, 500),
                         dict(stock_food=20, stock_wood=50, stock_stone=10, stock_gold=3, stock_iron=1,
                              value=350, economy=434))

    def test_missing_or_duplicate(self):
        for rows in (self.rows[1:], self.rows * 2):
            with self.assertRaisesRegex(ValueError, "balance sample"):
                report.balances_at(rows, 500)


class DeliveryTests(unittest.TestCase):
    lines = [
        "EE-AI 200 p1 - deposit unit=8 res=2 carried=15 amount=15",
        "EE-AI 250 p1 next next.cmd cancel n=1 a=1074 b=0 result=ok",
        "EE-AI 310 p2 - deposit unit=9 res=5 carried=15 amount=19",
        "EE-AI 500 p1 - deposit unit=8 res=3 carried=15 amount=15",
        "EE-GAME 500 p1 sample got=65/15/0/0/0",
        "EE-AI 500 p1 - deposit unit=10 res=4 carried=15 amount=15",
        "EE-AI 500 p2 - deposit unit=12 res=6 carried=15 amount=22",
        "EE-GAME 500 p2 sample got=0/0/0/19/22",
        "EE-AI 501 p2 - deposit unit=9 res=5 carried=15 amount=19",
    ]
    values = dict(gathered=80, enemy_gathered=41, net_advantage=34, military_exchange=-5, result="cap")

    def test_recent_window_uses_actual_deposits_and_same_seat_cutoff(self):
        lines = [
            "EE-AI 500 p1 - deposit unit=12 res=6 carried=15 amount=18",
            "EE-AI 500 p2 cp unit.death unit=soldier x=1",
            "EE-AI 501 p1 - deposit unit=12 res=6 carried=15 amount=19",
            "EE-AI 501 p2 next next.death unit=citizen x=1",
            "EE-AI 1000 p1 cp unit.death unit=priest x=1",
            "EE-AI 1000 p2 cp unit.death unit=pathpoint x=1",
            "EE-AI 555000 p2 - deposit unit=42 res=2 carried=20 amount=23",
            "EE-AI 600500 p1 cp unit.death unit=soldier x=1",
            "EE-GAME 600500 p1 sample got=0/0/0/0/37",
            "EE-AI 600500 p1 cp unit.death unit=soldier x=1",
            "EE-AI 600500 p1 - deposit unit=12 res=6 carried=15 amount=18",
            "EE-AI 600500 p2 cp unit.death unit=soldier x=1",
            "EE-AI 600500 p2 cp unit.death unit=soldier x=1",
            "EE-GAME 600500 p2 sample got=23/0/0/0/0",
        ]
        values = dict(gathered=24, enemy_gathered=37, net_advantage=0)
        prices = dict(soldier=60, citizen=50, priest=175)
        row = report.deliveries(lines, 2, 600500, values, recent_prices=prices)
        self.assertEqual((row["deposited"], row["enemy_deposited"]), (23, 37))
        self.assertEqual((row["recent_deposited"], row["recent_enemy_deposited"]), (23, 19))
        self.assertEqual((row["recent_military_cost"], row["recent_enemy_military_cost"]), (120, 60))

        # The game clock can be old even when the log starts moments ago.
        row = report.deliveries(lines, 2, 600500, values, recent_prices=prices, start_ms=501)
        self.assertIsNone(row["recent_military_cost"])
        self.assertIsNone(row["recent_enemy_deposited"])
        self.assertEqual(row["enemy_deposited"], 37)

    def test_incomplete_ten_minutes_is_missing(self):
        row = report.deliveries(self.lines, 1, 500, self.values, recent_prices={})
        self.assertIsNone(row["recent_deposited"])
        self.assertIsNone(row["recent_enemy_military_cost"])

    def test_bonus_and_refund_at_each_players_cutoff(self):
        row = report.deliveries(self.lines, 1, 500, self.values)
        self.assertEqual((row["deposited_food"], row["deposited_wood"], row["deposited_stone"]), (15, 15, 0))
        self.assertEqual((row["enemy_deposited_gold"], row["enemy_deposited_iron"]), (19, 22))
        self.assertEqual((row["deposited"], row["other_income"], row["deposit_net_advantage"]), (30, 50, -16))

    def test_second_seat(self):
        row = report.deliveries(self.lines, 2, 500, report.orient(self.values, 2))
        self.assertEqual((row["deposited"], row["enemy_other_income"], row["deposit_net_advantage"]), (41, 50, 16))

    def test_no_deliveries_with_tracing(self):
        lines = ["EE-AI 5 p1 cp start exp=,deposits,spending,"] + [s for s in self.lines if "p1 - deposit" not in s]
        row = report.deliveries(lines, 1, 500, self.values)
        self.assertEqual(row["deposited"], 0)
        self.assertEqual(row["other_income"], 80)
        with self.assertRaisesRegex(ValueError, "missing deposit trace"):
            report.deliveries(lines[1:], 1, 500, self.values)

    def test_mismatched_traces(self):
        with self.assertRaisesRegex(ValueError, "missing end sample"):
            report.deliveries(self.lines[:-2], 1, 500, self.values)
        with self.assertRaisesRegex(ValueError, "exceed"):
            report.deliveries(self.lines, 1, 500, dict(self.values, enemy_gold=15))
        with self.assertRaisesRegex(ValueError, "invalid deposit"):
            report.deliveries(["EE-AI 1 p1 - deposit unit=1 res=1 amount=2"] + self.lines, 1, 500, self.values)


class TerritoryRowTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.folder = Path(tmp.name)
        for ms in (100, 500):
            resume = self.folder / f"resume-{ms}"
            resume.mkdir()
            (resume / "verified.json").write_text(json.dumps({"at_ms": ms}))
        config = dict(source=str(self.folder), checkpoint={"at_ms": 500}, candidate_seat=1)
        (self.folder / "config.json").write_text(json.dumps(config))
        log = ("EE-GAME 0 p0 start seed=4\n"
               "EE-GAME 500 p1 sample citizens=8 boats=2 army=3 got=9/0/0/0/0\n"
               "EE-GAME 30000 p1 sample citizens=7 boats=2 army=4 got=0/5/2/0/0\n")
        for folder in (self.folder / "resume-500", self.folder):
            (folder / "game.log").write_text(log)
        self.write()

    def write(self, **changes):
        record = dict.fromkeys(report.COLUMNS, "")
        record.update(seed=4, policy="control", first_sample_ms=500, last_sample_ms=30000, workers=5,
                      army=4, land_combat_deaths=0, result="cap")
        with (self.folder / "positions.csv").open("w", newline="") as stream:
            w = csv.DictWriter(stream, fieldnames=list(record))
            w.writeheader()
            w.writerows([record, dict(record, policy="candidate", **changes)])

    def test_fishing_orders_count_the_queue_increase_and_ship_kills(self):
        lines = [
            "EE-AI 1 p2 next next.print classic_lua explore.request s03_copper_frigate",
            "EE-AI 3 p1 next next.cmd train n=2 a=3041 b=2 result=ok",
            "EE-AI 4 p2 next next.cmd train n=1 a=3041 b=1 result=refused",
            "EE-AI 5 p2 next next.cmd train n=2 a=4005 b=4 result=ok",
            "EE-AI 6 p2 next next.cmd train n=1 a=3040 b=3 result=ok",
            "EE-AI 7 p2 next next.death unit=boat killer=1:b_guard_tower_copper:t",
            "EE-AI 8 p2 next next.death unit=boat killer=1:s03_copper_battleship_galley:n",
            "EE-AI 9 p2 next next.death unit=boat x=-10000 y=-10000 killer=1:s03_copper_frigate:n",
            "EE-AI 10 p2 next next.death unit=boat killer=-1:-:-",
            "EE-AI 11 p2 next next.death unit=boat killer=1:s03_copper_frigate:n",
        ]
        r = report.fisheries.summary(lines, 2, 10)
        self.assertEqual((r["boats_ordered"], r["warships_ordered"], r["first_warship_ms"]), (2, 1, 6))
        self.assertEqual((r["sunk_by_ship"], r["first_sunk_ms"], r["last_sunk_ms"]), (1, 8, 8))
        self.assertIsNone(r["fishing_food"])
        self.assertEqual(report.fisheries.summary(lines, 2, 11, start=7)["warships_ordered"], 0)

    def test_short_returns_to_fishing_and_actual_delivery(self):
        flee = "p3 next next.print classic_lua sea.withdraw boat=11"
        fish = "p3 next next.cmd gather n=1 a=283 first=11 result=ok"
        lines = [
            f"EE-AI 1000 {flee}",
            f"EE-AI 1100 {fish.replace('ok', 'refused')}",
            f"EE-AI 16000 {fish}",
            "EE-AI 17000 p3 - next.print classic_lua sea.withdraw boat=11",
            f"EE-AI 18000 {fish}",
            "EE-AI 19000 p3 - deposit unit=11 cls=109 res=2 carried=20 amount=23",
            "EE-AI 20000 p3 - deposit unit=14 cls=32 res=2 carried=15 amount=15",
            f"EE-AI 21000 {flee}",
            f"EE-AI 36001 {fish}",
        ]
        r = report.fisheries.summary(lines, 3)
        self.assertEqual((r["boats_moved"], r["boat_withdrawals"]), (1, 3))
        self.assertEqual((r["sent_back_15s"], r["moved_again_15s"], r["fishing_food"]), (2, 1, 23))
        lines.append("EE-AI 37000 p3 - deposit unit=34 res=2 carried=15 amount=15")
        self.assertIsNone(report.fisheries.summary(lines, 3)["fishing_food"])

    def test_price_losses_by_deliveries_from_logged_launches(self):
        lines = [
            "EE-AI 1 p2 - next.print classic_lua vessel.created id=7 name=s02_fishing_boat_stone",
            "EE-AI 2 p2 - next.print classic_lua vessel.created id=8 name=s02_fishing_boat_stone",
            "EE-AI 3 p2 - deposit unit=7 cls=108 res=2 amount=15",
            "EE-AI 4 p1 - deposit unit=8 cls=108 res=2 amount=20",
            "EE-AI 5 p2 - deposit unit=7 cls=109 res=2 amount=25",
            "EE-AI 6 p2 next next.death unit=boat id=9",
            "EE-AI 7 p2 next next.death unit=boat id=7",
            "EE-AI 8 p2 next next.death unit=boat id=8",
        ]
        def read(*args, **kwargs):
            r = report.fisheries.summary(*args, **kwargs)
            return r["boats_lost_since_launch"], r["lost_without_delivery"], r["median_food_before_loss"]
        self.assertEqual(read(lines, 2), (2, 1, 20))
        self.assertEqual(read(lines, 2, 7), (1, 0, 40))
        self.assertEqual(read(lines, 2, start=3), (0, None, None))
        self.assertEqual(read(lines[:2] + lines[-2:], 2), (2, None, None))
        self.assertEqual(read(lines + ["EE-AI 9 p2 - deposit unit=7 res=2 amount=20"], 2), (2, None, None))

    def test_catch_survives_an_epoch_upgrade_in_either_event_order(self):
        events = [
            "EE-AI 1 p3 - next.print classic_lua vessel.created id=7 name=s02_fishing_boat_stone",
            "EE-AI 2 p3 - fish.delivery unit=7 cls=108 res=2 amount=19",
            "EE-AI 3 p3 - next.print classic_lua vessel.created id=9 name=s04_fishing_boat_bronze",
            "EE-AI 3 p3 - next.print classic_lua vessel.swapped id=9 name=s04_fishing_boat_bronze old=7",
            "EE-AI 4 p3 - fish.delivery unit=9 cls=109 res=2 amount=21",
            "EE-AI 5 p3 next next.death unit=boat id=9",
        ]
        for _ in range(2):
            read = report.fisheries.summary
            r = read(events, 3)
            self.assertEqual((r["fishing_launches"], r["fishing_upgrades"]), (1, 1))
            self.assertEqual((r["median_food_before_loss"], r["fishing_food"]), (40, 40))
            self.assertEqual(read(events[:4] + events[5:], 3)["lost_without_delivery"], 0)
            for partial in (events[1:], [line.removesuffix(" old=7") for line in events]):
                r = read(partial, 3)
                self.assertEqual(r["boats_lost_since_launch"], 0)
                self.assertIsNone(r["lost_without_delivery"])
            events[2], events[3] = events[3], events[2]

    def test_playtest_uses_the_dock_and_fishing_receipts(self):
        lines = [
            "EE-AI 1 p3 - next.print classic_lua vessel.created id=20 name=s02_fishing_boat_stone",
            "EE-AI 2 p3 - fish.delivery unit=20 cls=108 res=2 carried=15 amount=19",
            "EE-AI 3 p3 next next.death unit=boat drop=15 id=20 dock=7",
            "EE-AI 4 p3 next next.death unit=boat drop=16 id=21 dock=-1",
            "EE-AI 5 p3 next next.death unit=boat drop=2 id=22 dock=9",
            "EE-AI 6 p3 next next.death unit=boat drop=1 id=23",
        ]
        r = report.fisheries.summary(lines, 3)
        self.assertEqual((r["fishing_food"], r["median_food_before_loss"]), (19, 19))
        self.assertEqual((r["losses_without_dock"], r["median_dock_distance_at_loss"]), (1, 8))
        old = report.fisheries.summary(lines[-1:], 3)
        self.assertIsNone(old["losses_without_dock"])
        self.assertIsNone(old["median_dock_distance_at_loss"])

    def test_fishing_counts_in_short_trials_are_optional(self):
        with (self.folder / "game.log").open("a") as f:
            f.write("EE-AI 1000 p1 next next.print classic_lua sea.fund reserve=1\n"
                    "EE-AI 2000 p1 - deposit unit=55 cls=108 res=2 amount=20\n"
                    "EE-AI 30001 p1 - deposit unit=56 cls=108 res=2 amount=25\n")
        trial = [("boat", self.folder)]
        self.assertNotIn("boat_withdrawals", report.collect(trial)[1])
        base, change = report.collect(trial, fishing=True)
        self.assertIsNone(base["fishing_food"])
        self.assertEqual((change["escort_orders"], change["escort_reserve"], change["fishing_food"]), (1, 1, 20))

    def test_supply_uses_the_same_cutoff_for_stock_deliveries_and_recalls(self):
        for folder in (self.folder, self.folder / "resume-500"):
            path = folder / "game.log"
            path.write_text(path.read_text().replace("sample ", "sample epoch=2 idle=0 gather=1/2/0/0/0 stock=20/500/0/0/5 "))
        with (self.folder / "game.log").open("a") as log:
            log.write("\n".join([
                "EE-AI 1000 p1 next next.cmd gather n=1 a=30 b=0 first=4 result=ok",
                "EE-AI 1000 p1 next next.print classic_lua food.return worker=4 id=30",
                "EE-AI 1800 p1 next next.cmd gather n=1 a=313 b=0 first=5 result=ok",
                "EE-AI 1800 p1 next next.print classic_lua tower.local worker=5 patch=313 kind=gold",
                "EE-AI 2000 p2 combat hit source=19 victim=5 owner=1 x=7 y=2",
                "EE-AI 2100 p1 next next.cmd move n=1 a=1 b=2 first=5 result=ok",
                "EE-AI 2100 p1 next next.print classic_lua flee n=1 zones=1",
                "EE-AI 2900 p1 - deposit unit=5 res=5 amount=8",
                "EE-AI 30000 p1 - deposit unit=4 res=2 amount=10",
                "EE-AI 30001 p1 - deposit unit=4 res=2 amount=20",
                "EE-AI 30500 p1 next next.print classic_lua food.return worker=8 id=10",
            ]) + "\n")
        trial = [("supply", self.folder)]
        self.assertNotIn("supply_samples", report.collect(trial)[0])
        base, row = report.collect(trial, supply=True)
        self.assertEqual((base["supply_samples"], base["food_under_50"], base["field_returns"]), (2, 2, 0))
        self.assertEqual((row["field_returns"], row["field_delivered"], row["field_credited"]), (1, 1, 10))
        self.assertEqual((row["mine_hit"], row["mine_recalled"], row["mine_delivered"]), (1, 1, 0))
        self.assertNotIn("quick_recall", row)
        both = report.collect(trial, supply=True, withdrawals=True)[1]
        self.assertEqual(both["quick_recall"], 1)
        self.assertEqual(row, {k: both[k] for k in row})

    def test_supply_keeps_absent_deposit_trace_distinct_from_an_empty_return(self):
        log = self.folder / "game.log"
        log.write_text("EE-AI 15 p1 next next.cmd gather n=1 a=30 b=0 first=4 result=ok\n"
                       "EE-AI 15 p1 next next.print classic_lua food.return worker=4 id=30\n")
        row = report.worker_counts(log, 1, [], 15, withdrawals=False, supply=True)
        self.assertEqual(row["field_returns"], 1)
        self.assertIsNone(row["field_delivered"])
        self.assertIsNone(row["field_credited"])
        self.assertIsNone(row["mine_to_wood"])

    def test_wood_transfer_needs_copper_and_confirmation_before_the_score_cutoff(self):
        log = self.folder / "game.log"
        log.write_text("\n".join([
            "EE-AI 5 p1 next next.cmd gather n=1 a=308 b=0 first=4 result=ok",
            "EE-AI 6 p1 - deposit unit=4 res=6 amount=15",
            "EE-AI 7 p1 - deposit unit=4 res=6 amount=15",
            "EE-AI 8 p1 next next.cmd stop n=1 a=0 b=0 first=4 result=ok",
            "EE-AI 8 p1 next next.cmd gather n=1 a=447 b=0 first=4 result=ok | f=5 w=300 g=600 i=199",
            "EE-AI 9 p1 - deposit unit=4 res=3 amount=15",
            "EE-AI 10 p1 - deposit unit=4 res=3 amount=15",
        ]))

        def counted(copper, end):
            samples = [(0, dict(epoch=1)), (copper, dict(epoch=2))]
            row = report.worker_counts(log, 1, samples, end, withdrawals=False, supply=True)
            return row["mine_to_wood"], row["scarce_to_wood"]

        self.assertEqual(counted(8, 9), (0, 0))
        self.assertEqual(counted(9, 10), (0, 0))
        self.assertEqual(counted(8, 10), (1, 1))

    def test_withdrawals_use_the_scored_seat_and_cutoff(self):
        path = self.folder / "game.log"
        path.write_text("\n".join([
            "EE-AI 50 p2 next next.cmd gather n=1 a=20 b=0 first=7 result=ok",
            "EE-AI 100 p2 next next.cmd move n=1 a=1 b=2 first=7 result=ok",
            "EE-AI 100 p2 next next.print classic_lua flee n=1 zones=2",
            "EE-AI 100 p1 - next.print classic_lua militia run citizens=4",
            "EE-AI 100 p1 next next.cmd move n=4 a=1 b=2 first=8 result=ok",
            "EE-AI 200 p2 - next.print classic_lua militia run citizens=5",
            "EE-AI 200 p2 next next.cmd move n=5 a=1 b=2 first=7 result=ok",
            "EE-AI 201 p2 next next.cmd move n=1 a=1 b=2 first=7 result=ok",
            "EE-AI 201 p2 next next.print classic_lua flee n=1 zones=1",
        ]))

        def sample(epoch, working):
            return dict(epoch=epoch, gather=f"{working}/0/0/0/0", citizens=8, boats=1, idle=0, army=1)

        samples = [(1, sample(1, 0)), (100, sample(2, 2)), (200, sample(3, 4)), (201, sample(4, 0))]
        row = report.worker_counts(path, 2, samples, 200, withdrawals=True, supply=False)
        self.assertEqual(row, dict(militia_selections=5, danger_zone_selections=1, enemy_tower_selections=0,
                                   unidentified_selections=5, repeat=None, quick_recall=None, recent_hit=None,
                                   activity_samples=2, low_10=0, low_25=1, low_50=2))
        early = report.worker_counts(path, 2, samples, 100, withdrawals=True, supply=False)
        self.assertEqual((early["quick_recall"], early["recent_hit"], early["unidentified_selections"]), (1, 0, 0))

    def test_tower_must_be_engaged_and_destroyed_by_the_tested_side(self):
        events = [
            "EE-AI 1 p2 next next.print classic_lua metal.send patch=33 tower=15",
            "EE-AI 2 p2 next next.print classic_lua metal.order class=inf02_sampson",
            "EE-AI 3 p2 next next.print classic_lua metal.engage patch=33 tower=15 siege=1",
            "EE-AI 4 p2 next next.print classic_lua metal.replace old=15 new=16",
            "EE-AI 5 p2 next next.print classic_lua metal.lost patch=33 tower=16",
            "EE-AI 6 p2 next next.print classic_lua metal.clear patch=33 tower=16",
            "EE-AI 7 p1 cp building.lost unit=b_guard_tower_copper id=15 built=1 last_owner=0",
            "EE-AI 8 p1 cp building.lost unit=b_guard_tower_copper id=18 built=0 last_owner=2",
            "EE-AI 9 p2 next next.print classic_lua metal.engage patch=33 tower=16 siege=0 ship=21",
            "EE-AI 10 p1 cp building.lost unit=b_guard_tower_copper id=16 built=1 last_owner=2",
            "EE-AI 11 p1 cp building.lost unit=b_guard_tower_paleo id=19 built=1 last_owner=2",
            "EE-AI 12 p1 next next.print classic_lua metal.send patch=44",
            "EE-AI 13 p2 cp building.lost unit=b_guard_tower_copper id=22 built=1 last_owner=1",
        ]
        early = report.metal_counts(events, 2, 9)
        self.assertEqual((early["targets_destroyed"], early["enemy_towers_destroyed"]), (0, 0))
        result = report.metal_counts(events, 2, 13)
        self.assertEqual((result["metal_raids"], result["guarded_raids"], result["first_metal_ms"]), (1, 1, 1))
        self.assertEqual((result["tower_attacks"], result["with_siege"], result["with_ship"]), (2, 1, 1))
        self.assertEqual((result["siege_orders"], result["assaults_abandoned"]), (1, 1))
        self.assertEqual((result["distinct_targets"], result["targets_destroyed"]), (1, 1))
        self.assertEqual(result["enemy_towers_destroyed"], 2)
        other = report.metal_counts(events, 1, 13)
        self.assertEqual((other["metal_raids"], other["guarded_raids"], other["enemy_towers_destroyed"]), (1, 0, 1))
        self.assertEqual((other["tower_attacks"], other["targets_destroyed"]), (0, 0))

    def test_miner_jobs_at_contact_and_crew_orders(self):
        events = [
            "EE-AI 1 p2 next next.death unit=citizen x=4 y=7 killer=1:archer:s doing=gold now=move",
            "EE-AI 2 p1 cp unit.death unit=citizen x=8 y=7 killer=2:spear:s doing=iron now=move",
            "EE-AI 3 p1 next next.death unit=citizen x=-10000 y=-10000 killer=2:spear:s doing=iron",
            "EE-AI 4 p1 cp unit.death unit=citizen x=4 y=7 killer=2:spear:s doing=stone",
            "EE-AI 5 p1 cp unit.death unit=citizen x=4 y=7 killer=0:wolf:a doing=gold",
            "EE-AI 6 p2 - next.print classic_lua metal.hold patch=22 n=5",
            "EE-AI 7 p2 - next.print classic_lua metal.work patch=22 id=52",
            "EE-AI 8 p2 - next.print classic_lua metal.work patch=22 id=53",
            "EE-AI 9 p1 cp unit.death unit=citizen x=8 y=7 killer=2:spear:s doing=iron",
        ]
        result = report.metal_counts(events, 2, 7)
        self.assertEqual((result["lost_miners"], result["enemy_lost_miners"]), (1, 1))
        self.assertEqual((result["mine_guards"], result["crew_orders"]), (1, 1))
        self.assertIsNone(result["first_metal_ms"])
        result = report.metal_counts(events, 1, 9)
        self.assertEqual((result["lost_miners"], result["enemy_lost_miners"]), (2, 1))
        self.assertEqual((result["mine_guards"], result["crew_orders"]), (0, 0))

    def test_metal_totals_follow_seat_and_are_opt_in(self):
        values = dict(gold="30", iron="4", low_metal_samples=0, copper_plus_samples=4,
                      enemy_gold="9", enemy_iron="13", enemy_low_metal_samples=1, enemy_copper_plus_samples=6,
                      result="cap", military_exchange=0, net_advantage=0)
        result = report.metal_summary(report.orient(values, 2), self.folder / "game.log", 2, 30000)
        self.assertEqual((result["metal"], result["enemy_metal"]), (22, 34))
        self.assertEqual((result["low_metal_samples"], result["enemy_copper_plus_samples"]), (1, 4))
        self.assertNotIn("metal", report.collect([("a", self.folder)])[0])

    def test_closed_mine_does_not_count_as_a_raid_guard(self):
        events = [
            "EE-AI 11 p1 next next.print classic_lua metal.hold patch=44 kind=iron tower=33 own=0 enemy=4",
            "EE-AI 12 p1 - next.print classic_lua metal.hold patch=22 kind=gold tower=42 own=1 enemy=2",
            "EE-AI 13 p1 - next.print classic_lua metal.hold patch=22 n=5",
        ]
        self.assertEqual(report.metal_counts(events, 1, 12)["mine_guards"], 0)
        self.assertEqual(report.metal_counts(events, 1, 13)["mine_guards"], 1)

    def test_reversed_seat_inverts_exchange_and_outcome(self):
        row = dict(result="win", workers="30", enemy_workers="45", military_exchange="10", net_advantage="-20")
        changed = report.orient(row, 2)
        self.assertEqual((changed["result"], changed["workers"], changed["enemy_workers"]), ("loss", "45", "30"))
        self.assertEqual((changed["military_exchange"], changed["net_advantage"]), (-10, 20))
        self.assertEqual(report.orient(dict(row, result="cap"), 2)["result"], "cap")
        self.assertEqual(row["workers"], "30")

    def test_match_verified_save_and_share_control(self):
        records = report.collect([("b", self.folder), ("a", self.folder)])
        self.assertEqual([r["policy"] for r in records], ["control", "a", "b"])
        self.assertEqual(records[0]["tail_gathered"], 7)
        self.assertIsNone(records[0]["restored_ms"])
        self.assertEqual(records[0]["lost_farms"], "")

    def test_different_starts_and_seats_at_one_cutoff(self):
        log = (self.folder / "game.log").read_text()
        with (self.folder / "positions.csv").open() as stream:
            source = list(csv.DictReader(stream))
        trials = []
        for start, seat in [(500, 2), (500, 1), (100, 1)]:
            folder = self.folder / f"trial-{start}-{seat}"
            folder.mkdir()
            text = log.replace("500 p1", f"{start} p1")
            text += (f"EE-GAME {start} p2 sample citizens=8 boats=2 army=3 got=9/0/0/0/0\n"
                     "EE-GAME 30000 p2 sample citizens=9 boats=2 army=8 got=0/5/2/0/0\n")
            (self.folder / f"resume-{start}" / "game.log").write_text(text)
            (folder / "game.log").write_text(text)
            (folder / "config.json").write_text(json.dumps(dict(
                source=str(self.folder), checkpoint={"at_ms": start}, candidate_seat=seat)))
            with (folder / "positions.csv").open("w", newline="") as stream:
                w = csv.DictWriter(stream, fieldnames=list(report.COLUMNS))
                w.writeheader()
                for row in source:
                    w.writerow(dict(row, first_sample_ms=start, military_exchange=0, net_advantage=0,
                                    enemy_workers=7, enemy_army=8))
            trials.append(("a", folder))
        rows = report.collect(trials)
        self.assertEqual([r["policy"] for r in rows], ["control", "a"] * 3)
        self.assertEqual([(r["first_sample_ms"], r["seat"], r["workers"]) for r in rows[::2]],
                         [("100", 1, "5"), ("500", 1, "5"), ("500", 2, "7")])

    def test_reject_wrong_checkpoint_and_duplicate_comparisons(self):
        with self.assertRaisesRegex(ValueError, "duplicate"):
            report.collect([("a", self.folder), ("a", self.folder)])
        (self.folder / "resume-500/verified.json").write_text("{}")
        with self.assertRaisesRegex(ValueError, "checkpoint"):
            report.collect([("a", self.folder)])

    def test_old_trial_only_corrects_a_matching_off_map_loss_before_cutoff(self):
        with (self.folder / "game.log").open("a") as stream:
            for ms in (5000, 30001):
                stream.write(f"EE-AI {ms} p1 next next.death unit=citizen x=-10000 y=-10000 d=14200 killer=2:spear:s\n")
            stream.write("EE-AI 5000 p2 next next.death unit=citizen x=-10000 y=-10000 d=14200 killer=1:spear:s\n")
        self.write(land_combat_deaths=1, land_combat_unlocated=1)
        _, row = report.collect([("old", self.folder)])
        self.assertEqual((row["land_combat_deaths"], row["land_combat_unlocated"], row["land_off_map"]), (0, 0, 1))
        self.write(land_combat_deaths=1, land_combat_unlocated=0)
        with self.assertRaisesRegex(ValueError, "mismatched"):
            report.collect([("wrong", self.folder)])

    def test_reject_different_cutoffs_and_inconsistent_scores(self):
        self.write(last_sample_ms=500)
        with self.assertRaisesRegex(ValueError, "unpaired"):
            report.collect([("a", self.folder)])
        self.write(workers=99)
        with self.assertRaisesRegex(ValueError, "mismatched"):
            report.collect([("a", self.folder)])


if __name__ == "__main__":
    unittest.main()
