"""Local-seat coverage without an installed game or a private log."""
import argparse
from contextlib import redirect_stderr, redirect_stdout
import io
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import local_duel as duel


def example():
    rows = [
        "EE-GAME 0 p0 start map=Continental size=1 difficulty=1 players=3 seed=7 local=1",
        "EE-GAME 0 p1 player kind=computer civ=- engine=classic_alt",
        "EE-GAME 0 p2 player kind=computer civ=Rome engine=classic_lua personality=balanced cheats=none",
        "EE-AI 56 p2 next next.sites claimed=2 0:4:1:6:0:5:0:0:0 | f=500",
        "EE-GAME 1200 p1 order verb=train target=33:b_capitol:p1@12,34 class=citizen",
        "EE-GAME 30000 p1 civ name=Custom upgrades=x,y",
        "EE-GAME 30000 p1 epoch to=1",
    ]
    for ms in (56, 30000, 60032, 64600):
        for seat in (1, 2):
            rows.append(f"EE-GAME {ms} p{seat} sample epoch=0 citizens=7 boats=1 idle=0 gather=3/1/1/0/1 "
                        "army=1 buildings=3 towers=2 stock=500/400/630/0/0 got=5/4/3/2/1 lost=1/2/0 "
                        "value=42 strength=7 result=0")
    return "\n".join([*rows, "EE-GAME 64600 p0 end", ""])


