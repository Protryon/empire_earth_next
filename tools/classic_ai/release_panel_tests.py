"""Small fixtures for paired release scoring without the game database."""
import io
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import release_panel as report


def game(seed, seat, result, end=1000, gap=1, role="prior", trajectory=None):
    return dict(seed=seed, seat=seat, result=result, end_ms=end, metal_90=gap, opponent=role,
                metal_120=None, metal_150=None,
                trajectory=trajectory or f"{seat}-{role}")


class ReleaseResults(unittest.TestCase):
    def test_declared_starting_resources_are_required_in_every_seat(self):
        def score(seed, presets, **kw):
            specs = dict.fromkeys(report.PRIOR_SLOTS)
            with patch.object(report, "settings", side_effect=[dict(resources=x) for x in presets]), \
                    patch.object(report, "game", return_value={"result": "error"}):
                return report.score_map(Path("."), specs, seed, {}, prior_only=True, **kw)

        low, high = ["low"] * 3, ["high"] * 3
        score(60601, low)
        score(60603, high)
        score(60603, low, resources="low")
        score(60601, high, resources="high")
        with self.assertRaisesRegex(ValueError, "resource preset"):
            score(60603, low)
        with self.assertRaisesRegex(ValueError, "expected low"):
            score(60603, high, resources="low")
        with self.assertRaisesRegex(ValueError, "expected high"):
            score(60601, low, resources="high")
        with self.assertRaisesRegex(ValueError, "settings"):
            score(60603, ["low", "low", "high"], resources="low")

    def test_one_margin_per_complete_map_and_cutoff(self):
        games = [game(1, 1, "win", 60000), game(1, 2, "loss", 60001),
                 game(2, 1, "loss"), game(2, 2, "loss"),
                 game(3, 1, "cap"), game(3, 2, "draw"),
                 game(4, 1, "error"), game(4, 2, "win"),
                 game(5, 2, "win"), game(5, 1, "win", role="anchor")]
        self.assertEqual(report.margins(games, "prior", 1), {1: 0.5, 2: -1, 3: 0})
        self.assertEqual(report.margins(games, "prior", 2), {1: 0, 2: -1, 3: 0})
        self.assertEqual(report.margins(games, "anchor", 2), {})
        with self.assertRaisesRegex(ValueError, "duplicate"):
            report.margins(games + [games[0]], "prior", 2)
        with self.assertRaisesRegex(ValueError, "opposing"):
            report.margins(games, "mirror", 2)

    def test_a_failed_opponent_excludes_both_seats_only_for_that_matchup(self):
        fail = dict(seed=7, seat=1, result="error", opponent="anchor", error="budget")
        cases = [fail, game(7, 2, "win", role="anchor"), game(7, 1, "loss", gap=0), game(7, 2, "win", gap=None)]
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "games.csv"
            report.write(path, cases)
            saved = report.read_games(path)
        self.assertEqual(report.complete(saved, "anchor"), [])
        prior = report.complete(saved, "prior")
        self.assertEqual(len(prior), 2)
        self.assertEqual([r["metal_90"] for r in prior], [0, None])
        self.assertEqual(report.margins(prior, "prior", 300), {7: 0})

    def test_two_full_seats_per_metric_and_mirror_player_two(self):
        games, effects = [], []
        for seed in (1, 2):
            for role, seat in (("mirror", 1), ("prior", 1), ("prior", 2)):
                row = game(seed, seat, "cap")
                row.update(opponent=role, metal_90=-99)
                for minute in report.PACE_MINUTES:
                    for name in ("workers", "army", "armed_land", "land_strength"):
                        row[f"{name}_{minute}"] = "2"
                        row[f"enemy_{name}_{minute}"] = "8"
                games.append(row)
            for seat in (1, 2):
                for policy in ("previous", "current"):
                    effects.append(dict(seed=str(seed), seat=str(seat), policy=policy, end_ms=str(row["end_ms"]),
                                        metal_90="3" if policy == "previous" else "4", carried_90="3",
                                        bonus_90="0" if policy == "previous" else "1", bronze_90="1",
                                        land_combat_deaths="0", naval="0", nonwood="4", military_exchange="-1",
                                        relative_military_exchange="0", relative_less_stored="", net_less_stored="2"))
        games[-1]["armed_land_75"] = ""
        values = dict(report.paired_metrics(games, effects))
        self.assertEqual(values["armed_land_75"]["maps"], 1)
        self.assertEqual(values["armed_land_75"]["previous"], 10)
        self.assertEqual(values["armed_land_75"]["mean"], -3)
        self.assertEqual(values["metal_90"]["mean"], 1)
        self.assertEqual(values["bonus_90"]["positive"], 2)
        self.assertEqual(values["relative_less_stored"]["maps"], 0)
        with self.assertRaisesRegex(ValueError, "duplicate"):
            dict(report.paired_metrics(games, effects + effects[:1]))
        effects[0]["end_ms"] = "1"
        with self.assertRaisesRegex(ValueError, "duration"):
            dict(report.paired_metrics(games, effects))

    def test_outcome_follows_the_policy_seat(self):
        for winners, second in [([1], "loss"), ([2], "win"), ([], "draw")]:
            self.assertEqual(report.outcome(dict(winners=winners, outcome="game-end"), 2), second)
        self.assertEqual(report.outcome(dict(outcome="time-cap"), 2), "cap")

    def test_sign_test_and_resampling_count_whole_maps(self):
        self.assertEqual(report.describe({}), {"maps": 0})
        self.assertIsNone(report.describe({1: 0})["p_sign"])
        self.assertEqual(report.sign_probability(1, 5), 14/64)
        data = dict(enumerate([1, 1, 0, 0, -0.5]))
        result = report.describe(data)
        self.assertEqual(report.describe(data), result)
        self.assertEqual([result[k] for k in ("mean", "median", "positive", "tied", "negative")],
                         [0.3, 0, 2, 2, 1])
        self.assertEqual((result["omit_low"], result["omit_high"]), (0.125, 0.5))
        self.assertEqual((result["lower"], result["upper"]), (-0.2, 0.8))

    def test_accuracy_ignores_repeated_trajectory_and_concluded_game(self):
        games = [game(1, 1, "win", trajectory="same"),
                 game(1, 2, "loss", trajectory="same", gap=-1),
                 game(2, 1, "loss"), game(2, 2, "win", gap=0), game(3, 1, "cap"),
                 game(3, 2, "error"), game(4, 2, "loss", gap=None), game(5, 1, "win", role="anchor")]
        self.assertEqual(report.accuracy(games, "prior", 90), dict(correct=1, wrong=1, tied=1, unknown=1))

    def test_flip_requires_both_outcomes_and_the_same_perspective(self):
        games = [game(i, 1, "win", role="mirror") for i in range(1, 7)]
        games.extend([game(1, 2, "win"), game(2, 2, "loss", gap=-1), game(3, 1, "win", gap=-1),
                      game(4, 2, "cap"), game(5, 1, "loss"), game(6, 1, "win", trajectory="1-mirror")])
        self.assertEqual(report.reversals(games, 90),
                         dict(correct_flip=1, stable=1, false_flip=1, unknown=1, missed_flip=1, identical=1))
        games[0]["metal_90"] = -1
        games[6]["metal_90"] = -2
        self.assertEqual(report.reversals(games, 90)["backwards_flip"], 1)

    def test_recent_metal_includes_only_receipts_between_the_two_samples(self):
        samples = {p: {i: dict(ms=30000*i, gathered=1000) for i in (160, 180)} for p in (1, 2)}
        lines = ["EE-AI 10 p2 cp start exp=deposits", "EE-AI 12 p1 - deposit res=5 amount=120",
                 "EE-GAME 4800000 p1 sample epoch=1", "EE-GAME 4800000 p2 sample epoch=1",
                 "EE-AI 4800000 p1 - deposit res=6 amount=30", "EE-AI 4890000 p2 - deposit res=5 amount=8",
                 "EE-AI 4900000 p2 - deposit res=3 amount=250", "EE-GAME 5400000 p1 sample epoch=1",
                 "EE-AI 5400000 p1 - deposit res=5 amount=110", "EE-GAME 5400000 p2 sample epoch=1"]
        self.assertEqual(report.recent_metal(lines, samples, 1, 90, 5500000), 22)
        self.assertEqual(report.recent_metal(lines, samples, 2, 90, 5500000), -22)
        self.assertIsNone(report.recent_metal(lines, samples, 2, 90, 5400000))
        samples[1][160]["ms"] += 4
        with self.assertRaisesRegex(ValueError, "clocks"):
            report.recent_metal(lines, samples, 2, 90, 5500000)

    def test_armed_land_count_comes_from_the_players_own_report(self):
        view = "EE-AI 3600999 p2 next next.view epoch=3 army=1/3870 threat=193180 | f=3150"
        none = "EE-AI 4500000 p2 next next.view epoch=4 army=0/0 threat=0"
        lines = ["EE-GAME 3600010 p2 sample epoch=3 army=8", view.replace("p2", "p1"),
                 view.replace("3600999", "3599999"), view, view.replace("3600999", "3601000"), none]
        self.assertEqual(report.armed_land(lines, 2, 5400000),
                         {60: (3600999, 1, 3870), 75: (4500000, 0, 0)})
        self.assertEqual(report.armed_land(lines, 2, 3600999), {})
        self.assertEqual(report.armed_land(lines[:2], 2, 5400000), {})
        with self.assertRaisesRegex(ValueError, "duplicate armed land"):
            report.armed_land([view, view], 2, 5400000)

    def test_credit_uses_receipts_before_the_sample_and_excludes_garrisons(self):
        load = "EE-AI 5400020 p2 - deposit unit=9 res=5 carried=15 amount=19 bonus=0.250 store=5"
        loss = "EE-AI 4100 p2 next next.death unit=citizen x=4 y=6 killer=1:ship:n | f=13"
        lines = [loss, loss.replace("next next", "cp unit"), loss.replace("x=4 y=6", "x=-10000 y=-10000"),
                 loss.replace(":n", ":s"), loss.replace("1:ship", "2:ship"), loss.replace("p2", "p1"),
                 "EE-GAME 5400000 p2 epoch to=3", load, load.replace("p2", "p1"),
                 "EE-GAME 5400020 p2 sample epoch=3", load.replace("res=5", "res=6"),
                 "EE-GAME 5430010 p2 sample epoch=3", loss.replace("4100", "5430010")]
        score = dict(sample_ms=5430010, deposited_gold=19, deposited_iron=19)
        self.assertEqual(report.worker_flow(lines, 2, score),
                         dict(metal_90=19, carried_90=15, bonus_90=4, bronze_90=1, bonus=8, naval=2))
        with self.assertRaisesRegex(ValueError, "iron"):
            report.worker_flow(lines, 2, dict(score, deposited_iron=0))
        with self.assertRaisesRegex(ValueError, "duplicate"):
            report.worker_flow([lines[9]] + lines, 2, score)
        with self.assertRaisesRegex(ValueError, "minute 90"):
            report.worker_flow(lines[:9]+lines[10:], 2, score)

    def test_end_before_90_is_unobserved_but_an_empty_sample_is_zero(self):
        lines = ["EE-GAME 5370050 p1 sample epoch=1", "EE-GAME 5400010 p1 epoch to=3",
                 "EE-GAME 5400050 p1 sample epoch=3"]
        score = dict(sample_ms=5370050, deposited_gold=0, deposited_iron=0)
        early = report.worker_flow(lines, 1, score)
        for field in ("metal_90", "carried_90", "bonus_90", "bronze_90"):
            self.assertIsNone(early[field])
        self.assertEqual(report.worker_flow(lines, 1, dict(score, sample_ms=5400050)),
                         dict(metal_90=0, carried_90=0, bonus_90=0, bronze_90=0, bonus=0, naval=0))
        with self.assertRaisesRegex(ValueError, "common census"):
            report.worker_flow(lines, 1, dict(score, sample_ms=5400051))

    def test_subtract_all_stock_growth_before_pricing_losses(self):
        score = dict(deposited=150, enemy_deposited=350, military_cost=20, enemy_military_cost=30,
                     stored=50, enemy_stored=250)
        self.assertEqual(report.exchange_less_stored(score), 10)
        self.assertIsNone(report.exchange_less_stored(dict(score, stored=150)))

    def test_stranded_duration_resets_on_recovery(self):
        rows = [dict(ms=i*30000, workers=w, buildings=b, boats=2)
                for i, (w, b) in enumerate([(0, 0), (1, 0), (0, 0), (0, 1), (0, 0), (0, 0)])]
        self.assertEqual(report.stranded([]), 0)
        self.assertEqual(report.stranded(rows[:4]), 0)
        self.assertEqual(report.stranded(rows), 30000)

    def test_check_preset_and_all_staged_bytes_even_for_the_mirror(self):
        with tempfile.TemporaryDirectory() as work:
            root = Path(work)
            scripts = root / "scripts"
            scripts.mkdir()
            (scripts / "lib.lua").write_text("return 1")
            spec = {"main.lua": "a"}, None, report.manifest(scripts)
            cfg = dict(common=spec[0], candidate=None, seeds=[4], seconds=18000, civ=None,
                       opponent_civ=None, local_player_limits=False, switches={"EE_AI_EXP": "deposits,spending"})
            (root / "config.json").write_text(json.dumps(cfg))
            report.settings(root, 4, 1, spec)
            for seed, seat in ((5, 1), (4, 2)):
                with self.assertRaisesRegex(ValueError, "settings"):
                    report.settings(root, seed, seat, spec)
            (scripts / "lib.lua").write_text("return 2")
            with self.assertRaisesRegex(ValueError, "staged"):
                report.settings(root, 4, 1, spec)


