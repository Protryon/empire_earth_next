"""A dock warning can mention a ship before or after it fires."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_fire as fire
from copper_fishing_tests import drop, note

WAIT = note(6, "dock.wait dock=12 pos=5,2 threat=45 class=fishing_boat n=1")
SHOT = "EE-AI 35 p1 combat hit source=45 victim=50 owner=2 x=14 y=48 hp=2"
LOSS = "EE-AI 35 p2 next next.death unit=boat x=14 y=48 d=24 killer=1:s03_copper_frigate:n id=50"


class TestFire(unittest.TestCase):
    def test_match_by_boat_clock_and_place(self):
        for mismatched in (SHOT.replace("35", "34"), SHOT.replace("x=14", "x=15"), SHOT.replace("50", "51")):
            r = fire.summarize(*fire.record([WAIT, mismatched, LOSS], 2, 35))
            self.assertEqual((r["linked"], r["same_source"], r["lost"]), (0, 0, 1))

    def test_only_count_a_boat_once(self):
        r = fire.summarize(*fire.record([WAIT, WAIT, SHOT, LOSS], 2, 40))
        self.assertEqual((r["linked"], r["empty"], r["named_before_loss"], r["within_2m"]), (1, 1, 1, 1))

    def test_delivered_before_loss_and_warning_after_loss(self):
        waits, sunk = fire.record([drop(5, 50), SHOT, LOSS, WAIT.replace("6 p2", "40 p2")], 2, 40)
        r = fire.summarize(waits, sunk)
        self.assertEqual((r["same_source"], r["before_first"], r["named_before_loss"], r["empty"]), (1, 1, 0, 0))

    def test_ambiguous_hit(self):
        r = fire.summarize(*fire.record([WAIT, SHOT, SHOT.replace("45", "44"), LOSS], 2, 35))
        self.assertEqual((r["linked"], r["named_before_loss"]), (0, 0))


if __name__ == "__main__":
    unittest.main()
