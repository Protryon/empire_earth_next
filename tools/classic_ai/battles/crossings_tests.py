"""Keep defenders, the timing of the passage and the two attacking orders paired."""
from dataclasses import replace
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import crossings as c


class Crossing(unittest.TestCase):
    def test_only_the_attacking_controller_changes(self):
        for panel, count in (("standing", 18), ("timing", 18), ("size", 48), ("age", 36), ("light", 32)):
            cases = list(c.schedule(panel))
            self.assertEqual(len(cases), count * 2)
            self.assertEqual(len({b.encounter() for b in cases}), count * 2)
            for a, b in zip(cases[::2], cases[1::2], strict=True):
                self.assertEqual(replace(b, order="classic"), a)
                self.assertEqual(b.order, "pilot")
                self.assertEqual(list(a.deployment()), list(b.deployment()))
                self.assertEqual(c.s.Battle.read(a.record()), a)
                self.assertEqual(c.s.Battle.read(b.record()), b)
                if panel != "standing":
                    self.assertTrue(b.arrivals[-1] > 0)
                    with self.assertRaises(ValueError):
                        replace(b, response="trial")
        self.assertEqual({b.epoch for b in c.schedule("age")}, set(range(3, 9)))

    def test_credit_only_moves_at_a_shared_opening(self):
        lines = [
            "debugstring EE-AI 100 p2 next next.cmd move n=1 result=ok",
            "debugstring EE-AI 150 p1 next next.cmd attack n=4 a=8 result=ok",
            "debugstring EE-AI 200 p1 next next.print classic_lua fort.passage group=1",
            "debugstring EE-AI 200 p1 next next.cmd move n=2 a=51 b=80 first=4 result=ok | f=2 w=3",
        ]
        control = c.moves(lines, 1)
        self.assertEqual(len(control[0]), 2)
        self.assertEqual(c.crossing(control, control), (None, None, None))
        moved = lines[-1].replace("n=2", "n=14")
        trial = c.moves(lines[:-1]+[moved], 1)
        self.assertEqual(c.crossing(control, trial), (200, 2, 14))
        for bad in (moved.replace("n=14", "n=1"), moved.replace("result=ok", "result=blocked"),
                    moved.replace("a=51", "a=52"), moved.replace("first=4", "first=7"),
                    moved.replace("200", "201"), moved.replace("move", "attack")):
            with self.assertRaises(ValueError):
                c.crossing(control, c.moves(lines[:-1]+[bad], 1))
        for bad in (lines[:-1], lines[:-2]+[moved]):
            with self.assertRaises(ValueError):
                c.crossing(control, c.moves(bad, 1))

    def test_trailing_escort_keeps_the_original_engine_command(self):
        lead = ["EE-AI 30 p1 next next.print classic_lua fort.passage group=7",
                "EE-AI 30 p1 next next.cmd move n=2 a=7 b=8 first=4 ids=d0 result=ok"]
        trail = lead+["EE-AI 30 p1 next next.cmd move n=9 a=5 b=8 first=5 ids=99 result=ok",
                      "EE-AI 30 p1 next next.print classic_lua fort.trailing guns=2 n=9 at=5,8"]
        old = c.moves(lead, 1)
        self.assertEqual(c.crossing(old, c.moves(trail, 1)), (30, 2, 11))
        for field, change in (("at=5,8", "at=7,8"), ("ids=d0", "ids=f1"), ("first=5", "first=4"),
                              ("guns=2", "guns=1"), ("result=ok", "result=blocked")):
            with self.assertRaises(ValueError):
                c.crossing(old, c.moves([s.replace(field, change) for s in trail], 1))


if __name__ == "__main__":
    unittest.main()
