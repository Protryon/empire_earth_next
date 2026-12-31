"""Reproduce the attack rosters and reject unsupported withdrawal claims."""
from dataclasses import replace
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import escort_screen as screen

IDS = screen.game_log.selection_hash([40])
MOVE = f"debugstring EE-AI 100 p2 next next.cmd move n=1 a=87 b=36 ids={IDS} first=40 result=ok | f=100"
CROSS = "debugstring EE-AI 100 p2 next next.print classic_lua fort.screen group=2 gun=40 foe=12 guard=22 at=87,36"


class EscortScreen(unittest.TestCase):
    def test_only_attack_controller_changes(self):
        for key, pairs in (("charge", 36), ("phalanx", 48), ("approaches", 60)):
            with self.subTest(key=key):
                cases = screen.schedule(key)
                self.assertEqual(len(cases), pairs*2)
                self.assertEqual(len({b.encounter() for b in cases}), pairs*2)
                for old, new in zip(cases[::2], cases[1::2], strict=True):
                    self.assertEqual(old.order, "classic")
                    self.assertEqual(replace(old, order="pilot"), new)
                    self.assertEqual(old.response, "hunt")

    def test_march_composition_and_order(self):
        for (seed, units), size, guns in zip(screen.MARCHES.items(), (35, 35, 44),
                ((19, 20, 32, 35), (4, 7, 9, 11), (24, 25, 37, 44)), strict=True):
            self.assertEqual(len(units), size, seed)
            self.assertEqual(tuple(n for n, u in enumerate(units, 1) if u in screen.s.GUNS), guns, seed)

    def test_new_approaches(self):
        sites = {b.seed for b in (*screen.charge(), *screen.phalanx())}
        for game in screen.approaches():
            self.assertNotIn(game.seed, sites)
            self.assertIn(game.seed, {6142, 5021})
            self.assertIn(game.gap, {14, 18})
            self.assertEqual(game.arrivals[-1] if game.arrivals else 0, 32 if game.gap == 18 else 0)

    def test_same_seat_receipt_consumed_once(self):
        self.assertEqual(screen.screens([MOVE, CROSS], 2), 1)
        self.assertEqual(screen.screens([MOVE, CROSS], 1), 0)
        with self.assertRaises(ValueError):
            screen.screens([MOVE, CROSS, CROSS], 2)

    def test_only_the_matching_gun_receipt_counts(self):
        for before, after in [("100 p2", "90 p2"), ("p2", "p1"), ("ok", "failed"), ("n=1", "n=2"),
                              ("first=40", "first=41"), (IDS, "aabbccdd"), ("b=36", "b=35")]:
            with self.subTest(before=before), self.assertRaises(ValueError):
                screen.screens([MOVE.replace(before, after), CROSS], 2)
        with self.assertRaises(ValueError):
            screen.screens([CROSS, MOVE], 2)


if __name__ == "__main__":
    unittest.main()
