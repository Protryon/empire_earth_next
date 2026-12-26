"""Reject changed histories and observations of another fighter's rally."""
from pathlib import Path
import sys
import unittest
from unittest.mock import mock_open, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import siege_rally as rally


class Rally(unittest.TestCase):
    move = "EE-AI 88 p1 next next.cmd move n=1 a=10 b=11 first=4 result=ok | f=5"
    note = "EE-AI 88 p1 next next.print classic_lua siege.post id=4 gun=9 tower=7 at=10,11 elapsed=0 | f=5"

    def test_require_the_same_solo_response(self):
        self.assertEqual(rally.check_fighter([self.move, self.note], 1, 88, 4, 9), 7)
        for move in ("", self.move.replace("first=4", "first=5"), self.move.replace("n=1", "n=3"),
                     self.move.replace("ok", "refused"), self.move.replace("p1", "p2")):
            with self.assertRaises(ValueError):
                rally.check_fighter([move, self.note], 1, 88, 4, 9)
        for note in ("", self.note.replace("10,11", "11,10"), self.note.replace("gun=9", "gun=7"),
                     self.note.replace("id=4", "id=2"), self.note.replace("elapsed=0", "elapsed=12")):
            with self.assertRaises(ValueError):
                rally.check_fighter([self.move, note], 1, 88, 4, 9)

    def test_a_later_rally_must_match_the_later_soldier_on_the_same_target(self):
        old = ["EE-AI 88 p1 next next.cmd attack n=1 a=9 first=4 result=ok | f=5",
               "EE-AI 88 p1 next next.print classic_lua siege.respond target=9 type=gun sent=1 cavalry=0"]
        prior = ["EE-AI 60 p1 combat hit source=8 victim=9 owner=2 hp=6"]
        revised = [self.move, self.note]
        self.assertEqual(rally.rally_order(prior + old, prior + revised, 1, 50, 9), (88, 4, 7))
        for update, start, gun in ((revised, 50, 9), (prior + revised, 90, 9),
                                   (prior + revised, 50, 12), (prior + old, 50, 9)):
            with self.assertRaises(ValueError):
                rally.rally_order(prior + old, update, 1, start, gun)

    def test_do_not_count_a_tick_mismatch_as_a_successful_prefix(self):
        events = [self.move + "\n", self.note + "\n", self.move.replace("88", "92") + "\n"]
        full, branch = Path("full"), Path("short")
        trace = "".join("debugstring " + line for line in events[:2])
        with patch.object(Path, "open", mock_open(read_data=trace)), \
                patch.object(rally.replay.copper, "read_result", return_value={"game_ms": 95}), \
                patch.object(rally.replay.log, "path_lines", return_value=events), \
                patch.object(rally.replay.copper, "compare", return_value=10) as compare:
            self.assertEqual(rally.check_history(full, branch, 10, 92), 10)
            compare.assert_called_once_with(full, branch, allow_drift=True, trial_end_ms=92)
            with self.assertRaises(ValueError):
                rally.check_history(full, branch, 10, 93)
            with self.assertRaises(ValueError):
                rally.check_history(full, branch, 10, 97)
            for bad in (0, {"equal_ticks": 8, "fields": ["units"]}):
                compare.return_value = bad
                with self.assertRaises(ValueError):
                    rally.check_history(full, branch, 10, 92)


if __name__ == "__main__":
    unittest.main()
