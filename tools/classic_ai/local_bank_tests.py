"""Reject misleading duels and harvests without needing a game installation."""
import json
from pathlib import Path
import shutil
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import forage_probe as forage
import local_bank as bank
import territory_rows
from local_duel_tests import example


class LocalBankTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.config = dict(exe="sim", seeds=[7], seconds=60, civ="spear")
        self.meta = dict(map=dict(seed="7"), towns={"1": "12,34", "2": "55,66"}, upgrades="a,b",
                         enemy_civ="Rome", enemy_upgrades="c,d", last_seconds=60)
        self.prices = dict(citizen=50, boat=60, spear=46, priest=75)
        for label in bank.POLICIES:
            d = self.root / "7" / label
            (d / "scripts").mkdir(parents=True)
            (d / "scripts/ais.json").write_text('{"ais":[]}')
            (d / "scripts/sources.json").write_text(json.dumps(
                dict(hashes={"classic_alt/main.lua": label, "classic_lua/main.lua": "stock"})))
            (d / "config.json").write_text(json.dumps(self.config))
            report = dict(exit_code=0, outcome="time-cap", game_ms=64600)
            meta = self.meta.copy()
            if label == "candidate":
                report.update(outcome="game-end", winners=[1], game_ms=44500)
                meta["last_seconds"] = 30
            (d / "report.json").write_text(json.dumps(report))
            (d / "economy.json").write_text(json.dumps(meta))
            (d / "log").write_text("")
            deaths = ["EE-AI 56 p1 cp unit.death unit=pathpoint"]
            for t in (56, 30000, 60032):
                for seat in (1, 2):
                    for name in ("citizen" if seat == 1 else "boat", "spear", "priest" if seat == 1 else "spear"):
                        deaths.append(f"EE-AI {t} p{seat} next next.death unit={name}")
            (d / "game.log").write_text(example() + "\n".join(deaths) + "\n")
        self.trial = self.root / "7/candidate"

    def test_compare_through_last_shared_sample_including_exact_boundary(self):
        control, candidate = bank.paired(self.root, 7, self.prices)
        self.assertEqual((control["result"], candidate["result"]), ("cap", "win"))
        for row in (control, candidate):
            self.assertEqual((row["seconds"], row["gathered"]), (30, 30))
            self.assertEqual((row["lost_land"], row["lost_boats"], row["enemy_lost_boats"]), (2, 0, 2))
            self.assertEqual((row["worker_cost"], row["military_cost"], row["support_cost"]), (100, 92, 150))
            self.assertEqual((row["military_exchange"], row["net_advantage"]), (92, -38))
            for name in bank.COPPER_COUNTS:
                self.assertEqual((row[name], row["enemy_" + name]), (0, 0))

    def test_worker_report_preserves_common_sample_and_end_of_longer_game(self):
        with patch.object(bank.exchange, "prices", return_value=self.prices):
            base, trial = territory_rows.full_games([("new", self.root)], [7])
        self.assertEqual((base["policy"], trial["policy"]), ("control", "new"))
        self.assertEqual((base["result"], trial["result"]), ("cap", "win"))
        self.assertEqual((base["cap_sample_ms"], trial["cap_sample_ms"]), (60032, None))
        for row in (base, trial):
            self.assertEqual((row["first_sample_ms"], row["last_sample_ms"]), (56, 30000))
            self.assertEqual((row["lost_land"], row["peak60"], row["gathered"]), (2, 0, 30))

    def test_worker_report_rejects_different_ticks_in_same_interval(self):
        log = self.trial / "game.log"
        log.write_text(log.read_text().replace("EE-GAME 30000 ", "EE-GAME 30010 "))
        with patch.object(bank.exchange, "prices", return_value=self.prices):
            with self.assertRaisesRegex(ValueError, "sample times"):
                territory_rows.full_games([("new", self.root)], [7])
            with self.assertRaisesRegex(ValueError, "duplicate seed"):
                territory_rows.full_games([("new", self.root)], [7, 7])

    def swapped_games(self):
        control = self.root / "7/control"
        (control / "scripts/sources.json").write_text(json.dumps(
            dict(hashes={"classic_alt/main.lua": "stock", "classic_lua/main.lua": "stock"})))
        other = self.root / "return/7"
        shutil.copytree(self.trial, other)
        (other / "config.json").write_text(json.dumps(dict(self.config, candidate_seat=2)))
        (other / "scripts/sources.json").write_text(json.dumps(
            dict(hashes={"classic_alt/main.lua": "stock", "classic_lua/main.lua": "candidate"})))
        for name in ("economy.json", "report.json"):
            shutil.copyfile(control / name, self.trial / name)
        return [("new", self.root)], [("new", other.parent)]

    def test_swapped_return_sets_one_cutoff_and_reports_the_changed_seat(self):
        banks, other = self.swapped_games()
        with (other[0][1] / "7/game.log").open("a") as stream:
            stream.write("EE-AI 90 p2 - deposit unit=3 cls=108 res=2 amount=10\n")
        with patch.object(bank.exchange, "prices", return_value=self.prices):
            first, trial, second, reverse = territory_rows.full_games(banks, [7], other)
        self.assertEqual([r["seat"] for r in (first, trial, second, reverse)], [1, 1, 2, 2])
        self.assertEqual({r["last_sample_ms"] for r in (first, trial, second, reverse)}, {30000})
        self.assertEqual((first["policy"], second["policy"], reverse["policy"]), ("control", "control", "new"))
        self.assertEqual((trial["result"], second["result"], reverse["result"]), ("cap", "cap", "loss"))
        self.assertEqual((reverse["lost_land"], reverse["lost_boats"], reverse["enemy_lost_boats"]), (0, 2, 0))
        self.assertEqual((reverse["fishing_food"], reverse["enemy_fishing_food"]), (10, None))
        self.assertEqual((reverse["civ"], reverse["military_exchange"], reverse["net_advantage"]), ("Rome", -92, 38))

    def test_swapped_return_rejects_different_scripts_and_incomplete_sets(self):
        banks, other = self.swapped_games()
        folder = other[0][1] / "7"
        with patch.object(bank.exchange, "prices", return_value=self.prices):
            with self.assertRaisesRegex(ValueError, "every policy"):
                territory_rows.full_games(banks, [7], [("wrong", folder.parent)])
            for first, second, message in (("changed", "candidate", "unchanged opponent"),
                                           ("stock", "changed", "across seats")):
                (folder / "scripts/sources.json").write_text(json.dumps(
                    dict(hashes={"classic_alt/main.lua": first, "classic_lua/main.lua": second})))
                with self.assertRaisesRegex(ValueError, message):
                    territory_rows.full_games(banks, [7], other)

    def test_worker_report_shares_one_horizon_across_multiple_finalists(self):
        other = self.root / "other"
        shutil.copytree(self.root / "7", other / "7")
        second = other / "7/candidate"
        (second / "economy.json").write_text(json.dumps(self.meta))
        shutil.copyfile(self.root / "7/control/report.json", second / "report.json")
        (second / "scripts/sources.json").write_text(json.dumps(
            dict(hashes={"classic_alt/main.lua": "another", "classic_lua/main.lua": "stock"})))
        banks = [("second", other), ("first", self.root)]
        with patch.object(bank.exchange, "prices", return_value=self.prices):
            rows = territory_rows.full_games(banks, [7])
            self.assertEqual([r["policy"] for r in rows], ["control", "second", "first"])
            self.assertEqual({r["last_sample_ms"] for r in rows}, {30000})
            self.assertEqual([r["cap_sample_ms"] for r in rows], [60032, 60032, None])
            with self.assertRaisesRegex(ValueError, "distinct"):
                territory_rows.full_games(banks * 2, [7])
            (other / "7/control/scripts/sources.json").write_text(json.dumps(
                dict(hashes={"classic_alt/main.lua": "changed", "classic_lua/main.lua": "stock"})))
            with self.assertRaisesRegex(ValueError, "different controls"):
                territory_rows.full_games(banks, [7])

    def test_building_losses_reconcile_with_each_seat_at_the_shared_sample(self):
        log = self.trial / "game.log"
        rows = log.read_text().splitlines(keepends=True)
        for i, line in enumerate(rows):
            if line.startswith("EE-GAME 30000 p1 sample "):
                rows[i] = line.replace("lost=1/2/0", "lost=1/2/7")
            if line.startswith("EE-GAME 30000 p2 sample "):
                rows[i] = line.replace("lost=1/2/0", "lost=1/2/1")
        log.write_text("".join(rows)
                       + "EE-AI 500 p1 next next.event kind=unit_lost cls=32 n=2\n"  # citizens
                       + "EE-AI 600 p1 next next.event kind=unit_lost cls=42 n=2\n"  # two fields
                       + "EE-AI 700 p1 next next.event kind=unit_lost cls=826 n=1\n"  # robotic farm
                       + "EE-AI 800 p1 next next.event kind=unit_lost cls=52 n=1\n"  # Granary
                       + "EE-AI 900 p1 next next.event kind=unit_lost cls=43 n=1\n"  # Settlement
                       + "EE-AI 900 p1 next next.event kind=unit_lost cls=39 n=1\n"  # Temple
                       + "EE-AI 30000 p1 - next.event kind=unit_lost cls=473 n=1\n"  # gate
                       + "EE-AI 30000 p2 next next.event kind=unit_lost cls=36 n=1\n"  # dock
                       + "EE-AI 30001 p1 next next.event kind=unit_lost cls=39 n=1\n")
        control, row = bank.paired(self.root, 7, self.prices)
        self.assertEqual([control[k] for k in bank.BUILDING_LOSSES], [0] * 5)
        self.assertEqual([row[k] for k in bank.BUILDING_LOSSES], [3, 1, 1, 1, 1])
        self.assertEqual([row["enemy_" + k] for k in bank.BUILDING_LOSSES], [0, 0, 0, 0, 1])
        self.assertEqual(row["net_advantage"], control["net_advantage"])
        log.write_text(log.read_text().replace("30000 p2 next next.event", "30001 p2 next next.event"))
        _, incomplete = bank.paired(self.root, 7, self.prices)
        self.assertEqual(incomplete["enemy_lost_buildings"], 1)
        self.assertEqual(incomplete["lost_farms"], 3)
        self.assertTrue(all(incomplete["enemy_" + k] is None for k in bank.BUILDING_LOSSES))

    def test_building_removals_take_priority_over_delayed_notifications(self):
        log = self.trial / "game.log"
        lines = log.read_text().splitlines(keepends=True)
        for i, line in enumerate(lines):
            if line.startswith("EE-GAME 30000 p1 sample "):
                lines[i] = ("EE-AI 30000 p1 cp building.lost unit=b_farm id=31 cls=42 built=1\n"
                            + line.replace("lost=1/2/0", "lost=1/2/3"))
        # A pre-save Granary loss arrives after loading. A farm lost at
        # the cutoff reaches Lua late. Even the notification total agrees.
        log.write_text("".join(lines)
                       + "EE-AI 200 p1 next next.event kind=unit_lost cls=52 n=1\n"
                       + "EE-AI 200 p2 next next.event kind=unit_lost cls=52 n=1\n"
                       + "EE-AI 300 p1 cp building.lost unit=b_farm id=30 cls=42 built=0\n"
                       + "EE-AI 400 p1 next next.event kind=unit_lost cls=42 n=1\n"
                       + "EE-AI 500 p1 cp building.lost unit=b_granary_improved id=35 cls=698 built=1\n"
                       + "EE-AI 600 p1 next next.event kind=unit_lost cls=698 n=1\n"
                       + "EE-AI 30001 p1 cp building.lost unit=b_temple id=32 cls=39 built=1\n"
                       + "EE-AI 30001 p1 next next.event kind=unit_lost cls=42 n=1\n")
        _, row = bank.paired(self.root, 7, self.prices)
        self.assertEqual([row[k] for k in bank.BUILDING_LOSSES], [2, 1, 0, 0, 0])
        self.assertEqual([row["enemy_" + k] for k in bank.BUILDING_LOSSES], [0] * 5)
        log.write_text(log.read_text().replace("30000 p1 cp building.lost", "30001 p1 cp building.lost"))
        _, incomplete = bank.paired(self.root, 7, self.prices)
        self.assertTrue(all(incomplete[k] is None for k in bank.BUILDING_LOSSES))

    def test_removal_after_sample_at_same_time_belongs_to_next_interval(self):
        log = self.trial / "game.log"
        lines = log.read_text().splitlines(keepends=True)
        for i, line in enumerate(lines):
            if line.startswith("EE-GAME 30000 p1 sample "):
                lines[i] = ("EE-AI 30000 p1 cp building.lost unit=b_farm id=31 cls=42 built=1\n"
                            + line.replace("lost=1/2/0", "lost=1/2/1")
                            + "EE-AI 30000 p1 cp building.lost unit=b_town_center id=32 cls=35 built=0\n")
        log.write_text("".join(lines))
        _, row = bank.paired(self.root, 7, self.prices)
        self.assertEqual([row[k] for k in bank.BUILDING_LOSSES], [1, 0, 0, 0, 0])

    def test_time_cap_army_and_economy_are_separate_from_the_common_cutoff(self):
        log = self.root / "7/control/game.log"
        rows = log.read_text().splitlines(keepends=True)
        for i, line in enumerate(rows):
            if line.startswith("EE-GAME 60032 p1 sample "):
                rows[i] = (line.replace("citizens=7 boats=1", "citizens=0 boats=0")
                           .replace("buildings=3", "buildings=0").replace("strength=7", "strength=0"))
        log.write_text("".join(rows))
        control, trial = bank.paired(self.root, 7, self.prices, at_seconds=30)
        self.assertEqual((control["seconds"], control["workers"], control["strength"]), (30, 6, 7))
        self.assertEqual(control["cap_sample_ms"], 60032)
        self.assertEqual(control["finish_sample_ms"], 60032)
        self.assertEqual(control["finish_workers"], 0)
        self.assertEqual(control["enemy_finish_workers"], 6)
        self.assertEqual(trial["finish_workers"], 6)
        self.assertEqual(trial["finish_sample_ms"], 30000)
        keys = ("cap_workers", "cap_boats", "cap_buildings", "cap_army", "cap_strength")
        self.assertEqual([control[k] for k in keys], [0, 0, 0, 1, 0])
        self.assertEqual([control["enemy_" + k] for k in keys], [6, 1, 3, 1, 7])
        self.assertIsNone(trial["cap_sample_ms"])
        for k in keys:
            self.assertIsNone(trial[k])
            self.assertIsNone(trial["enemy_" + k])

    def test_epoch_at_cutoff_is_separate_from_later_advances(self):
        log = self.root / "7/control/game.log"
        log.write_text(log.read_text()
                       .replace("30000 p1 sample epoch=0", "30000 p1 sample epoch=3")
                       .replace("30000 p2 sample epoch=0", "30000 p2 sample epoch=4")
                       .replace("60032 p1 sample epoch=0", "60032 p1 sample epoch=4")
                       .replace("60032 p2 sample epoch=0", "60032 p2 sample epoch=5")
                       + "EE-GAME 27019 p2 epoch to=4\n"
                         "EE-GAME 47001 p1 epoch to=4\n"
                         "EE-GAME 52300 p2 epoch to=5\n")
        control, trial = bank.paired(self.root, 7, self.prices, at_seconds=30)
        self.assertEqual((control["epoch"], control["cap_epoch"], control["dark_ms"]), (3, 4, 47001))
        self.assertIsNone(control["middle_ms"])
        self.assertEqual((control["enemy_epoch"], control["enemy_cap_epoch"]), (4, 5))
        self.assertEqual((control["enemy_dark_ms"], control["enemy_middle_ms"]), (27019, 52300))
        self.assertEqual(trial["epoch"], 0)
        for k in ("dark_ms", "middle_ms", "cap_epoch"):
            self.assertIsNone(trial[k])
            self.assertIsNone(trial["enemy_" + k])

    def test_iron_distances_weight_miners_and_distinguish_missing_traces(self):
        log = self.trial / "game.log"
        log.write_text(log.read_text()
                       + "EE-AI 56 p1 cp trips mean=-1/-1/-1/-1/-1 n=0/0/0/0/0 far=0/0/0/0/0 dropoff=6\n"
                       + "EE-AI 57 p1 cp trips mean=1/2/3/4/5 n=1/1/1/1/4 far=0/0/0/0/1 dropoff=6\n"
                       + "EE-AI 30000 p1 cp trips mean=1/2/3/4/2 n=1/1/1/1/1 far=0/0/0/0/0 dropoff=6\n"
                       + "EE-AI 60032 p1 cp trips mean=1/2/3/4/8 n=1/1/1/1/1 far=0/0/0/0/1 dropoff=6\n"
                       + "EE-AI 56 p2 cp trips mean=1/-1/-1/-1/-1 n=1/0/0/0/0 far=0/0/0/0/0 dropoff=6\n")
        before, after = bank.paired(self.root, 7, self.prices)
        self.assertEqual([before[k] for k in bank.IRON_COUNTS], [None, None, None])
        self.assertEqual([after[k] for k in bank.IRON_COUNTS], [5, 22, 1])
        self.assertEqual([after["enemy_" + k] for k in bank.IRON_COUNTS], [0, 0, 0])

    def test_classic_actions_count_dispatches_once_through_the_shared_sample(self):
        log = self.trial / "game.log"
        lines = ["scout.dog id=4", "scout.train domestic_wolf", "settlement.order resource=iron workers=3",
                 "settlement.order resource=gold workers=6", "build.start b_temple", "build.queue b_temple",
                 "build.start b_temple_other", "army.raid sent=12 enemy=2", "army.raid done ms=1 sent=12 back=4",
                 "army.raid sent=7 enemy=2", "siege.respond target=83 sent=2", "siege.relief sent=1"]
        log.write_text(log.read_text()
                       + "".join(f"EE-AI 115 p1 next next.print classic_lua {line}\n" for line in lines)
                       + "EE-AI 116 p1 next next.cmd build n=1 a=39 b=1 result=ok\n"
                       + "EE-AI 116 p1 next next.print classic_lua build.start b_temple\n"
                       + "EE-AI 116 p2 next next.print classic_lua build.start b_temple\n"
                       + "EE-AI 117 p2 next next.cmd build n=1 a=39 b=0 result=failed\n"
                       + "EE-AI 117 p2 next next.cmd build n=1 a=52 b=5 result=ok\n"
                       + "EE-AI 30000 p1 - next.print classic_lua militia.screen sent=4\n"
                       + "EE-AI 30000 p2 next next.print classic_lua army.raid sent=19 enemy=1\n"
                       + "EE-AI 60032 p1 next next.print classic_lua army.raid sent=24 enemy=2\n")
        _, row = bank.paired(self.root, 7, self.prices)
        for key in ("dog_scouts", "iron_storage_orders", "temple_starts", "siege_responses", "retreat_covers"):
            self.assertEqual((row[key], row["enemy_" + key]), (1, 0), key)
        self.assertIsNone(row["iron_repeat_orders"])
        self.assertIsNone(row["iron_max_site_orders"])
        self.assertEqual((row["raids_sent"], row["largest_raid"]), (2, 12))
        self.assertEqual((row["enemy_raids_sent"], row["enemy_largest_raid"]), (1, 19))

    def test_repeated_iron_orders_use_the_building_tile_per_player(self):
        log = self.trial / "game.log"
        order = "next next.print classic_lua settlement.order resource=iron"
        log.write_text(log.read_text()
                       + f"EE-AI 100 p1 {order} x=38 y=79 patch=37,79 workers=1\n"
                       + f"EE-AI 200 p1 {order} x=38 y=80 patch=37,79 workers=3\n"
                       + f"EE-AI 300 p2 {order} x=38 y=79 patch=37,79 workers=1\n"
                       + f"EE-AI 400 p1 {order} x=38 y=79 patch=37,79 workers=6\n"
                       + f"EE-AI 30000 p1 {order} x=38 y=79 patch=37,79 workers=6\n"
                       + f"EE-AI 60032 p1 {order} x=38 y=79 patch=37,79 workers=6\n")
        before, after = bank.paired(self.root, 7, self.prices)
        keys = ("iron_storage_orders", "iron_repeat_orders", "iron_max_site_orders")
        self.assertEqual([before[k] for k in keys], [0, 0, 0])
        self.assertEqual([after[k] for k in keys], [4, 2, 3])
        self.assertEqual([after["enemy_" + k] for k in keys], [1, 0, 1])

    def test_copper_shortages_include_recoveries_and_stop_at_the_paired_sample(self):
        depleted = dict(epoch=2, workers=20, army=1, strength=0, gather_gold=0, gather_iron=0,
                        stock_gold=29, stock_iron=29)
        series = {
            1: dict(depleted, epoch=1),
            2: depleted,
            3: dict(depleted, stock_iron=30),
            4: dict(depleted, stock_gold=30),
            5: dict(depleted, gather_iron=1),
            6: dict(depleted, gather_gold=1),
            7: dict(depleted, epoch=3, workers=0, strength=500),
            8: dict(depleted, stock_gold=120, strength=1500),
            9: dict(depleted, workers=0),
        }
        self.assertEqual(bank.copper_counts(series, 8),
                         dict(copper_plus_samples=7, no_strength_samples=5, no_workers_samples=1,
                              low_metal_samples=2, no_strength_low_metal_samples=1))

    def test_report_purchased_bonuses_for_each_seat(self):
        log = self.trial / "game.log"
        log.write_text(log.read_text().replace("upgrades=x,y", "upgrades=infantry_spear_melee.cost,other")
                       + "EE-GAME 30000 p2 civ name=Rome upgrades=special_powers.expansionism\n")
        row = bank.row(self.trial, 7, "candidate", 1, self.prices)
        self.assertEqual((row["civ"], row["spear_discount"], row["expansionism"]), ("Custom", True, False))
        self.assertEqual((row["enemy_civ"], row["enemy_spear_discount"], row["enemy_expansionism"]),
                         ("Rome", False, True))

    def test_initial_fields_on_the_shared_interval_ignore_replants(self):
        with (self.trial / "game.log").open("a") as f:
            f.write("EE-AI 3000 p1 next next.print classic_lua granary.defer plots=3\n"
                    "EE-AI 4400 p1 next next.print classic_lua granary.site x=5 y=10 plots=2\n"
                    "EE-GAME 5000 p1 granary x=5 y=10 planted=2\n"
                    "EE-GAME 6000 p1 granary x=5 y=10 planted=6\n"
                    "EE-GAME 8000 p2 granary x=5 y=10 planted=8\n"
                    "EE-GAME 30000 p1 fields granaries=1 built=7 unfinished=1 staffed=5\n"
                    "EE-AI 30001 p2 next next.print classic_lua granary.defer plots=1\n"
                    "EE-GAME 30001 p1 granary x=8 y=3 planted=8\n")
        control, row = bank.paired(self.root, 7, self.prices)
        self.assertIsNone(control["granary_sites"])
        self.assertEqual((row["initial_plots"], row["granary_sites"], row["sites_3_or_less"]), (2, 1, 1))
        self.assertIsNone(control["granary_previews"])
        self.assertIsNone(control["granary_deferrals"])
        self.assertEqual((row["granary_deferrals"], row["enemy_granary_deferrals"]), (1, 0))
        self.assertIn("Granary deferrals=1", bank.farm_report([row]))
        self.assertEqual((row["granary_previews"], row["matching_previews"]), (1, 1))
        self.assertEqual(row["enemy_granary_previews"], 0)
        self.assertIn("1/1 previews matched", bank.farm_report([row]))
        self.assertEqual((row["staffed_farm_samples"], row["built_farm_samples"], row["unfinished_farm_samples"]),
                         (5, 7, 1))
        self.assertEqual((row["enemy_initial_plots"], row["enemy_sites_7_plus"]), (8, 1))

    def test_deferral_alone_does_not_imply_planting_or_staffing_instrumentation(self):
        with (self.trial / "game.log").open("a") as f:
            f.write("EE-AI 3000 p1 next next.print classic_lua granary.defer plots=3\n")
        _, row = bank.paired(self.root, 7, self.prices)
        self.assertEqual(row["granary_deferrals"], 1)
        self.assertIsNone(row["granary_sites"])
        self.assertIsNone(row["built_farm_samples"])

    def test_farm_report_pools_denominators_and_flags_missing_traces(self):
        empty = bank.duel.game_log.field_summary([], 1)
        self.assertIn("n/a per site", bank.farm_report([empty]))
        self.assertIn("0/0 staffed (n/a)", bank.farm_report([empty]))
        small = dict(empty, granary_sites=1, initial_plots=2, sites_3_or_less=1, built_farm_samples=1)
        large = dict(empty, granary_sites=2, initial_plots=15, sites_7_plus=2, built_farm_samples=9,
                     staffed_farm_samples=9, unfinished_farm_samples=3)
        self.assertEqual(bank.farm_report([small, large]),
                         "17 plots at 3 sites (5.67 per site, 2 with 7+, 1 with 0-3), "
                         "9/10 staffed (90.0%), 3 unfinished observations")
        self.assertEqual(bank.farm_report([small, dict(empty, granary_sites=None)]),
                         "no field records in 1/2 games")

    def test_opening_orders_and_mine_bonuses_use_the_shared_interval(self):
        with (self.trial / "game.log").open("a") as f:
            f.write("EE-AI 110 p1 next next.cmd train n=1 a=2024 b=1 result=refused\n"
                    "EE-AI 120 p1 next next.cmd train n=1 a=2024 b=1 result=ok\n"
                    "EE-AI 125 p1 next next.cmd train n=1 a=2024 b=1 result=ok\n"
                    "EE-AI 160 p2 next next.cmd train n=1 a=2000 b=1 result=ok\n"
                    "EE-AI 170 p1 next next.print classic_lua spear.party n=7 x=4 y=8\n"
                    "EE-AI 180 p1 - deposit unit=1 res=6 carried=15 amount=19 bonus=0.250 store=2\n"
                    "EE-AI 240 p1 - deposit unit=2 res=4 carried=15 amount=19 bonus=0.250 store=3\n"
                    "EE-AI 30000 p1 - deposit unit=3 res=5 carried=15 amount=15 bonus=0.000 store=3\n"
                    "EE-AI 31000 p1 - deposit unit=1 res=6 carried=15 amount=19 bonus=0.250 store=2\n"
                    "EE-AI 32000 p1 next next.cmd train n=1 a=2000 b=1 result=ok\n")
        base, row = bank.paired(self.root, 7, self.prices)
        self.assertIsNone(base["metal_loads"])
        self.assertIsNone(row["enemy_metal_loads"])
        self.assertEqual((row["first_spear_ms"], row["first_boat_ms"], row["first_party_ms"]), (120, None, 170))
        self.assertEqual(row["enemy_first_boat_ms"], 160)
        self.assertEqual((row["metal_loads"], row["bonus_loads"]), (2, 1))
        self.assertEqual((row["iron_carried"], row["iron_credited"], row["gold_credited"]), (15, 19, 15))

    def test_split_combat_and_off_map_removals_without_discarding_costs(self):
        log = self.trial / "game.log"
        line = "next.death unit=citizen"
        s = log.read_text().replace(line, line + " x=-10000 y=-10000 d=14246 killer=-1:-:-", 1)
        log.write_text(s.replace(line + "\n", line + " x=4 y=6 killer=2:spear:s\n", 1))
        _, row = bank.paired(self.root, 7, self.prices)
        self.assertEqual((row["land_combat_deaths"], row["land_off_map"]), (1, 1))
        self.assertEqual(row["land_combat_unlocated"], 1)
        self.assertEqual((row["lost_land"], row["worker_cost"]), (2, 100))

    def test_fishing_counts_credited_food_from_any_boat_through_the_paired_cutoff(self):
        log = self.trial / "game.log"
        with log.open("a") as stream:
            stream.write("EE-AI 50 p1 - deposit unit=1 cls=108 res=2 carried=20 amount=25\n"
                         "EE-AI 80 p1 - deposit unit=2 cls=32 res=2 carried=10 amount=10\n"
                         "EE-AI 90 p2 - deposit unit=3 res=2 amount=15\n"
                         "EE-AI 30000 p1 - deposit unit=4 cls=109 res=2 carried=20 amount=20\n"
                         "EE-AI 30001 p1 - deposit unit=5 cls=365 res=2 carried=20 amount=20\n")
        base, row = bank.paired(self.root, 7, self.prices)
        self.assertIsNone(base["fishing_food"])
        self.assertIsNone(row["enemy_fishing_food"])
        self.assertEqual(row["fishing_food"], 45)

    def test_worker_combat_distances_use_town_distance_and_ignore_killer_distance(self):
        for distance, key in ((-1, "unlocated"), (0, "0_12"), (12, "0_12"), (13, "13_24"),
                              (24, "13_24"), (25, "25_plus")):
            with self.subTest(distance=distance):
                event = f"next next.death unit=citizen x=4 y=6 d={distance} epoch=2 killer=2:spear:s kd=2"
                self.assertEqual(bank.death_distance(event), "land_combat_" + key)
        self.assertEqual(bank.death_distance(" x=-10000 y=-10000 d=14246"), "land_combat_unlocated")

    def test_old_attacker_on_garrison_removal_keeps_cost_but_no_kill(self):
        log = self.trial / "game.log"
        line = "next.death unit=citizen"
        log.write_text(log.read_text().replace(line, line + " x=-10000 y=-10000 d=14200 killer=2:spear:s"))
        _, row = bank.paired(self.root, 7, self.prices)
        self.assertEqual((row["land_combat_deaths"], row["land_off_map"]), (0, 2))
        self.assertEqual((row["lost_land"], row["worker_cost"]), (2, 100))

    def test_reject_changed_permissions(self):
        config = self.trial / "config.json"
        config.write_text(json.dumps(dict(self.config, local_player_limits=True)))
        with self.assertRaisesRegex(ValueError, "player limits"):
            bank.paired(self.root, 7, self.prices)
        config.write_text(json.dumps(self.config))
        (self.trial / "scripts/ais.json").write_text('{"ais":[{"fills_garrison":true}]}')
        with self.assertRaisesRegex(ValueError, "manifests"):
            bank.paired(self.root, 7, self.prices)

    def test_reject_duplicate_trials_and_opponent_changes(self):
        for field, value in (("classic_alt/main.lua", "control"), ("classic_lua/main.lua", "changed")):
            f = self.trial / "scripts/sources.json"
            src = {"classic_alt/main.lua": "candidate", "classic_lua/main.lua": "stock", field: value}
            f.write_text(json.dumps(dict(hashes=src)))
            with self.assertRaisesRegex(ValueError, "scripts"):
                bank.paired(self.root, 7, self.prices)

    def test_reject_mismatched_inputs_and_openings(self):
        for name, data, key in (("config", self.config, "exe"), ("config", self.config, "resources"),
                                ("economy", self.meta, "enemy_civ"),
                                ("economy", self.meta, "local_civ"),
                                ("economy", self.meta, "towns"), ("economy", self.meta, "upgrades")):
            f = self.trial / (name + ".json")
            original = f.read_text()
            f.write_text(json.dumps({**data, key: "different"}))
            with self.assertRaisesRegex(ValueError, key):
                bank.paired(self.root, 7, self.prices)
            f.write_text(original)

    def test_reject_incomplete_death_trace(self):
        f = self.trial / "game.log"
        original = f.read_text()
        for unit, reason in (("citizen", "worker"), ("spear", "army")):
            f.write_text(original.replace("unit=" + unit, "unit=pathpoint", 1))
            with self.assertRaisesRegex(ValueError, reason):
                bank.paired(self.root, 7, self.prices)


class ForageTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.log = Path(tmp.name) / "probe"
        self.rows = {i: dict(ms=30000*i, workers=6, gather_food=6, lost_citizens=0, buildings=2,
                             food=180 if i == 80 else 0) for i in range(81)}
        stub = patch.object(forage.duel, "read", return_value=(None, None, {1: self.rows}, None))
        stub.start()
        self.addCleanup(stub.stop)
        lines = ["EE-AI 180053 p1 next next.print forage start store=7 bush=8 at=77,79"]
        lines += [f"EE-AI {t} p1 next next.print forage moved=1 workers=6"
                  for t in range(301000, 2301000, 1000)]
        lines += [f"EE-AI {t} p1 - deposit unit={i} res=2 amount=15 store=7"
                  for t in (300000, 2302000, 2400000, 2400001) for i in range(6)]
        self.trace = "\n".join(lines)
        self.log.write_text(self.trace)

    def test_exclude_setup_and_events_outside_sample_window(self):
        data = forage.measure(self.log, "77,79")
        self.assertEqual((data["observations"], data["changed_tiles"]), (12000, 2000))
        self.assertEqual((data["complete_cycles"], data["mean_seconds"], data["credited_food"]), (6, 98, 180))

    def test_reject_invalid_comparisons(self):
        for before, after, reason in (("at=77,79", "at=77,80", "setup"), ("workers=6", "workers=5", "workforce"),
                                      ("2400000 p1", "2302000 p1", "repeated"), ("store=7", "store=8", "deposit")):
            self.log.write_text(self.trace.replace(before, after, 1))
            with self.assertRaisesRegex(ValueError, reason):
                forage.measure(self.log, "77,79")
        self.log.write_text(self.trace)
        self.rows[80]["food"] = 181
        with self.assertRaisesRegex(ValueError, "credited"):
            forage.measure(self.log, "77,79")


if __name__ == "__main__":
    unittest.main()
