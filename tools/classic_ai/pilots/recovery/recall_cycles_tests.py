import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import recall_cycles


def log(ms, body):
    return f"EE-AI {ms} p1 next {body}"


def recall(ms, x=4):
    return [log(ms, f"next.cmd move n=1 a={x} b=0 first=7 result=ok"),
            log(ms, "next.print classic_lua flee n=1 zones=1")]


def gather(ms):
    return log(ms, "next.cmd gather n=1 a=44 b=0 first=7 result=ok")


class RecallCycles(unittest.TestCase):
    zone = log(100, "next.print classic_lua militia.zone at=0,0 source=militia flee=4")

    def test_radius_age_and_exact_three_seconds(self):
        lines = [self.zone, *recall(200), gather(27100), *recall(30100), gather(30101), *recall(33102)]
        r = recall_cycles.measure(lines, 1)
        self.assertEqual((r["selections"], r["inside"], r["outside"]), (3, 2, 1))
        self.assertEqual((r["no_delivery"], r["repeated"], r["inside_repeated"]), (2, 2, 1))
        self.assertEqual((r["quick"], r["inside_quick"]), (1, 1))

    def test_deposit_at_either_endpoint_excludes_the_trip(self):
        for at in (110, 120):
            r = recall_cycles.measure([self.zone, gather(110), log(at, "deposit unit=7 amount=5"),
                                       *recall(120, 5)], 1)
            self.assertEqual((r["near"], r["quick"]), (1, 0))

    def test_one_recent_hit_is_enough(self):
        lines = [self.zone, gather(110), "EE-AI 111 p2 combat hit owner=1 victim=7 source=3 x=4 y=5",
                 *recall(120, 11)]
        r = recall_cycles.measure(lines, 1)
        self.assertEqual((r["hit"], r["outside"], r["inside_quick"]), (1, 1, 0))
        self.assertEqual(recall_cycles.measure(lines, 1, 119)["orders"], 0)

    def test_multiple_warnings(self):
        self.assertEqual(recall_cycles.location(8, 0, [(0, 0, 4), (0, 0, 8)]), "inside")

    def test_cannot_claim_an_unaccepted_move(self):
        with self.assertRaisesRegex(ValueError, "missing"):
            recall_cycles.measure([self.zone, recall(120)[1]], 1)


if __name__ == "__main__":
    unittest.main()
