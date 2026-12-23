"""Checks for classifying a paid naval queue in the land defense probes."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import guard_queues as q


class Queues(unittest.TestCase):
    def setUp(self):
        self.sample = dict(ms=4242, epoch=3, size=3, threat=70, strength=20, queued=1, share=1000,
                           goal=(2640, 0, 0, 1320, 1320), stock=(2807, 40, 101, 428, 600),
                           rate=(246, 12, 0, 15, 60))
        self.unit = dict(free=1, requests=3, production=1, cash=1, budget=0, cost=(30, 0, 0, 0, 30))
        self.note = ("EE-AI 4242 p2 next next.print classic_lua forces.paid id=77 pos=0 tech=6038 "
                     "class=frigate domain=sea kind=ship | f=2807")

    def test_one_slot_seen_by_multiple_managers(self):
        lines = [self.note, self.note, self.note.replace("p2", "p1"), self.note.replace("4242", "4243")]
        data = q.slots(lines, 2, 4242)
        row = q.measure([(self.sample, [self.unit])], data)
        self.assertEqual((row["sea_only"], row["sea_urgent"], row["sea_slots"]), (1, 1, "frigate:1"))
        self.assertEqual((row["empty"], row["urgent"]), (0, 0))

    def test_missing_mixed_and_unobserved(self):
        sample = dict(self.sample, queued=2)
        pair = [(sample, [self.unit])]
        self.assertIsNone(q.measure(pair)["sea_only"])
        data = q.slots([self.note], 2, 4242)
        self.assertEqual(q.measure(pair, data)["unmatched"], 1)
        data[4242][77, 1] = ("spear", "land")
        row = q.measure(pair, data)
        self.assertEqual((row["sea_only"], row["other_queue"], row["unmatched"]), (0, 1, 0))

    def test_exclude_copper_and_invalid_slots(self):
        self.assertEqual(q.measure([(dict(self.sample, epoch=2), [self.unit])])["samples"], 0)
        with self.assertRaises(ValueError):
            q.slots([self.note.replace("pos=0", "pos=-1")], 2, 4242)


if __name__ == "__main__":
    unittest.main()
