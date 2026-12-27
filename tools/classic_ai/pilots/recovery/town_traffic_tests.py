"""Check Classic's wall, garrison and labor audit at a matched cutoff."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import town_traffic as audit


class Traffic(unittest.TestCase):
    def test_wall_tiles_and_receipts(self):
        build = "EE-AI 900 p2 next next.print classic_lua wall.build at={} builders=1 result=ok"
        short = build.format("64,32-65,32")
        gate = "EE-AI 1500 p2 next next.cmd gate n=0 result=ok"
        record = audit.orders([short, build.format("21,17-17,21"), short.replace("ok", "refused"),
                               gate.replace("ok", "refused"), gate, short.replace("p2", "p1"),
                               short.replace("900", "1501")], 2, 1500)
        self.assertEqual((record["walls"], record["short_walls"], record["first_short_ms"]), (2, 1, 900))
        self.assertEqual((record["gates"], record["gate_failures"]), (1, 1))

    def test_multiple_selections_can_be_one_person(self):
        receipt = "EE-AI 410 p1 next next.cmd garrison n=1 a=13 first=6 result=ok"
        pause = "EE-AI 800 p1 next next.print classic_lua promote.wait id=13 room=3 orders=22 first=110"
        record = audit.orders([receipt, receipt.replace("410", "600"), receipt.replace("ok", "refused"),
                               receipt.replace("a=13", "a=14"), pause], 1, 800)
        self.assertEqual((record["orders"], record["selections"], record["workers_sent"]), (3, 3, 1))
        self.assertEqual((record["targets"], record["peak"], record["pauses"]), (2, 2, 1))

    def test_idle_zeroes_and_truncated_window(self):
        samples = {i: dict(ms=i*30000, workers=60, idle=20 if i == 120 else 0, working=55,
                           gather_wood=7, gather_gold=12, gather_iron=9) for i in range(120, 161)}
        record = audit.workforce(samples, 4800000)
        self.assertEqual(record["idle_60_80"], 0.5)
        self.assertIsNone(record["idle_80_100"])
        del samples[134]
        with self.assertRaises(ValueError):
            audit.workforce(samples, 4800000)

    def test_comparison_needs_matching_pair(self):
        a = dict(seed=9, seat=2, sample_ms=5400001, policy="a")
        b = dict(a, policy="b")
        self.assertEqual(list(audit.paired([a, b])), [a, b])
        for bad in ([], [a], [a, a], [a, dict(b, seat=1)], [a, dict(b, sample_ms=5400000)], [a, b, a, b]):
            with self.assertRaises(ValueError):
                list(audit.paired(bad))


if __name__ == "__main__":
    unittest.main()