class ArchivedGames(unittest.TestCase):
    @staticmethod
    def bundle(name, link=False):
        data = io.BytesIO()
        with tarfile.open(mode="w", fileobj=data) as out:
            info = tarfile.TarInfo(name)
            if link:
                info.type = tarfile.SYMTYPE
                info.linkname = "log"
            else:
                info.size = 2
            out.addfile(info, io.BytesIO(b"ok"))
        data.seek(0)
        return data

    def test_missing_anchor_module_uses_release_bytes_after_checkout_changes(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            ai = root / "ai"
            base = ai / "classic_lua"
            for folder in (base, root / "current", root / "anchor"):
                folder.mkdir(parents=True)
                (folder / "main.lua").write_text(f"-- {folder.name}")
            (ai / "ais.json").write_text('{"ais": [{"id": "classic_lua"}]}')
            (base / "strategy.lua").write_text("-- newer")
            frozen = root / "current" / "strategy.lua"
            frozen.write_text("-- at release")
            with patch.object(report.duel.pair, "AI", ai):
                common, current, scripts = report.expected(root, "anchor", 1)
            self.assertNotIn("strategy.lua", common)
            self.assertEqual(scripts["classic_lua/strategy.lua"], current["strategy.lua"])
            self.assertEqual(scripts["classic_lua/main.lua"], common["main.lua"])
            self.assertEqual(scripts["classic_alt/main.lua"], current["main.lua"])

    def test_reject_wrong_slot_parent_and_link(self):
        with tempfile.TemporaryDirectory() as tmp:
            for path in ("1-mirror/log", "1-prior/../wrong/log", "1-prior/link"):
                with self.subTest(path=path), self.assertRaisesRegex(ValueError, "unexpected entry"):
                    report.unpack_game(self.bundle(path, path.endswith("link")), "1-prior", Path(tmp))
            self.assertEqual(list(Path(tmp).iterdir()), [])

    def test_keep_original_directories_and_reject_mixed_inputs(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "1-prior").mkdir()
            with report.map_folder(root) as plain:
                self.assertEqual(plain, root)
            (root / "1-prior.tar.zst").touch()
            with self.assertRaisesRegex(ValueError, "mixed"), report.map_folder(root):
                self.fail("ambiguous games were scored")

    @unittest.skipUnless(shutil.which("zstd"), "compressed fixture requires zstd")
    def test_unpack_five_slots_and_clean_up_on_exit(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for seat, role in report.SLOTS:
                name = f"{seat}-{role}"
                payload = self.bundle(f"{name}/log").getvalue()
                data = subprocess.check_output(["zstd", "-cq"], input=payload)
                (root / f"{name}.tar.zst").write_bytes(data)
            with report.map_folder(root) as games:
                for seat, role in report.SLOTS:
                    self.assertEqual((games / f"{seat}-{role}/log").read_bytes(), b"ok")
            self.assertFalse(games.exists())
            (root / "2-anchor.tar.zst").unlink()
            with self.assertRaisesRegex(ValueError, "missing game"), report.map_folder(root):
                self.fail("incomplete map was scored")
            (root / "1-anchor.tar.zst").unlink()
            with report.map_folder(root, prior_only=True) as games:
                self.assertEqual(sorted(p.name for p in games.iterdir()), ["1-mirror", "1-prior", "2-prior"])
            (root / "2-prior.tar.zst").unlink()
            with self.assertRaisesRegex(ValueError, "missing game"), report.map_folder(root, prior_only=True):
                self.fail("missing second seat was scored")


class Attribution(unittest.TestCase):
    ticks = [b"hash ms=1 ok", b"hash ms=1100 ok"]
    hire = "EE-AI 1000 p1 next next.cmd train n=1 a=1074 result=ok | f=200"

    def test_repeat_can_supply_only_the_missing_control_coordinate(self):
        order = "EE-AI 1000 p1 next next.cmd build n=1 a=47 b=102 first=17 result=ok | f=200\n"
        site = "EE-AI 1000 p1 next next.print classic_lua tower.place id=102 site=95,56 | f=200\n"
        after = "EE-AI 1010 p2 sample epoch=3\n"
        with tempfile.TemporaryDirectory() as tmp:
            base, replay = (Path(tmp) / name for name in ("old", "marked"))
            for path in (base, replay):
                path.mkdir()
                (path / "ticks").write_bytes(b"CT 1 ms=1100 recorded\n")
            (base / "game.log").write_text(order + after)
            (replay / "game.log").write_text(order + site + after)
            extra = report.tower_receipts(base, replay)
            self.assertEqual(extra, [site])
            logs = [[order, after, *extra], [order, site.replace("95,56", "95,55")]]
            ms, orders = report.first_order(logs, 1, 1100)
            self.assertEqual(ms, 1000)
            self.assertTrue(orders[0].endswith(" site=95,56"))
            self.assertTrue(orders[1].endswith(" site=95,55"))
            self.assertEqual((base / "game.log").read_text(), order + after)
            for log in (site + order, order + site * 2, order + site.replace("p1", "p2"),
                        order + site.replace("1000", "1001"), order + site.replace("id=102", "id=103")):
                with self.subTest(log=log), self.assertRaisesRegex(ValueError, "matching accepted build"):
                    (replay / "game.log").write_text(log + after)
                    report.tower_receipts(base, replay)
            (base / "game.log").write_text(order + site + after)
            (replay / "game.log").write_text(order + site + after)
            self.assertEqual(report.tower_receipts(base, replay), [])

    def test_reject_drift_in_control_replay(self):
        record = b"EE-AI 1000 p1 next next.cmd build n=1 a=47 b=102 first=17 result=ok\n"
        site = b"EE-AI 1000 p1 next next.print classic_lua tower.place id=102 site=95,56\n"
        tick = b"CT 1 ms=1100 recorded\n"
        with tempfile.TemporaryDirectory() as tmp:
            base, replay = (Path(tmp) / name for name in ("old", "marked"))
            base.mkdir()
            replay.mkdir()
            (base / "ticks").write_bytes(tick)
            (base / "game.log").write_bytes(record)
            for ticks, log in ((tick + b"extra", record + site), (tick, site),
                               (tick, record + record), (tick, record.replace(b"17", b"18") + site),
                               (tick, record + site.replace(b"next.print", b"next.cmd")),
                               (tick, record + site.replace(b"site=95,56", b"site=95"))):
                with self.subTest(ticks=ticks, log=log), self.assertRaisesRegex(ValueError, "tower replay"):
                    (replay / "ticks").write_bytes(ticks)
                    (replay / "game.log").write_bytes(log)
                    report.tower_receipts(base, replay)

    def test_training_site_is_part_of_an_accepted_build(self):
        order = "EE-AI 1000 p1 next next.cmd build n=1 a=64 b=106 first=17 result=ok | f=200"
        note = "EE-AI 1000 p1 next next.print classic_lua trainer.site id=106 class=b_stable at=51,42 home=35,24 worker=17"
        moved = note.replace("51,42", "36,39")
        logs = [[order, note], [order, moved]]
        tick = [self.ticks[0], b"hash ms=1100 changed"]
        ms, _, _, commands = report.first_change(logs, [self.ticks, tick], 1, 1100)
        self.assertEqual(ms, 1000)
        self.assertTrue(commands[0].endswith(" site=51,42"))
        self.assertTrue(commands[1].endswith(" site=36,39"))
        for absent in ("", moved.replace("1000", "1010"), moved.replace("p1", "p2"),
                       moved.replace("106", "107"), note.replace("worker=17", "worker=19")):
            self.assertIsNone(report.first_order([[order, note], [order, absent]], 1, 1100)[0])
        refused = order.replace("ok", "failed")
        self.assertIsNone(report.first_order([[refused, note], [refused, moved]], 1, 1100)[0])
        with self.assertRaisesRegex(ValueError, "duplicate trainer"):
            report.first_order([[order, note, moved], [order, moved]], 1, 1100)

    def test_tower_placement_can_change_with_the_same_builder_and_id(self):
        order = "EE-AI 1000 p1 next next.cmd build n=1 a=47 b=102 first=17 result=ok | f=200"
        first = "EE-AI 1000 p1 next next.print classic_lua tower.outpost id=102 mine=15 site=41,43 workers=1 | f=200"
        second = first.replace("41,43", "45,48")
        tick = [self.ticks[0], b"hash ms=1100 changed"]
        logs = [[order, first], [order, second]]
        ms, kind, _, commands = report.first_change(logs, [self.ticks, tick], 1, 1100)
        self.assertEqual((ms, kind), (1000, "other"))
        self.assertTrue(commands[0].endswith(" site=41,43"))
        self.assertTrue(commands[1].endswith(" site=45,48"))
        plain = "EE-AI 1000 p1 next next.print classic_lua tower.place id=102 site=41,43 | f=200"
        self.assertEqual(report.first_order([[order, plain], [order, second]], 1, 1100), (ms, commands))
        claim = "EE-AI 1000 p1 next next.print classic_lua tower.claim id=102 mine=15 kind=iron patch=41,45 site=41,43 builder=17"
        self.assertEqual(report.first_order([[order, claim], [order, second]], 1, 1100), (ms, commands))
        self.assertIsNone(report.first_order([[order, plain], [order, first]], 1, 1100)[0])
        with self.assertRaisesRegex(ValueError, "duplicate tower"):
            report.first_order([[order, plain, first], [order, second]], 1, 1100)
        with self.assertRaisesRegex(ValueError, "opponent"):
            report.first_change(logs, [self.ticks]*2, 2, 1100)
        for note in ("", second.replace("1000", "1001"), second.replace("102", "103"),
                     second.replace("p1", "p2"), first.replace("workers=1", "workers=2")):
            with self.subTest(note=note):
                self.assertIsNone(report.first_change([[order, first], [order, note]], [self.ticks]*2, 1, 1100)[0])
        with self.assertRaisesRegex(ValueError, "duplicate"):
            report.first_change([[order, first], [order, first, second]], [self.ticks]*2, 1, 1100)

    def test_worker_minutes_exclude_the_stop_sample_and_require_a_full_interval(self):
        timeline = {i: dict(ms=i*30000+50, workers=i, army=8, epoch=3) for i in range(24)}
        self.assertEqual(report.worker_sample(timeline, 60050),
                         dict(worker_minutes=115.0, workers=21, army=8, epoch=3))
        self.assertEqual(report.worker_sample(timeline, 60051)["worker_minutes"], 125.0)
        del timeline[11]
        with self.assertRaisesRegex(ValueError, "census"):
            report.worker_sample(timeline, 60051)

    def test_only_accepted_citizen_orders_in_the_window(self):
        lines = [self.hire.replace("1000", "999"), self.hire.replace("ok", "failed"),
                 self.hire.replace("1074", "234"), self.hire.replace("p1", "p2"),
                 *[self.hire.replace("1000", "15000")] * 2, self.hire.replace("1000", "61000")]
        self.assertEqual(report.hire_summary(lines, 1, 1000, 120000), dict(next_hire_ms=14000, orders_1=2))
        self.assertEqual(report.hire_summary(lines, 1, 1000, 15000), dict(next_hire_ms=None, orders_1=0))

    def test_delayed_hiring_is_distinct_from_a_new_payment(self):
        for logs, kind in (([[], [self.hire]], "hire"), ([[self.hire], []], "prior_hire")):
            order = self.hire.split("next.cmd ")[1].split(" |")[0]
            expected = tuple(order if lines else "" for lines in logs)
            self.assertEqual(report.first_change(logs, [self.ticks]*2, 1, 1100), (1000, kind, (), expected))
        same = [[self.hire]] * 2
        self.assertEqual(report.first_change(same, [self.ticks]*2, 1, 1100), (None, "same", (), ("", "")))
        with self.assertRaisesRegex(ValueError, "opponent"):
            report.first_change([[], [self.hire]], [self.ticks]*2, 2, 1100)
        with self.assertRaisesRegex(ValueError, "before"):
            report.first_change([[], [self.hire]], [self.ticks, [b"hash ms=1 bad"]], 1, 1100)

    def test_optional_promotion_counts_only_its_own_orders_and_known_citizens(self):
        lines = [
            "EE-AI 1000 p1 next next.print classic_lua town.copper store=10 workers=7",
            "EE-AI 1000 p1 next next.cmd garrison n=1 a=100 first=5 result=ok",
            "EE-AI 1000 p1 next next.cmd garrison n=1 a=10 first=2 result=failed",
            "EE-AI 1000 p1 next next.cmd garrison n=2 a=10 first=3 result=ok",
            "EE-AI 1000 p1 next next.garrison_fill id=10 n=3 done=1",
            "EE-AI 1001 p1 next next.garrison_fill id=11 n=4 done=1",
            "EE-AI 1001 p1 next next.garrison_fill id=10 n=3 done=0",
            "EE-AI 1002 p1 next next.death unit=citizen x=1 y=2 id=3 killer=2:archer:s",
            "EE-AI 1003 p1 next next.cmd garrison n=1 a=10 first=4 result=ok",
            "EE-AI 1003 p1 next next.print classic_lua promote.wait id=10",
            "EE-AI 1004 p1 next next.death unit=citizen x=-10000 y=-10000 id=4 killer=2:archer:s",
            "EE-AI 121000 p1 next next.cmd garrison n=1 a=10 first=6 result=ok",
        ]
        self.assertEqual(report.copper_crew(lines, 1, 121000),
                         dict(copper_start=1000, copper_store="10", copper_sent=3, copper_known=2,
                              copper_grants=3, copper_lost=1, copper_off_map=1, copper_wait_ms=3))
        self.assertIsNone(report.copper_crew(lines, 2, 121000)["copper_start"])
        self.assertIsNone(report.copper_crew(lines, 1, 120999)["copper_sent"])

    def test_copper_marker_requires_a_matching_first_accepted_order(self):
        prefix = "EE-AI 1000 p1 next next."
        move = prefix + "cmd garrison n=1 a=19 b=0 result=ok | f=1"
        pick = prefix + "print classic_lua town.copper store=19 workers=8 | f=1"

        def kind(note, order=move):
            return report.first_change([[], [note, order]], [self.ticks]*2, 1, 1100)[1]

        self.assertEqual(kind(pick), "copper")
        self.assertEqual(kind(pick.replace("19", "191")), "other")
        self.assertEqual(kind(pick.replace("p1", "p2")), "other")
        self.assertEqual(kind(pick, move.replace("ok", "refused")), "other")

    def test_first_farm_move_and_other_commands_in_the_same_update(self):
        ids = (42, 43)
        digest = report.crew_step.cover.retreat_audit.fingerprint(ids)
        prefix = "EE-AI 1000 p1 next next."
        move = prefix + f"cmd move a=1 b=2 ids={digest} first=42 n=2 result=ok | f=1"
        pull = prefix + "print classic_lua fields.pull at=5,7 to=1,2 ids=42,43 | f=1"

        def first(*lines):
            return report.first_change([[], lines], [self.ticks]*2, 1, 1100)[1:3]

        self.assertEqual(first(move, pull), ("farm", ids))
        self.assertEqual(first(move.replace("a=1", "a=9"), move, pull), ("other", ()))
        self.assertEqual(first(move, pull.replace("p1", "p2")), ("other", ()))
        for broken in (pull.replace("1,2", "3,4"), pull.replace("42,43", "43,42")):
            with self.assertRaisesRegex(ValueError, "receipt"):
                first(move, broken)

    def test_garrison_and_partial_follow_up(self):
        lines = ["EE-AI 1001 p1 - deposit unit=42 res=3 amount=15",
                 "EE-AI 1002 p1 - deposit unit=42 res=2 amount=30",
                 "EE-AI 1003 p1 next next.death unit=citizen id=42 killer=2:archer:s x=-10000 y=-10000",
                 "EE-AI 61000 p1 next next.death unit=citizen id=43 killer=2:archer:s x=50 y=7",
                 "EE-AI 301000 p1 - deposit unit=44 res=3 amount=15"]
        rows = report.crew_windows(lines, 1, 1000, 301000, (42, 43, 44))
        self.assertEqual(rows, dict(crew_dead_1=0, crew_dead_5=1, crew_dead_10=None, crew_lost_5=1,
                                    crew_off_map_5=1, crew_wood_5=15, crew_nonwood_5=30))
        self.assertIsNone(report.crew_windows(lines, 1, 1000, 300999, (42,))["crew_lost_5"])
        self.assertIsNone(report.crew_windows(lines, 1, None, 301000, ())["crew_dead_1"])

    def test_match_the_first_order_to_the_named_crew(self):
        ids = (42, 43)
        digest = report.crew_step.cover.retreat_audit.fingerprint(ids)
        prefix = "EE-AI 1000 p1 next next."
        move = prefix + f"cmd move a=1 b=2 ids={digest} first=42 n=2 result=ok | f=1"
        pull = prefix + "print classic_lua cutters.pull ids=42,43 n=2 home=1,2 foes=7 nearby=4 | f=1"
        orders = ("", move.split("next.cmd ")[1].split(" |")[0])
        self.assertEqual(report.first_change([[], [move, pull]], [self.ticks]*2, 1, 1100),
                         (1000, "crew", ids, orders))
        self.assertEqual(report.first_change([[], [move]], [self.ticks]*2, 1, 1100),
                         (1000, "other", (), orders))
        with self.assertRaisesRegex(ValueError, "receipt"):
            report.first_change([[], [move.replace("a=1", "a=5"), pull]], [self.ticks]*2, 1, 1100)


if __name__ == "__main__":
    unittest.main()
