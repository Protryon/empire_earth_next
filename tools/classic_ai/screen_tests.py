"""Guardrails for rapid Copper trials and measurement of economic decisions."""
import json
from pathlib import Path
import sys
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import screen
import screen_report
import pilot_metrics


class ScreenTests(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        self.bank = [dict(seed=n, copper_ms=1000*n+123, sha256=f"save-{n}") for n in (3, 8, 12)]
        self.verified = [dict(seed=r["seed"], start_ms=r["copper_ms"], sha256=r["sha256"],
                              candidate=None, verified_ticks=3) for r in self.bank]

    def test_limits_follow_each_copper_save(self):
        rows = screen.selection(self.bank, self.verified, [12, 3], 2, 133)
        self.assertEqual([(r["seed"], r["cap"]) for r in rows], [(12, 133), (3, 124)])
        for seeds, mins in [([], 1), ([3, 3], 1), ([88], 1), ([8], 0), ([8], 3)]:
            with self.assertRaises(ValueError):
                screen.selection(self.bank, self.verified, seeds, mins, 133)

    def test_mismatched_controls_do_not_pass(self):
        for changes in [dict(verified_ticks=None), dict(candidate=2), dict(sha256="other"), dict(start_ms=1)]:
            bad = [dict(self.verified[0], **changes)]
            with self.assertRaises(ValueError):
                screen.selection(self.bank, bad, [3], 1, 180)

    def test_replay_is_a_complete_prefix(self):
        short = self.root / "short"
        short.mkdir()
        (self.root / "ticks").write_text("CT 1 ms=10\nCT 2 ms=20\nCT 3 ms=30\n")
        trace = short / "ticks"
        trace.write_text("CT 1 ms=10\nCT 2 ms=20\n")
        self.assertEqual(screen.check_prefix(self.root, short, 3, 20), 2)
        with self.assertRaises(ValueError):
            screen.check_prefix(self.root, short, 4, 20)
        for bad in ["", "CT 1 ms=10\n", "CT 1 ms=20\n", "CT 1 ms=10\nCT 3 ms=20\n"]:
            trace.write_text(bad)
            with self.assertRaises(ValueError):
                screen.check_prefix(self.root, short, 3, 20)

    def test_bronze_save_precedes_the_first_transition_and_uses_its_own_cap(self):
        game = dict(seed=3, players={"2": {"bronze_ms": 19001}, "3": {"bronze_ms": 18012}})
        ticks = [(i + 1, {"ms": str(t)}) for i, t in enumerate((17033, 18012, 19001))]
        start = screen.before_bronze(game, ticks)
        self.assertEqual(start, 17033)
        self.assertEqual(screen.window_end(3, start, 1, 78), 78)
        with self.assertRaisesRegex(ValueError, "at least 78"):
            screen.window_end(3, start, 1, 77)
        game["players"]["3"]["bronze_ms"] = None
        self.assertEqual(screen.before_bronze(game, ticks), 18012)
        for short in (ticks[:-1], ticks[2:]):
            with self.assertRaisesRegex(ValueError, "no verified tick"):
                screen.before_bronze(game, short)
        game["players"]["2"]["bronze_ms"] = None
        with self.assertRaisesRegex(ValueError, "no verified tick"):
            screen.before_bronze(game, ticks)

    def test_timed_checkpoint_requires_both_sides_of_the_boundary(self):
        ticks = [(i, {"ms": str(t)}) for i, t in enumerate((59990, 60000, 119850, 120150))]
        self.assertEqual(screen.before_minute(4, ticks, 1), 59990)
        self.assertEqual(screen.before_minute(4, ticks, 2), 119850)
        for minute in (0, 1, 3):
            with self.assertRaises(ValueError):
                screen.before_minute(4, ticks[1:], minute)

    def test_cannot_extend_across_different_decision_times(self):
        base = self.root / "at120-15m-1-2-3"
        for key in ("15m-1-2", "at121-15m-1-2", "bronze-15m-1-2", "at120-15m-1-2"):
            path = self.root / key / "verified"
            path.mkdir(parents=True)
            (path / "results.json").write_text("[]")
            if key == "at120-15m-1-2":
                self.assertEqual(screen.extension(base, key, 15, []), path.parent)
            else:
                with self.assertRaises(ValueError):
                    screen.extension(base, key, 15, [])

    def test_bronze_control_must_match_orders_and_every_tick_at_the_cut(self):
        short = self.root / "short"
        short.mkdir()
        (self.root / "ticks").write_text("CT 1 ms=10\nCT 2 ms=20 inputs=2 oos=0000000a\nCT 3 ms=30\n")
        (short / "ticks").write_text("CT 1 ms=20 inputs=0 oos=00000008\n")
        cmd = "debugstring EE-AI {} p3 next next.cmd research result=ok reason=none | f=3\n"
        (self.root / "trace").write_text("".join(cmd.format(t) for t in (10, 15, 29)))
        (short / "trace").write_text(cmd.format(15))
        self.assertEqual(screen.check_prefix(self.root, short, 3, 20, after=10), 1)
        (short / "trace").write_text(cmd.format(16))
        with self.assertRaisesRegex(ValueError, "accepted orders"):
            screen.check_prefix(self.root, short, 3, 20, after=10)
        for line, end in (("CT 1 ms=30", 30), ("CT 1 ms=20 inputs=0 oos=00000009", 20)):
            (short / "ticks").write_text(line + "\n")
            with self.assertRaisesRegex(ValueError, "differs"):
                screen.check_prefix(self.root, short, 3, end, after=10)

    def test_multiple_policies_must_have_distinct_names(self):
        self.assertEqual(screen.candidates(["a=d", "b=e"]), {"a": Path("d"), "b": Path("e")})
        for specs in [["verified=d"], ["../b=d"], ["a=d", "a=b"], ["invalid"], ["a="]]:
            with self.assertRaises(ValueError):
                screen.candidates(specs)

    def test_accepted_order_timing_is_separate_from_world_checksums(self):
        first = b"debugstring EE-AI 140 p3 next next.cmd research n=1 a=1307 result=ok reason=none | f=3"
        failed = first.replace(b"result=ok", b"result=refused")
        orders = screen.accepted_orders([first])
        self.assertEqual(orders, screen.accepted_orders([failed, first.replace(b"f=3", b"f=8")]))
        self.assertNotEqual(orders, screen.accepted_orders([first.replace(b"140", b"180")]))

    def test_last_common_snapshot_captures_purchases_in_the_final_minute(self):
        def samples(*times):
            return dict(samples=[dict(game_ms=t) for t in times])

        data = [samples(0, 100, 110, 60000, 95000), samples(100, 110, 60000, 95000, 105000)]
        for series in screen.matched_samples(data, 0, 95000):
            self.assertEqual(series, samples(110, 95000)["samples"])
        data[1] = samples(100, 110, 60000, 97000)
        for series in screen.matched_samples(data, 0, 95000):
            self.assertEqual(series, samples(110, 60000)["samples"])
        with self.assertRaisesRegex(ValueError, "no common"):
            screen.matched_samples(data, 60000, 95000)

    def test_reports_keep_repeated_positions_in_their_own_windows(self):
        (self.root / "config.json").write_text('{"seconds":9000}')
        pilot = self.root / "screen/45m-54-57/mine"
        final = self.root / "mine"
        for p in (pilot, final):
            (p.parent / "verified").mkdir(parents=True)
            (p.parent / "verified/results.json").write_text("[]")
            p.mkdir()
            (p / "summary.csv").write_text("policy,positions\nmine,2\n")
            (p / "positions.csv").write_text("seat,policy\n2,verified\n2,mine\n3,verified\n3,mine\n")
        summaries, rows = screen_report.collect([pilot, final])
        self.assertEqual([r["window"] for r in summaries], ["45m-54-57", "final-9000s"])
        self.assertEqual(len(rows), 8)
        self.assertTrue(all(row["trial"] == "mine" for row in rows))
        with self.assertRaisesRegex(ValueError, "duplicate"):
            screen_report.collect([pilot, pilot])
        with self.assertRaisesRegex(ValueError, "candidate"):
            screen_report.collect([pilot.parent / "verified"])
        (pilot / "positions.csv").write_text("seat,policy\n2,mine\n")
        with self.assertRaisesRegex(ValueError, "inconsistent"):
            screen_report.collect([pilot])

    def test_extend_only_unchanged_scripts_in_this_bank_and_window(self):
        old, new = self.root / "45m-54-57", self.root / "45m-48-54-57-63"
        for folder in (old, new):
            for policy in ("verified", "mine"):
                (folder / policy).mkdir(parents=True)
                (folder / policy / "results.json").write_text("[]")
            for seat in ("p2", "p3"):
                (folder / "mine" / seat).mkdir()
                (folder / "mine" / seat / "sources.json").write_text("same")
        self.assertEqual(screen.extension(new, old.name, 45, ["mine", "new"]), old)
        with self.assertRaisesRegex(ValueError, "same duration"):
            screen.extension(self.root / "bronze-45m-48-54", old.name, 45, ["mine"])
        for key in ("../45m-54-57", "20m-54-57", "45m-123", new.name):
            with self.assertRaises(ValueError):
                screen.extension(new, key, 45, ["mine"])
        (new / "mine/p3/sources.json").write_text("different")
        with self.assertRaisesRegex(ValueError, "changed scripts"):
            screen.extension(new, old.name, 45, ["mine"])

    def test_cached_games_still_need_matching_scores_and_ticks(self):
        base = self.root / "screen" / "10m-3"
        args = SimpleNamespace(root=self.root)
        row = dict(self.bank[0], cap=603)
        game = (row, "retry", 2)
        folder = base / "retry/3-p2"
        folder.mkdir(parents=True)
        (folder / "log").write_text("")
        (folder / "report.json").write_text(json.dumps(dict(exit_code=0, outcome="time-cap", game_ms=603003)))
        (folder / "ticks").write_text("CT 1 ms=603003\n")
        (folder / "score.json").write_text("{}")
        with patch.object(screen.copper, "check_load"), patch.object(screen.copper, "measures", return_value={}):
            with self.assertRaisesRegex(ValueError, "inconsistent cached score"):
                screen.replay(args, base, game, None)
            (folder / "ticks").write_text("CT 2 ms=603003\n")
            with self.assertRaisesRegex(ValueError, "incomplete replay"):
                screen.replay(args, base, game, None)

    def test_default_is_two_seeds_and_bank_must_match(self):
        root = self.root
        (root / "verified").mkdir()
        for row in self.bank:
            (root / str(row["seed"])).mkdir()
            path = root / str(row["seed"]) / "copper.sav"
            path.write_text(row["sha256"])
            row["sha256"] = screen.copper.digest(path)
        for game, row in zip(self.verified, self.bank):
            game["sha256"] = row["sha256"]
        (root / "verified/results.json").write_text(json.dumps(self.verified))
        (root / "bank.json").write_text(json.dumps(self.bank))
        cfg = dict(seeds=[3, 8, 12], seconds=180, overlay="x", exe="abcd")
        (root / "config.json").write_text(json.dumps(cfg))
        args = SimpleNamespace(root=root, seeds=None, minutes=1, exe=None, data=None, incumbent=None,
                               from_bronze=False, from_minute=None)
        with patch.object(screen.copper, "configuration", return_value=cfg):
            self.assertEqual([r["seed"] for r in screen.check_bank(args)], [3, 8])
            (root / "8/copper.sav").write_bytes(b"changed")
            with self.assertRaisesRegex(ValueError, "checkpoint changed"):
                screen.check_bank(args)
        with patch.object(screen.copper, "configuration", return_value=dict(cfg, switches={"EE_AI_EXP":"spending"})):
            with self.assertRaisesRegex(ValueError, "settings"):
                screen.check_bank(args)

    def test_deposits_are_distinct_from_accepted_orders_and_clipped(self):
        lines = [
            "debugstring EE-AI 123 p2 - deposit unit=5 cls=32 res=5 carried=15 amount=19 bonus=0.250 store=8",
            "debugstring EE-AI 124 p2 cp trips settlements=3 towncenters=0 granaries=0",
            "debugstring EE-AI 125 p2 cp income got=0/0/0/0/0 gatherers=47/5/3/12/7",
            "debugstring EE-AI 145 p2 cp trips settlements=1 towncenters=2 granaries=0",
            "debugstring EE-AI 148 p2 cp trips settlements=1 towncenters=1 granaries=0",
            "debugstring EE-AI 150 p2 - deposit unit=9 cls=32 res=6 carried=12 amount=12 bonus=0.000 store=3",
            "debugstring EE-AI 160 p3 - deposit unit=9 cls=32 res=6 carried=15 amount=15 bonus=0.000 store=3",
            "debugstring EE-AI 170 p2 next next.cmd research n=1 a=4091 b=1 result=ok reason=none",
            "debugstring EE-AI 181 p2 next next.death unit=citizen x=-10000 y=-10000 d=14246",
            "debugstring EE-AI 190 p2 next next.cmd research n=0 a=1308 b=1 result=refused reason=cannot_afford",
            "debugstring EE-AI 191 p2 next next.print classic_lua army.improve bought=4",
        ]
        tree = {4091: ("metal_working_tech", "0"), 1308: ("town_center_garrison_upgrade_storage", "9")}
        result = pilot_metrics.inspect(lines, 2, 123, 190, tree, True)
        self.assertEqual([result[k] for k in pilot_metrics.DEPOSITS], [15, 12, 19, 12, 2, 1])
        self.assertEqual([result[k] for k in pilot_metrics.MEASURES], [1, 1, 0, 1, 0, 0, 0, 1, 0, 1, 2, 19])
        self.assertNotIn("gold_credited", pilot_metrics.inspect(lines, 2, 124, 190, tree, False))
        for epochs, expected in (([130, 130], None), ([130, 130, 130], 123), ([130, 130, 190], 190),
                                 ([130, 130, 200], 200)):
            own = pilot_metrics.own_copper(epochs, 123)
            self.assertEqual(own, expected)
            counts = pilot_metrics.inspect(lines, 2, 123, 190, tree, True, own)
            self.assertEqual(counts["storage_refused_from_copper"], int(own is not None and own <= 190))


if __name__ == "__main__":
    unittest.main()
