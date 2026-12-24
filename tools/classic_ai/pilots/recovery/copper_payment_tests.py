from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from copper_payment import first_difference

BUILD = "EE-AI 90 p1 next next.cmd build n=1 a=54 result=ok | f=300 w=115 s=3 g=2 i=1"
OBSERVE = "EE-AI 90 p1 next next.print classic_lua build.start b_archery_range"
BUY = "EE-AI 90 p1 next next.cmd research n=1 a=4091 result=ok | f=150 w=15 s=3 g=2 i=1"
MOVE = "EE-AI 90 p1 next next.cmd move n=5 a=39 result=ok | f=300 w=115 s=3 g=2 i=1"


class ReserveTests(unittest.TestCase):
    def test_omitting_the_last_purchase_in_a_turn(self):
        buy = BUY.replace("4091", "4092")
        later = "EE-AI 147 p1 combat hit source=3 victim=4 | f=300 w=115 s=3 g=2 i=1"
        self.assertEqual(first_difference([BUILD, buy], [BUILD, later], 1, "build", 4092), (90, 115))
        for bad in (later.replace("p1", "p2"), later.replace("115", "15"), later.replace("147", "89"),
                    later.replace("combat hit", "next next.cmd gather")):
            with self.assertRaises(ValueError):
                first_difference([BUILD, buy], [BUILD, bad], 1, "build", 4092)
        with self.assertRaises(ValueError):
            first_difference([BUILD, BUY], [BUILD, later], 1, "build", 4092)

    def test_payment_after_spending(self):
        self.assertEqual(first_difference([BUILD, OBSERVE, BUY], [BUILD, OBSERVE, MOVE], 1, "build"),
                         (90, 115))

    def test_train_then_metal_working_at_end_of_turn(self):
        train = BUILD.replace("build", "train")
        later = "EE-AI 375 p1 combat hit source=3 victim=4 | f=300 w=115 s=3 g=2 i=1"
        self.assertEqual(first_difference([train, BUY], [train, later], 1, "train"), (90, 115))
        for bad in (later.replace("375", "1090"), later.replace("375", "90"),
                    later.replace("p1", "p2"), later.replace("w=115", "w=15")):
            with self.assertRaises(ValueError):
                first_difference([train, BUY], [train, bad], 1, "train")

    def test_same_event_stream(self):
        self.assertEqual(first_difference([BUILD, BUY], [BUILD, BUY], 1, None), (None, None))
        with self.assertRaises(ValueError):
            first_difference([BUILD, BUY], [BUILD, BUY], 1, "build")

    def test_trace_must_be_complete_through_the_first_change(self):
        for left, right in (([BUILD, BUY], [BUILD]), ([BUILD], [BUILD, MOVE]),
                            ([BUILD, BUY], [BUILD, MOVE])):
            with self.subTest(left=left, right=right), self.assertRaises(ValueError):
                first_difference(left, right, 1, None)

    def test_first_change_requires_matching_previous_purchase(self):
        for previous in (BUILD.replace("90 ", "89 "), BUILD.replace("p1", "p2"),
                         BUILD.replace("ok", "denied"), BUILD.replace("build", "train"),
                         BUILD.replace("115", "215")):
            with self.subTest(previous=previous), self.assertRaises(ValueError):
                first_difference([previous, BUY], [previous, MOVE], 1, "build")

    def test_all_five_balances(self):
        with self.assertRaises(ValueError):
            first_difference([BUILD, BUY.replace("i=1", "i=0")], [BUILD, MOVE], 1, "build")
        with self.assertRaises(ValueError):
            first_difference([BUILD, BUY], [BUILD, MOVE.replace("115", "116")], 1, "build")


if __name__ == "__main__":
    unittest.main()