class LocalDuelTests(unittest.TestCase):
    def test_check_both_players_in_order_ignoring_sim_hashes(self):
        first = b"EE-AI 26 p2 next next.cmd move result=ok\n"
        second = b"EE-AI 26 p1 combat hit source=5 victim=11 hp=1\n"
        last = b"EE-AI 38 p2 cp unit.death unit=prophet\n"
        rows = [first, second, last]
        log = [b"EE-GAME 0 p0 start\n", *rows, b"EE-GAME 45 p0 end\n"]
        trace = [b"debugstring EE-AI 17 p0 sim hash pt=15\n",
                 *(b"debugstring "+r.replace(b"\n", b"\r\n") for r in rows)]
        duel.verify_player_events(log, trace)
        for bad in ([first, second[:20]+last], [first, last], rows[:-1], rows+[last],
                    [second, first, last], [first, second.replace(b"hp=1", b"hp=2"), last]):
            with self.assertRaisesRegex(ValueError, "player event"):
                duel.verify_player_events(bad, trace)
        for missing in ([], [second]):
            with self.assertRaisesRegex(ValueError, "both Classic"):
                duel.verify_player_events(missing, missing)

    def test_first_tick_after_loading_keeps_deposits_before_either_ai_turn(self):
        load = b"debugstring EE-AI 0 p1 next next.load bytes=20 memory=8 hash=xx |\n"
        deposit = b"EE-AI 276180 p2 - deposit unit=33554445 res=2 amount=15\n"
        trace = [load, b"debugstring " + deposit]
        duel.verify_player_events([deposit], trace, resumed=True)
        with self.assertRaisesRegex(ValueError, "player event 1"):
            duel.verify_player_events([], trace, resumed=True)
        with self.assertRaisesRegex(ValueError, "player event 2"):
            duel.verify_player_events([deposit], [*trace, load], resumed=True)

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.out = Path(tmp.name)
        self.reference = self.out / "old.log"
        self.reference.write_text(example().replace(" upgrades=x,y", ""))
        self.log = self.out / "game.log"
        self.log.write_text(example())
        (self.out / "opening").write_text("TOWN 1 1 units=1 hull=12,34 \nTOWN 2 2 units=1 hull=55,66 \n")

    def test_cumulative_deposits_exclude_starting_stock_and_final_partial_interval(self):
        _, players, samples, epochs = duel.read(self.log)
        self.assertEqual(players[1]["upgrades"], "x,y")
        self.assertEqual(epochs[1][1], 30000)
        self.assertEqual(len(samples[1]), 3)
        row = samples[1][2]
        self.assertEqual([row[r] for r in duel.RESOURCES], [15, 12, 9, 6, 3])
        self.assertEqual((row["gathered"], row["stock"], row["workers"], row["working"]), (45, 1530, 6, 6))
        self.assertEqual((row["economy"], row["gather_food"]), (1572, 3))
        self.assertEqual((row["lost_citizens"], row["lost_army"]), (3, 6))
        self.assertIsNone(samples[1][0]["income_per_gatherer_minute"])
        self.assertEqual((row["gatherer_minutes"], row["income_per_gatherer_minute"]), (5.998, 7.503))

    def test_legacy_reference_checks_sites_without_fabricating_perks(self):
        with redirect_stdout(io.StringIO()):
            meta = duel.compare(self.out, self.reference)
        self.assertTrue(meta["checked_capital"] and meta["checked_sites"] and meta["same_enemy_civ"])
        self.assertEqual((meta["local_civ"], meta["enemy_civ"]), ("Custom", "Rome"))
        self.assertFalse(meta["checked_upgrades"])
        self.assertEqual(meta["last_seconds"], 60)
        self.assertEqual(len((self.out / "economy.csv").read_text().splitlines()), 13)

    def test_reject_unmatched_reference(self):
        for before, after, why in [
                ("seed=7", "seed=8", "settings"),
                ("500/400/630", "400/500/630", "stock"),
                ("p1@12,34", "p1@34,12", "town"),
                ("claimed=2", "claimed=1", "sites"),
                ("upgrades=x,y", "upgrades=x,z", "upgrades"),
                ("personality=balanced", "personality=other", "personality"),
                ("EE-GAME 56", "EE-GAME 62", "tick")]:
            with self.subTest(why=why):
                self.reference.write_text(example().replace(before, after))
                with self.assertRaisesRegex(ValueError, why):
                    duel.compare(self.out, self.reference)

    def test_incomplete_samples_break_comparison(self):
        for broken in (example().replace("30000 p1 sample", "30000 p1 missing"),
                       example().replace("60032", "90032").replace("64600", "94600")):
            self.log.write_text(broken)
            with self.assertRaisesRegex(ValueError, "sample"):
                duel.read(self.log)

    def test_reject_same_enemy_name_with_a_different_purchase(self):
        self.reference.write_text(example() + "EE-GAME 64600 p2 civ name=Rome upgrades=other\n")
        with self.assertRaisesRegex(ValueError, "p2 upgrades"):
            duel.compare(self.out, self.reference)

    def test_default_custom_and_premade_local_civilizations(self):
        parser = argparse.ArgumentParser()
        duel.add_civilization(parser)
        parser.set_defaults(seed=7, exe=self.out / "ee-sim", seconds=60, data="", opponent_civ="Rome")
        with self.assertRaises(SystemExit), redirect_stderr(io.StringIO()):
            parser.parse_args(["--random-civ", "--civ", "foo.civ"])
        for flags, path in (([], duel.DEFAULT_CIV), (["--civ", "other.civ"], Path("other.civ")),
                            (["--random-civ"], None), (["--resources", "high"], duel.DEFAULT_CIV)):
            with (self.subTest(flags=flags), patch.object(duel.sim, "STAGES", self.out),
                  patch.object(duel.sim, "stage_tree"), patch.object(duel.sim, "data_tree"),
                  patch.object(duel.sim, "command") as command, patch.object(duel.subprocess, "run"),
                  patch.object(duel.copper, "read_result")):
                duel.simulate(parser.parse_args(flags), self.out, self.out / "scripts")
                argv = command.call_args.args[2]
                expected = "High" if "high" in flags else "Low"
                self.assertEqual(argv[argv.index("--lobby") + 1], f"181=Standard - {expected}")
                self.assertEqual(argv[argv.index("--opponent-civ") + 1], "Rome")
                self.assertEqual(argv[argv.index("--local-ai") + 1], "classic_alt")
                if path is None:
                    self.assertNotIn("--local-civ", argv)
                else:
                    self.assertEqual(argv[argv.index("--local-civ") + 1], str(path.resolve()))

    def test_fixture_epoch_and_test_spawns_are_per_game(self):
        args = argparse.Namespace(seed=7, exe=self.out / "ee-sim", seconds=180, data="", opponent_civ=None, civ=None)
        with (patch.object(duel.sim, "STAGES", self.out), patch.object(duel.sim, "stage_tree"),
              patch.object(duel.sim, "data_tree"), patch.object(duel.sim, "command") as command,
              patch.object(duel.copper, "game_env", side_effect=lambda scripts: {}),
              patch.object(duel.subprocess, "run") as run, patch.object(duel.copper, "read_result")):
            duel.simulate(args, self.out, self.out / "scripts", start_epoch=3, test_spawn=True)
            self.assertIn("183=#3", command.call_args.args[2])
            self.assertEqual(run.call_args.kwargs["env"]["EE_AI_TEST_SPAWN"], "1")
            duel.simulate(args, self.out, self.out / "scripts")
            self.assertNotIn("183=#3", command.call_args.args[2])
            self.assertNotIn("EE_AI_TEST_SPAWN", run.call_args.kwargs["env"])

    def test_incumbent_applies_to_both_seats_before_the_candidate(self):
        with (patch.object(sys, "argv", ["local_duel", str(self.out), "--seed", "7", "--incumbent", "old",
                                       "--candidate", "trial", "--candidate-seat", "2"]),
              patch.object(duel, "play") as play):
            duel.main()
        self.assertEqual(play.call_args.kwargs["common"], Path("old"))
        self.assertEqual(play.call_args.args[0].candidate, Path("trial"))
        self.assertEqual(play.call_args.args[0].candidate_seat, 2)

    def test_player_limits_only_apply_to_local_clone(self):
        dest = self.out / "scripts"
        with redirect_stdout(io.StringIO()):
            duel.pair.prepare(dest, None, restrict_alt=True)
        manifest = json.loads((dest / "ais.json").read_text())
        entries = {item["id"]: item for item in manifest["ais"]}
        for field in ("sees_all", "fills_garrison"):
            self.assertFalse(entries["classic_alt"][field])
            self.assertTrue(entries["classic_lua"][field])
        start = "EE-AI 56 p1 cp start engine=classic_alt"
        self.log.write_text(start + "\nEE-AI 568 p2 cp start sees_all=1 fills_garrison=1\n")
        duel.check_player_limits(self.log)
        for line in ("", start + " sees_all=1", start + " fills_garrison=1"):
            self.log.write_text(line + "\n")
            with self.assertRaises(ValueError):
                duel.check_player_limits(self.log)

    def test_reuse_requires_a_complete_match_with_identical_inputs(self):
        previous = self.out / "old"
        config = dict(seconds=60, seeds=[7], exe="sim", civ=None)
        report = dict(game_ms=60056, outcome="time-cap", exit_code=0)
        for folder in (previous, self.out):
            (folder / "scripts").mkdir(parents=True)
            for name in ("ais.json", "sources.json", "main.lua"):
                (folder / "scripts" / name).write_text(name)
        (previous / "config.json").write_text(json.dumps(config))
        (previous / "report.json").write_text(json.dumps(report))
        for name in ("log", "trace", "opening", "game.log", "ticks"):
            (previous / name).write_text("from prior match")
        self.assertIsNone(duel.reuse_game(self.out, config, [previous]))
        (previous / "economy.json").write_text("{}")
        for key, change in (("seeds", [8]), ("exe", "other"), ("civ", "spears"), ("seconds", 90),
                            ("local_player_limits", True), ("switches", {"EE_AI_EXP": "deposits"})):
            with self.subTest(field=key):
                self.assertIsNone(duel.reuse_game(self.out, {**config, key: change}, [previous]))
        for name in ("ais.json", "sources.json", "main.lua"):
            file = self.out / "scripts" / name
            file.write_text("changed")
            self.assertIsNone(duel.reuse_game(self.out, config, [previous]))
            file.write_text(name)
        (previous / "report.json").write_text(json.dumps(dict(report, game_ms=30000)))
        with self.assertRaisesRegex(ValueError, "time cap"):
            duel.reuse_game(self.out, config, [previous])
        (previous / "report.json").write_text(json.dumps(report))
        with redirect_stdout(io.StringIO()):
            reused = duel.reuse_game(self.out, config, [self.out / "unavailable", previous])
        self.assertEqual(reused, report)
        self.assertEqual(self.log.read_text(), "from prior match")
        self.assertFalse((self.out / "economy.json").exists())
        self.log.write_text("independent")
        self.assertEqual((previous / "game.log").read_text(), "from prior match")

    def test_replay_uses_actual_tick_and_checks_both_local_duel_seats(self):
        (self.out / "log").write_text("SAVE 0 requested at game ms 101 PT 15\n")
        (self.out / "ticks").write_text("CT 1 ms=101\nCT 2 ms=202 rng=a\n")
        (self.out / "trace").write_text(
            "EE-AI 101 p1 next next.save bytes=20 memory=8 hash=xx |\n"
            "EE-AI 101 p2 next next.save bytes=40 memory=9 hash=yy |\n")
        save = self.out / "100.sav"
        save.touch()
        (self.out / "scripts").mkdir()
        (self.out / "scripts/ais.json").write_text("{}")
        (self.out / "config.json").write_text("{}")
        original = dict(game_ms=202, outcome="time-cap", winners=[])

        def resume(args, folder, scripts, *, load):
            self.assertEqual((scripts, load), (self.out / "scripts", save))
            (folder / "game.log").touch()
            (folder / "ticks").write_text("LOADED ms=101 pt=15\nCT 1 ms=202 rng=a\n")
            (folder / "trace").write_text(
                "EE-AI 0 p1 next next.load bytes=20 memory=8 hash=xx script=classic_alt.main |\n"
                "EE-AI 0 p2 next next.load bytes=40 memory=9 hash=yy script=classic_lua.main |\n")
            if folder.name == "resume-97":
                with (folder / "trace").open("a") as trace:
                    trace.write("EE-AI 202 p1 - deposit unit=14 amount=15\n")
            return original

        with patch.object(duel, "simulate", side_effect=resume), redirect_stdout(io.StringIO()):
            duel.verify_checkpoints(None, self.out, original, [(100, save)])
            record = json.loads((self.out / "resume-100/verified.json").read_text())
            self.assertEqual((record["at_ms"], record["ticks"], record["save"]), (101, 1, duel.copper.digest(save)))
            with self.assertRaisesRegex(ValueError, "changed winners"):
                duel.verify_checkpoints(None, self.out, dict(original, winners=[1, 2]), [(99, save)])
            with self.assertRaisesRegex(ValueError, "missing checkpoint"):
                duel.verify_checkpoints(None, self.out, original, [(102, save)])
            with self.assertRaisesRegex(ValueError, "player event 1"):
                duel.verify_checkpoints(None, self.out, original, [(97, save)])
            self.assertFalse((self.out / "resume-97/verified.json").exists())
            (self.out / "trace").write_text((self.out / "trace").read_text().replace("hash=xx", "hash=zz"))
            with self.assertRaisesRegex(ValueError, "wrong scripts or AI memory"):
                duel.verify_checkpoints(None, self.out, original, [(98, save)])


if __name__ == "__main__":
    unittest.main()
