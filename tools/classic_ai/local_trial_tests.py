"""Check the save, opponent, elapsed window and score of a local tactic trial."""
from contextlib import redirect_stdout
import io
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import local_trial as trial
from local_duel_tests import example


class TrialTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.src = Path(tmp.name)
        self.control = self.src / "resume-90000"
        self.candidate = self.src / "candidate"
        self.config = dict(seeds=[7], seconds=150, verify_at_ms=[90000], exe="sim", overlay="data")
        (self.src / "config.json").write_text(json.dumps(self.config))
        (self.src / "checkpoint-90000.sav").write_text("save")
        (self.src / "scripts").mkdir()
        (self.src / "scripts/ais.json").write_text("{}")
        for out in (self.src, self.control, self.candidate):
            out.mkdir(exist_ok=True)
            (out / "report.json").write_text(json.dumps(dict(
                exit_code=0, outcome="time-cap", game_ms=154600, winners=[])))
            (out / "log").touch()
            game = example().replace("lost=1/2/0", "lost=0/0/0")
            for ms in (64600, 60032, 30000, 56):
                game = game.replace(f"EE-GAME {ms} ", f"EE-GAME {ms+90000} ")
            (out / "game.log").write_text(game)

    def test_restart_position_counts_replay_income_and_uses_game_time(self):
        with self.assertRaisesRegex(ValueError, "missing"):
            trial.duel.read(self.control / "game.log")
        rows = list(trial.score(self.control, self.candidate, 7, {}))
        self.assertEqual([row["policy"] for row in rows], ["control", "candidate"])
        for row in rows:
            self.assertEqual((row["first_sample_ms"], row["last_sample_ms"]), (90056, 150032))
            self.assertEqual((row["gathered"], row["seconds"]), (45, 150))
        log = self.candidate / "game.log"
        with self.assertRaisesRegex(ValueError, "matching sample"):
            log.write_text(log.read_text().replace("150032", "150033"))
            list(trial.score(self.control, self.candidate, 7, {}))
        with self.assertRaisesRegex(ValueError, "map or players"):
            log.write_text(log.read_text().replace("Rome", "other"))
            list(trial.score(self.control, self.candidate, 7, {}))

    def test_checkpoint_requires_verified_unmodified_source(self):
        def load():
            return trial.checkpoint(self.src, 90000, "sim", "data")

        save = self.src / "checkpoint-90000.sav"
        env = dict(exe="sim", overlay="data", seeds=[7], seconds=150)
        with (patch.object(trial.duel.copper, "configuration", return_value=env),
              patch.object(trial.duel.copper, "check_load"), patch.object(trial.duel.copper, "compare", return_value=42)):
            with self.assertRaisesRegex(ValueError, "verified checkpoint"):
                load()
            record = trial.duel.checkpoint_record(self.src, self.control, save, 90001, 42)
            (self.control / "verified.json").write_text(json.dumps(record))
            self.assertEqual(load()[3], record)
            env["switches"] = {"EE_AI_EXP": "other"}
            with self.assertRaisesRegex(ValueError, "switches"):
                load()
            del env["switches"]
            for path in (save, self.control / "game.log", self.src / "scripts/ais.json"):
                old = path.read_bytes()
                path.write_text("changed")
                with self.assertRaisesRegex(ValueError, "changed since verification"):
                    load()
                path.write_bytes(old)

    def test_shorter_trial_uses_common_samples_and_keeps_the_winner(self):
        log = self.candidate / "game.log"
        log.write_text("\n".join(line for line in log.read_text().splitlines() if " 150032 " not in line)
                       .replace("154600", "124600"))
        (self.candidate / "report.json").write_text(json.dumps(dict(
            exit_code=0, outcome="game-end", game_ms=124600, winners=[1])))
        rows = list(trial.score(self.control, self.candidate, 7, {}))
        self.assertEqual([row["result"] for row in rows], ["cap", "win"])
        for row in rows:
            self.assertEqual((row["last_sample_ms"], row["gathered"]), (120000, 30))

    def test_short_pilot_limit_uses_game_time_and_the_actual_load_time(self):
        loaded = {"at_ms": 91010}
        self.assertEqual(trial.trial_seconds(self.config, loaded, None), 150)
        self.assertEqual(trial.trial_seconds(self.config, loaded, 121), 121)
        self.assertEqual(trial.trial_seconds(self.config, loaded, 150), 150)
        for seconds in (0, 90, 91, 151):
            with self.assertRaisesRegex(ValueError, "--until-seconds"):
                trial.trial_seconds(self.config, loaded, seconds)

    def test_short_pilot_matches_through_the_cap_and_keeps_full_verification_strict(self):
        (self.src / "ticks").write_text(
            "CT 1 ms=90000 ai=0\nCT 2 ms=91000 ai=a\nCT 3 ms=92000 ai=b\nCT 4 ms=93000 ai=c\n")
        ticks = self.candidate / "ticks"
        ticks.write_text("CT 1 ms=91000 ai=a\nCT 2 ms=92000 ai=b\n")
        compare = trial.duel.copper.compare
        self.assertEqual(compare(self.src, self.candidate, allow_drift=True, trial_end_ms=92000), 2)
        with self.assertRaisesRegex(ValueError, "complete trace"):
            compare(self.src, self.candidate, trial_end_ms=92000)
        with self.assertRaisesRegex(ValueError, "ends"):
            compare(self.src, self.candidate)
        ticks.write_text("CT 1 ms=91000 ai=a\nCT 2 ms=92000 ai=x\n")
        self.assertEqual(compare(self.src, self.candidate, allow_drift=True, trial_end_ms=92000),
                         {"equal_ticks": 1, "fields": ["ai"]})
        ticks.write_text("CT 1 ms=91000 ai=a\n")
        with self.assertRaisesRegex(ValueError, "ends"):
            compare(self.src, self.candidate, allow_drift=True, trial_end_ms=92000)

    def test_pinned_checkpoint_requires_the_original_layers_and_seat(self):
        common, base = self.src / "common", self.src / "seat-two"
        common.mkdir()
        base.mkdir()
        (common / "main.lua").write_text("return 1")
        (base / "army.lua").write_text("return 2")
        self.config.update(common=trial.duel.pair.fingerprint(common), candidate=trial.duel.pair.fingerprint(base),
                           candidate_seat=2)
        (self.src / "config.json").write_text(json.dumps(self.config))
        save = self.src / "checkpoint-90000.sav"
        record = trial.duel.checkpoint_record(self.src, self.control, save, 90001, 42)
        (self.control / "verified.json").write_text(json.dumps(record))

        def load(incumbent=common, baseline=base, seat=2):
            return trial.checkpoint(self.src, 90000, "sim", "data", incumbent=incumbent, baseline=baseline, seat=seat)

        with (patch.object(trial.duel.copper, "configuration", return_value=dict(exe="sim", overlay="data")),
              patch.object(trial.duel.copper, "check_load"), patch.object(trial.duel.copper, "compare", return_value=42)):
            self.assertEqual(load()[3], record)
            with self.assertRaisesRegex(ValueError, "--incumbent"):
                load(incumbent=None)
            with self.assertRaisesRegex(ValueError, "--control"):
                load(baseline=None)
            with self.assertRaisesRegex(ValueError, "seat"):
                load(seat=1)
            (base / "army.lua").write_text("return 3")
            with self.assertRaisesRegex(ValueError, "--control"):
                load()

    def test_partial_trial_keeps_original_seat_modules_and_opponent(self):
        self.enterContext(redirect_stdout(io.StringIO()))
        common, base = self.src / "common", self.src / "seat-two"
        common.mkdir()
        base.mkdir()
        (common / "main.lua").write_text("return 1")
        (base / "army.lua").write_text("return 2")
        (base / "main.lua").write_text("return 3")
        (self.candidate / "main.lua").write_text("return 4")
        src, out = self.src / "pinned", self.src / "trial"
        trial.duel.pair.prepare(src, base, candidate_engine="classic_lua", common=common, restrict_alt=True)
        trial.stage(src, out, self.candidate, True, 2, incumbent=common, baseline=base)
        self.assertEqual((out / "classic_lua/main.lua").read_text(), "return 4")
        self.assertEqual((out / "classic_lua/army.lua").read_text(), "return 2")
        self.assertEqual((out / "classic_alt/main.lua").read_text(), "return 1")
        (self.candidate / "main.lua").write_text("return 3")
        with self.assertRaisesRegex(ValueError, "only a seat 2"):
            trial.stage(src, self.src / "same", self.candidate, True, 2, incumbent=common, baseline=base)

    def test_trial_changes_opponent_of_the_original_candidate(self):
        self.enterContext(redirect_stdout(io.StringIO()))
        common, base = self.src / "common", self.src / "control"
        common.mkdir()
        base.mkdir()
        (common / "main.lua").write_text("return 1")
        (base / "main.lua").write_text("return 2")
        (base / "econ.lua").write_text("return 3")
        (self.candidate / "siege.lua").write_text("return 4")
        for seat in (1, 2):
            frozen, tested = trial.duel.ENGINES[seat-1], trial.duel.ENGINES[2-seat]
            old, out = self.src / f"old{seat}", self.src / f"out{seat}"
            trial.duel.pair.prepare(old, base, candidate_engine=frozen, common=common)
            trial.stage(old, out, self.candidate, False, 3-seat, incumbent=common,
                        baseline=base, control_seat=seat)
            self.assertEqual(trial.duel.pair.fingerprint(out / frozen), trial.duel.pair.fingerprint(old / frozen))
            self.assertEqual((out / tested / "main.lua").read_text(), "return 1")
            self.assertEqual((out / tested / "siege.lua").read_text(), "return 4")
            self.assertEqual((out / tested / "econ.lua").read_bytes(), (old / tested / "econ.lua").read_bytes())
            with self.assertRaisesRegex(ValueError, "only a seat"):
                trial.stage(old, self.src / f"bad{seat}", self.candidate, False, 3-seat,
                            incumbent=common, baseline=base)

    def test_staging_only_changes_the_selected_seat(self):
        self.enterContext(redirect_stdout(io.StringIO()))
        original = self.src / "baseline"
        trial.duel.pair.prepare(original, None, restrict_alt=True)
        (self.candidate / "army.lua").write_text("return {}")
        trial.stage(original, self.src / "staged", self.candidate, True)
        other = self.src / "p2"
        trial.stage(original, other, self.candidate, True, seat=2)
        self.assertEqual((other / "classic_lua/army.lua").read_text(), "return {}")
        self.assertEqual((other / "classic_alt/army.lua").read_bytes(), (original / "classic_alt/army.lua").read_bytes())
        with self.assertRaisesRegex(ValueError, "manifest"):
            trial.stage(original, self.src / "different-limits", self.candidate, False)
        with self.assertRaisesRegex(ValueError, "identical"):
            trial.stage(original, self.src / "unchanged", trial.duel.pair.AI / "classic_lua", True)
        (original / "classic_lua/army.lua").write_text("changed")
        with self.assertRaisesRegex(ValueError, "classic_lua"):
            trial.stage(original, self.src / "other-opponent", self.candidate, True)


if __name__ == "__main__":
    unittest.main()
