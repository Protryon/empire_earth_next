"""Regression checks for the Classic dispatch experiment and home-defence audit."""
import contextlib
import csv
from io import StringIO
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import dispatch_panel as panel


def note(ms, message, seat=1):
    return f"EE-AI {ms} p{seat} next next.print classic_lua {message} | f=2 i=4\n"


class DispatchTests(unittest.TestCase):
    def test_finish_state_follows_the_candidate_even_after_the_common_cutoff(self):
        row = dict(seed=7, last_sample_ms=30000, end_ms=60500, result="cap", military_exchange=0,
                   net_advantage=0, deposit_net_advantage=0, finish_sample_ms=60000, finish_workers=20,
                   enemy_finish_workers=0, finish_army=17, enemy_finish_army=1)
        row.update({prefix + key: 8 for key in panel.BOTH for prefix in ("", "enemy_")})
        with tempfile.TemporaryDirectory() as tmp, patch.object(panel.territory_rows, "deliveries", return_value={}), \
                patch.object(panel, "strategy_metrics", return_value={}):
            folder = Path(tmp)
            (folder / "trace").touch()
            (folder / "game.log").touch()
            info = panel.exchange_row(row, folder, 2, "trial", {})
        self.assertEqual((info["sample_ms"], info["workers"], info["army"]), (30000, 8, 8))
        self.assertEqual((info["finish_sample_ms"], info["finish_workers"], info["finish_army"]), (60000, 0, 1))
        self.assertEqual((info["enemy_finish_workers"], info["enemy_finish_army"]), (20, 17))

    def test_progress_credits_confirmed_hits_and_observes_expiry(self):
        lines = [
            note(0, "fort.volley group=1 target=24 gun=19"),
            "EE-AI 1 p1 combat hit source=19 victim=24 owner=2",
            "EE-AI 2 p2 combat hit source=19 victim=24 owner=2",
            "EE-AI 3 p1 combat hit source=19 victim=23 owner=2",
            note(15000, "dispatch.release id=1 task=attack why=stalled at=9,9"),
            note(15001, "dispatch.release id=1 task=defend why=stalled at=40,9"),
            note(15002, "army.task id=2 mission=2 location at=40,9 units=1"),
            note(15003, "army.attack id=3 mission=2 slots=0 navy"),
            note(15004, "group next id=3 task=attack to=9,9"),
            note(194999, "group next id=4 task=attack to=15,9"),
            note(195000, "group next id=4 task=attack to=9,9"),
        ]
        self.assertEqual(panel.progress(lines, 1, 195000),
                         dict(near_retired=1, fast_return=0, repeat_guard=0, recent_fire=1))

    def test_progress_counts_short_cycles_by_group(self):
        steps = [(0, 1), (150, 2), (2500, 1), (4800, 2), (4900, 2), (5200, 1)]
        lines = [note(t, f"group next id=4 task=raid to=3,{y}").replace("classic_lua ", "") for t, y in steps]
        lines += [note(t, "dispatch.guard id=5 at=9,9") for t in (5300, 6600, 27000, 28000)]
        self.assertEqual(panel.progress(lines, 1, 27500),
                         dict(near_retired=0, fast_return=1, repeat_guard=1, recent_fire=0))

    def test_cutoff_and_seat(self):
        rows = [
            note(0, "dispatch.defend why=hit at=9,5", 2),
            note(10, "dispatch.defend why=hit at=3,4"),
            note(12, "dispatch.hold task=raid why=home at=3,4"),
            note(19, "army.raid sent=7", 2),
            note(20, "dispatch.clear"),
            note(20, "army.raid sent=8"),
            note(23, "dispatch.release id=4 why=home"),
            note(24, "dispatch.release id=9 why=stalled"),
            note(25, "wall.abandon at=9,3-11,3 cancelled=2 why=stalled left=1"),
            note(30, "dispatch.defend why=incursion at=9,3"),
            note(41, "dispatch.clear"),
            note(43, "army.push sent=17"),
        ]
        r = panel.dispatch(rows, 1, 40)
        self.assertEqual((r["alerts"], r["alert_ms"]), (2, 20))
        self.assertEqual((r["sorties"], r["during_alert"]), (1, 0))
        self.assertEqual((r["home"], r["stalled"]), (1, 1))
        self.assertEqual((r["walls_released"], r["untouched_cancelled"]), (1, 2))
        self.assertEqual(panel.dispatch(rows, 2, 40)["during_alert"], 1)
        self.assertEqual(panel.dispatch([note(10, "dispatch.defend why=hit", 3)], 3, 40)["alert_ms"], 30)

    def test_schedule_and_defensive_orders(self):
        records = ["dispatch.defend why=hit", "army.raid sent=3", "army.retaliate player=2",
                   "army.push sent=8", "sea.raid start n=16", "army.wonder defend id=2",
                   "army.call defend player=2", "army.attack kind=0 target=2 none",
                   "army.attack id=5 kind=0", "army.wonder attack id=3", "army.call attack player=2",
                   "dispatch.guard id=5 n=3 at=1,1", "dispatch.clear"]
        r = panel.dispatch([note(i, s) for i, s in enumerate(records)], 1, 100)
        self.assertEqual((r["sorties"], r["offensive_groups"], r["during_alert"]), (4, 3, 7))

    def test_mobile_threat_is_distinct_from_a_stalled_objective(self):
        rows = [note(10, "dispatch.release id=7 why=losing"),
                note(11, "dispatch.release id=8 why=attrition"),
                note(12, "dispatch.release id=2 why=attrition", 2)]
        r = panel.dispatch(rows, 1, 11)
        self.assertEqual((r["losing"], r["attrition"], r["home"], r["stalled"]), (1, 1, 0, 0))

    def test_reject_bad_transitions_and_incomplete_game(self):
        start = note(0, "dispatch.defend why=hit")
        for lines in ([start, start], [note(1, "dispatch.clear")],
                      [note(2, "dispatch.release why=unexpected")],
                      [start, "EE-AI 215 p2 next next.error something failed"]):
            with self.subTest(lines=lines), self.assertRaises(ValueError):
                panel.dispatch(lines, 1, 10)

    def test_distinguish_lifetime_and_recent_exchange(self):
        row = dict(deposited=3000, enemy_deposited=1000, military_cost=200, enemy_military_cost=100,
                   military_exchange=-100, recent_deposited=100, recent_enemy_deposited=500,
                   recent_military_cost=50, recent_enemy_military_cost=100)
        metrics = panel.strategy_metrics(row)
        self.assertEqual(metrics["relative_military_exchange"], 50)
        self.assertEqual(metrics["recent_military_exchange"], 50)
        self.assertEqual(metrics["recent_relative_military_exchange"], -50)
        row["recent_deposited"] = 0
        metrics = panel.strategy_metrics(row)
        self.assertIsNone(metrics["recent_relative_military_exchange"])
        self.assertEqual(metrics["recent_military_exchange"], 50)
        row["recent_deposited"] = None
        with self.assertRaisesRegex(ValueError, "incomplete"):
            panel.strategy_metrics(row)
        row.update({k: None for k in row if k.startswith("recent_")})
        metrics = panel.strategy_metrics(row)
        self.assertIsNone(metrics["recent_military_exchange"])
        self.assertIsNone(metrics["recent_relative_military_exchange"])
        row["military_exchange"] *= -1
        with self.assertRaisesRegex(ValueError, "inconsistent"):
            panel.strategy_metrics(row)

    def test_reverse_seats_changes_both_recording_folders_and_score(self):
        root = Path("games")
        for seed, seat in ((12, 2), (13, 1)):
            self.assertEqual(panel.candidate_seat(seed, False), 3 - seat)
            with patch.object(panel.local_bank, "paired_folders", side_effect=LookupError) as pair:
                with self.assertRaises(LookupError):
                    list(panel.score(root, ("a", "b"), seed, {}, 1800, reverse=True))
                pair.assert_called_once_with(root / str(seed) / f"{seat}-a", root / str(seed) / f"{seat}-b",
                                             seed, {}, at_seconds=1800, candidate_seat=seat)

    def test_pair_deltas_and_no_overwrite(self):
        def synthetic(root, labels, seed, prices, seconds, *, reverse):
            self.assertFalse(reverse)
            for label, value in zip(labels, (5, 5 + {1: -1, 3: -3, 6: 10}[seed]), strict=True):
                row = dict.fromkeys(panel.MEASURES, value)
                if seed == 6 and label == "b":
                    row["relative_military_exchange"] = None
                row["recent_relative_military_exchange"] = None
                yield dict(row, seed=seed, policy=label, during_alert=0)

        with tempfile.TemporaryDirectory() as tmp, patch.object(panel, "score", synthetic), \
                patch.object(panel.local_bank.exchange, "prices", return_value={}):
            root = Path(tmp)
            path = root / "report.csv"
            with contextlib.redirect_stdout(StringIO()) as output:
                panel.report(root, ("a", "b"), [1, 3, 6], path)
            self.assertIn("mean +2.00 median -1.00 [-1, -3, 10]", output.getvalue())
            self.assertIn("2/3 pairs mean -2.00 median -2.00 [-1, -3, None]", output.getvalue())
            self.assertIn("0/3 pairs no comparable values", output.getvalue())
            with path.open() as handle:
                self.assertEqual([r["policy"] for r in csv.DictReader(handle)], list("ababab"))
            with self.assertRaises(FileExistsError):
                panel.report(root, ("a", "b"), [1], path)
            with self.assertRaises(ValueError):
                panel.report(root, ("a", "a"), [1], path)
            with self.assertRaises(ValueError):
                panel.report(root, ("a", "b"), [3, 3], path)


if __name__ == "__main__":
    unittest.main()
