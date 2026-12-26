"""The binding comparison requires at least one call and counts only compared lines."""
from contextlib import redirect_stderr, redirect_stdout
import gzip
import io
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
import ai_binding_golden as bindings


class BindingEvidence(unittest.TestCase):
    game = "cover-2"
    header = "debugstring EE-AI engine Data folder hash 0001"
    entry = "debugstring EE-AIB > units a=0"

    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name)
        self.path = self.root / f"{self.game}.txt.gz"
        self.before = self.root / "before"
        self.before.mkdir()

    def check(self, lhs, rhs, status, message):
        for folder, lines in [(self.before, lhs), (self.root, rhs)]:
            with gzip.open(folder / self.path.name, "wt") as stream:
                for line in lines:
                    print(line, file=stream)
        output = io.StringIO()
        with redirect_stdout(output):
            self.assertEqual(bindings.compare(self.before, self.root, [self.game]), status)
        self.assertIn(message, output.getvalue())

    def test_counts_the_final_event_and_skips_the_engine_header(self):
        lines = [self.entry, "debugstring EE-AI step"]
        self.check([self.header, *lines], [self.header + "2", *lines], 0, "identical (2 lines)")

    def test_empty_and_decision_only_files_cannot_prove_a_binding_match(self):
        for lines in ([], [self.header], ["debugstring EE-AI step"]):
            with self.subTest(lines=lines):
                self.check(lines, lines, 1, "no binding calls")

    def test_first_different_event_includes_a_missing_tail_and_the_words_folder_hash(self):
        self.check([self.entry], [self.entry, self.entry], 1, "differs at line 2")
        self.check([self.entry + " folder hash a"], [self.entry + " folder hash b"], 1, "differs at line 1")

    def run_fixture(self, body, code=0):
        trace = self.root / f"trace-{self.game}.txt"
        trace.write_text(self.entry)
        self.path.write_text("old archive")

        def simulate(cmd, **kwargs):
            if body is not None:
                trace.write_text(body)
            return subprocess.CompletedProcess(cmd, code, "", "")

        with patch.object(bindings, "OUT", self.root), patch.object(bindings, "STAGES", self.root / "stage"), \
                patch.object(bindings.subprocess, "run", side_effect=simulate):
            _, result, count = bindings.one(".", self.game, "ee-sim", "data", False)
        return result, count

    def test_missing_empty_or_failed_run_cannot_reuse_a_previous_trace(self):
        for body, code in ((None, 0), ("", 0), (self.header, 0), (self.entry, 2)):
            with self.subTest(body=body, code=code), redirect_stderr(io.StringIO()):
                result, _ = self.run_fixture(body, code)
                self.assertNotEqual(result, 0)
                self.assertFalse(self.path.exists())

    def test_no_games_and_duplicate_run_targets_are_rejected(self):
        for args in (["compare", "a", "b", "--games", ""], ["run", "a", "--games", "cover-2,cover-2"]):
            with patch.object(sys, "argv", ["golden", *args]), redirect_stderr(io.StringIO()):
                with self.assertRaises(SystemExit) as error:
                    bindings.main()
                self.assertEqual(error.exception.code, 2)

    def test_a_successful_run_publishes_only_its_own_lines(self):
        self.assertEqual(self.run_fixture("unrelated\n" + self.entry + "\n"), (0, 1))
        self.assertEqual(list(bindings.lines(self.path)), [self.entry])


if __name__ == "__main__":
    unittest.main()
