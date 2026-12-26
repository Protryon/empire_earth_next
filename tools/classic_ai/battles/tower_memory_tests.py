"""Verify that sight and recall times belong to the same observed tower."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import tower_memory as t


def event(time, name, fields, side=1):
    return f"debugstring EE-AI {time} p{side} next next.print classic_lua fort.{name} {fields} | f=0"


class Memory(unittest.TestCase):
    first = event(1000, "sight", f"tower=1 type={t.cavalry.s.TOWERS[0]} visible=1000")
    recall = event(2023, "recall", "tower=1 available=2023 seen=1057")

    def test_defended_panel(self):
        cases = t.defended()
        self.assertEqual(len(cases), 48)
        self.assertEqual(sum(m["cover"] for m, _ in cases), 72)

    def test_step_still_runs(self):
        step = "function M.step(view, mem, setup, full_post, siege)\n"
        new = t.observe(step+"    M.init(mem)\nend\n")
        self.assertLess(new.index("fort.sight"), new.index("M.init"))
        with self.assertRaisesRegex(ValueError, "ambiguous"):
            t.observe(step+step)

    def test_use_when_available_to_orders(self):
        row, = t.timeline([self.first, self.recall], 1, 1)
        self.assertEqual(row["delay_ms"], 1023)
        known = event(1000, "recall", "tower=1 available=1000 seen=34")
        row, = t.timeline([self.first, known], 1, 1)
        self.assertEqual(row["delay_ms"], 0)

    def test_mismatched_or_incomplete_events(self):
        for lines in ([self.first], [self.recall], [self.first, self.first], [self.first, self.recall, self.recall],
                      [self.first, self.recall.replace("tower=1", "tower=2")],
                      [self.first, self.recall.replace("seen=1057", "seen=2024")]):
            with self.assertRaises(ValueError):
                t.timeline(lines, 1, 1)
        with self.assertRaisesRegex(ValueError, "wrong observer"):
            t.timeline([self.first, self.recall], 2, 1)


if __name__ == "__main__":
    unittest.main()
