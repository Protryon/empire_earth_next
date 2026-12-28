"""Coverage checks should distinguish simulated activity, passive survivors and the profiler."""
import io
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import coverage_check as coverage


class CoverageCheck(unittest.TestCase):
    def test_preparing_both_variants_keeps_json_output_clean(self):
        with tempfile.TemporaryDirectory() as temp, patch("sys.stdout", new_callable=io.StringIO) as out:
            for profile in (False, True):
                root = Path(temp) / str(profile)
                root.mkdir()
                coverage.prepare(root, coverage.duel.pair.AI / "classic_lua", profile)
            self.assertEqual(out.getvalue(), "")

    def test_teams_are_seat_numbers_and_era_uses_the_lobby_index(self):
        flags = coverage.flags(Path("example"), 48102, coverage.STARTS[48102])
        self.assertEqual(flags[flags.index("--ai")+1], "3")
        self.assertEqual([flags[i+1] for i, token in enumerate(flags) if token == "--lobby"],
                         ["181=Standard - High", "183=#3", "62=1", "63=1", "64=2", "65=2"])

    def test_only_receipts_reset_the_clock_and_boats_are_not_a_live_town(self):
        commands = ["EE-AI 1000 p1 next next.cmd move result=ok | f=10",
                    "EE-AI 350000 p1 next next.cmd train result=failed | f=0"]
        sample = "p1 sample result=0 buildings=2 citizens=3 boats=1"
        lines = [*commands, "EE-AI 400000 p1 - deposit amount=10",
                 "EE-GAME 630000 " + sample, "EE-GAME 700000 " + sample.replace("boats=1", "boats=3"),
                 "EE-GAME 900000 " + sample, "EE-GAME 2000000 " + sample.replace("result=0", "result=2")]
        rows, calls = coverage.activity(lines, [1], False)
        self.assertEqual(calls, commands)
        self.assertEqual((rows[1]["orders"], rows[1]["deposits"]), (1, 1))
        self.assertEqual((rows[1]["order_gap"], rows[1]["deposit_gap"]), (629000, 230000))

    def test_distinguish_fleet_reports_from_ordinary_retirement_and_deployment(self):
        lines = [f"EE-AI 1 p1 next next.print classic_lua {body}" for body in (
            "army.kill naval citizens=55", "army.kill space citizens=2",
            "army.kill citizens=6 surplus=6", "fleet.paid class=s10_u_boat n=2")]
        rows, _ = coverage.activity(lines, [1, 2], False)
        self.assertEqual(rows[1]["reported_fleet_retirements"], 57)
        self.assertEqual(rows[1]["fleet_paid_at_cap"], 2)
        self.assertIsNone(rows[1]["ship_ms"])
        self.assertEqual(rows[2]["reported_fleet_retirements"], 0)

    def test_fleet_requires_a_live_combat_ship(self):
        dock = "p2 next next.print classic_lua fleet docks=3 carriers=1 corvettes=0 fighters=0 capitals=0"
        lines = ["EE-AI 1000 " + dock, "EE-AI 3000 " + dock.replace("fighters=0", "fighters=2")]
        rows, _ = coverage.activity(lines, [1, 2], False)
        self.assertEqual(rows[2]["ship_ms"], 3000)
        self.assertIsNone(rows[1]["ship_ms"])

    def test_count_callbacks_under_their_own_budgets(self):
        profile = ["EE-AI 1 p1 next next.print coverage.call init used=600 budget=2000000",
                   "EE-AI 1 p1 next next.print coverage.call step used=1300000 budget=2000000",
                   "EE-AI 1 p1 - next.print coverage.call micro used=900 budget=300000",
                   "EE-AI 2 p1 - next.print coverage.call micro used=500 budget=300000"]
        rows, _ = coverage.activity(profile, [1], True)
        self.assertEqual((rows[1]["step_calls"], rows[1]["step_peak"]), (1, 1300000))
        self.assertEqual((rows[1]["micro_calls"], rows[1]["micro_peak"]), (2, 900))
        with self.assertRaisesRegex(ValueError, "incomplete"):
            coverage.activity(profile[1:], [1], True)
        with self.assertRaisesRegex(ValueError, "unexpected"):
            coverage.activity([l.replace("300000", "400000") for l in profile], [1], True)

    def test_profile_must_match_both_commands_and_ticks(self):
        def fake(ticks, orders):
            return "start", {1: {"step_peak": 123, "orders": 5}}, [ticks], [orders]

        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for name in ("prior", "current", "prior-profile", "current-profile"):
                (root / name).mkdir()
                (root / name / "log").write_text("")
            base = fake(42, 5)
            with patch.object(coverage, "inspect", side_effect=[base, fake(41, 5), base, fake(42, 4)]):
                rows = coverage.compare(root, 48101)
            self.assertEqual([r["profile_match"] for r in rows], [False, False])
            self.assertTrue(all("step_peak" not in r for r in rows))
            failure = "SIM next.error p1 t=42000 in=micro status=6 msg=budget_exceeded"
            (root / "current/log").write_text(failure)
            with patch.object(coverage, "inspect", return_value=base):
                rows = coverage.compare(root, 48101)
            self.assertEqual((rows[0]["step_peak"], rows[1]["error"]), (123, failure))


if __name__ == "__main__":
    unittest.main()
