"""Small fixtures for paired release scoring without the game database."""
import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import release_panel as report


def game(seed, seat, result, end=1000, gap=1, role="prior", trajectory=None):
    return dict(seed=seed, seat=seat, result=result, end_ms=end, metal_90=gap, opponent=role,
                metal_120=None, metal_150=None,
                trajectory=trajectory or f"{seat}-{role}")


class ReleaseResults(unittest.TestCase):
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


class Attribution(unittest.TestCase):
    ticks = [b"hash ms=1 ok", b"hash ms=1100 ok"]
    hire = "EE-AI 1000 p1 next next.cmd train n=1 a=1074 result=ok | f=200"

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
            self.assertEqual(report.first_change(logs, [self.ticks]*2, 1, 1100), (1000, kind, ()))
        same = [[self.hire]] * 2
        self.assertEqual(report.first_change(same, [self.ticks]*2, 1, 1100), (None, "same", ()))
        with self.assertRaisesRegex(ValueError, "opponent"):
            report.first_change([[], [self.hire]], [self.ticks]*2, 2, 1100)
        with self.assertRaisesRegex(ValueError, "before"):
            report.first_change([[], [self.hire]], [self.ticks, [b"hash ms=1 bad"]], 1, 1100)

    def test_match_the_first_order_to_the_named_crew(self):
        ids = (42, 43)
        digest = report.crew_step.cover.retreat_audit.fingerprint(ids)
        prefix = "EE-AI 1000 p1 next next."
        move = prefix + f"cmd move a=1 b=2 ids={digest} first=42 n=2 result=ok | f=1"
        pull = prefix + "print classic_lua cutters.pull ids=42,43 n=2 home=1,2 foes=7 nearby=4 | f=1"
        self.assertEqual(report.first_change([[], [move, pull]], [self.ticks]*2, 1, 1100), (1000, "crew", ids))
        self.assertEqual(report.first_change([[], [move]], [self.ticks]*2, 1, 1100), (1000, "other", ()))
        with self.assertRaisesRegex(ValueError, "receipt"):
            report.first_change([[], [move.replace("a=1", "a=5"), pull]], [self.ticks]*2, 1, 1100)


if __name__ == "__main__":
    unittest.main()
