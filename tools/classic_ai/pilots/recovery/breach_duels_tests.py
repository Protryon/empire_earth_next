"""A change of siege policy may affect either seat without moving the marker, civ or economy."""
from pathlib import Path
import sys
import unittest
from types import SimpleNamespace
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import breach_duels as duel


class BreachDuels(unittest.TestCase):
    private = {"main.lua": "probe", "econ.lua": "fields"}
    base = dict(candidate_seat=2, seeds=[2773], candidate=private)
    changed = dict(base, candidate=private | {"siege.lua": "new"})
    reverse = dict(base, common={"siege.lua": "new"}, candidate=private | {"siege.lua": "old"})

    def test_only_one_seat_changes(self):
        duel.verify_config(self.base, self.changed, "old", "new", False)
        duel.verify_config(self.base, self.reverse, "old", "new", True)
        for wrong in (self.changed, dict(self.reverse, candidate=self.changed["candidate"]),
                      dict(self.reverse, candidate_seat=1), dict(self.reverse, seeds=[2772]),
                      dict(self.reverse, common={"siege.lua": "other"}),
                      dict(self.reverse, candidate=self.reverse["candidate"] | {"econ.lua": "different"})):
            with self.assertRaises(ValueError):
                duel.verify_config(self.base, wrong, "old", "new", True)
        with self.assertRaises(ValueError):
            duel.verify_config(self.base, self.reverse, "old", "new", False)
        with self.assertRaises(ValueError):
            duel.verify_config(self.base, self.changed, "new", "new", False)

    def test_unchanged_commands_require_identical_histories(self):
        same = dict(order_ms=None, opponent_ms=None, tick_ms=None)
        duel.verify_order(same)
        duel.verify_order(dict(same, order_ms=10, tick_ms=11))
        for key in ("opponent_ms", "tick_ms"):
            with self.assertRaises(ValueError):
                duel.verify_order(same | {key: 10})

    def test_draw_on_opposing_seat_needs_the_same_prefix(self):
        original = ["EE-AI 4 p1 next next.cmd move n=1", "EE-AI 5 p2 next next.cmd move n=1"]
        marker = "EE-AI 5 p2 next next.print classic_lua decision.roll draws=3,8"
        branch = [original[0], marker, original[1]]
        ref = SimpleNamespace(path=Path("base"))
        run = SimpleNamespace(path=Path("trial"))
        with patch.object(duel.replay.log, "path_lines", lambda path: original if path.parent == ref.path else branch):
            self.assertEqual(duel.draw_receipt(ref, run, 2, 5, 2), (3, 8))
            for bad in ((1, 5, 2), (2, 5, 1), (2, 6, 2)):
                with self.assertRaises(ValueError):
                    duel.draw_receipt(ref, run, *bad)
            branch[0] = original[0].replace("n=1", "n=2")
            with self.assertRaises(ValueError):
                duel.draw_receipt(ref, run, 2, 5, 2)


if __name__ == "__main__":
    unittest.main()
