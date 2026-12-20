"""Check playtest notes against interleaved game and AI trace lines."""
import contextlib
import io
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import game_log


class LogTests(unittest.TestCase):
    def test_replants_and_staffing_are_distinct_and_keep_both_seats(self):
        with tempfile.TemporaryDirectory() as root:
            log = Path(root) / "game.log"
            out = Path(root) / "report.json"
            log.write_text(
                "EE-GAME 0 p0 start seed=888 local=1\n"
                "EE-GAME 100 p1 granary x=90 y=57 planted=7\n"
                "EE-GAME 12000 p1 granary x=90 y=57 planted=1\n"
                "EE-AI 13000 p2 next next.print classic_lua granary.site x=30 y=40 plots=8\n"
                "EE-GAME 30000 p2 fields granaries=1 built=5 unfinished=3 staffed=4\n"
                "EE-GAME 60000 p2 fields granaries=1 built=6 unfinished=2 staffed="
            )
            args = ["game_log", str(log), "--fields", "--json", str(out)]
            with patch.object(sys, "argv", args), contextlib.redirect_stdout(io.StringIO()) as stdout:
                self.assertEqual(game_log.main(), 0)
            report, = json.loads(out.read_text())
            self.assertEqual(report["field_summary"]["1"]["initial_plots"], 7)
            self.assertEqual(report["field_summary"]["1"]["sites_7_plus"], 1)
            self.assertEqual(report["field_summary"]["2"]["granary_sites"], 0)
            self.assertEqual(report["field_summary"]["2"]["staffed_farm_samples"], 4)
            first, second, sample = report["fields"]
            self.assertEqual([first["planted"], second["planted"]], [7, 1])
            self.assertEqual((first["player"], sample["player"]), (1, 2))
            self.assertIn("staffed=4/5 empty=1 unfinished=3", stdout.getvalue())

    def test_around_local_notes_and_normal_chat(self):
        with tempfile.TemporaryDirectory() as root:
            log = Path(root) / "game.log"
            out = Path(root) / "report.json"
            log.write_text(
                "EE-GAME 0 p0 start seed=888 local=1\n"
                "EE-AI 100 p2 next next.print too early\n"
                "EE-GAME 1234 p1 chat text=hello = hello\n"
                "EE-AI 1300 p2 next next.print classic_lua army.raid sent=6\n"
                "EE-GAME 1500 p1 note text=check mill → north\n"
                "EE-GAME 2500 p1 order verb=attack\n"
                "EE-GAME 2501 p1 order verb=move\n"
            )
            args = ["game_log", str(log), "--around", "1", "--json", str(out)]
            with patch.object(sys, "argv", args), contextlib.redirect_stdout(io.StringIO()) as stdout:
                self.assertEqual(game_log.main(), 0)
            report, = json.loads(out.read_text())
            self.assertIn("00:01.500", stdout.getvalue())
            self.assertEqual(report["head"]["seed"], "888")
            self.assertEqual(report["notes"][0]["text"], "check mill → north")
            self.assertEqual(report["chat"][0]["ms"], 1234)
            self.assertEqual(report["chat"][0]["text"], "hello = hello")
            self.assertEqual(report["ai_lines"], 2)
            self.assertEqual(len(report["context"]), 4)
            self.assertIn("raid sent=6", report["context"][1])

    def test_first_planting_counts_zeroes_and_respects_the_sample_boundary(self):
        events = [dict(player=1, event="granary", x=x, y=8, planted=n, ms=t)
                  for x, n, t in [(5, 0, 1), (5, 8, 2), (6, 3, 3), (7, 7, 4), (8, 8, 5)]]
        s = game_log.field_summary(events, 1, 4)
        self.assertEqual((s["granary_sites"], s["initial_plots"], s["sites_7_plus"], s["sites_3_or_less"]),
                         (3, 10, 1, 2))

    def test_no_markers_means_no_context(self):
        self.assertEqual(list(game_log.nearby(None, [], 30)), [])


if __name__ == "__main__":
    unittest.main()
