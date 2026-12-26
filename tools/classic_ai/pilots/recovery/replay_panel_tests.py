"""Check the common observation time and which loaded script may change."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import replay_panel as panel


class SharedReplay(unittest.TestCase):
    def test_both_branches_have_to_finish_the_window(self):
        cap = dict(game_ms=90001, outcome="time-cap")
        win = dict(game_ms=80000, outcome="game-end")
        other = dict(game_ms=84000, outcome="game-end")
        for a, b in ((cap, cap), (win, cap), (cap, win), (win, other)):
            self.assertTrue(panel.shared_window(a, b, 80000))
        self.assertFalse(panel.shared_window(win, cap, 80001))
        self.assertFalse(panel.shared_window(cap, cap, 90002))
        self.assertFalse(panel.shared_window(cap, dict(cap, game_ms=81000), 80000))

    def test_draw_keeps_the_other_scripts_of_this_seat(self):
        with TemporaryDirectory() as folder:
            root = Path(folder)
            frozen = root / "scripts/classic_lua"
            frozen.mkdir(parents=True)
            (frozen / "econ.lua").write_text("return {}")
            hook = panel.replay.rolls.HOOKS["battery"][1]
            side = root / "rngside00"
            side.mkdir()
            (side / "siege.lua").write_text(hook + "end\n")
            (side / "econ.lua").write_text("return {}")
            panel.replay.prepare(root, root, "side", 2, 111, 1, decision="battery")
            scripts = root / "rngsideAt111R100"
            self.assertIn("view.time == 111", (scripts / "siege.lua").read_text())
            self.assertEqual((scripts / "econ.lua").read_text(), "return {}")
            (side / "econ.lua").write_text("return 1")
            with self.assertRaisesRegex(ValueError, "unexpected change"):
                panel.replay.prepare(root, root, "side", 2, 111, 2, decision="battery")


if __name__ == "__main__":
    unittest.main()
