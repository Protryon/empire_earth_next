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

    def test_no_markers_means_no_context(self):
        self.assertEqual(list(game_log.nearby(None, [], 30)), [])


if __name__ == "__main__":
    unittest.main()
