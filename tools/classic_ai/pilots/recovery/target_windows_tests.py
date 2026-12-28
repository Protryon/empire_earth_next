from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import target_windows as target
from artillery_windows_tests import line

SHOT = "attack n=2 a=108 b=0 ids=acd first=42 result=ok reason=none"
MOVE = "move n=1 a=10 b=20 ids=ace first=4 result=ok reason=none"


class TargetComparison(unittest.TestCase):
    def test_orders_only_for_that_seat_before_end(self):
        log = [line(10, target.COMMAND + SHOT), line(11, target.COMMAND + MOVE, player=2),
               line(12, "next next.print classic_lua test"), line(13, target.COMMAND + MOVE)]
        self.assertEqual(list(target.commands(log, 1, 13)), [(10, SHOT)])

    def test_keep_equivalent_calls_and_intra_step_order(self):
        other = SHOT.replace("acd", "ade")
        common = [(1, SHOT), (5, MOVE)]
        self.assertEqual(target.decision(common, common), (None, ("", "")))
        self.assertEqual(target.decision(common + [(5, SHOT)], common + [(5, other)]),
                         (5, (SHOT, other)))
        self.assertEqual(target.decision(common, common + [(5, other)]), (5, ("", other)))
        self.assertEqual(target.decision([(1, SHOT)], [(5, SHOT)]), (1, (SHOT, "")))
        self.assertEqual(target.decision([(5, SHOT)], [(5, MOVE)]), (5, (SHOT, MOVE)))

    def test_unrelated_first_difference(self):
        with self.assertRaises(ValueError):
            target.decision([(1, MOVE), (10, SHOT)], [(5, SHOT)])

    def test_epoch_comes_from_latest_own_sample(self):
        log = ["EE-GAME 20 p1 sample epoch=6", "EE-GAME 40 p1 sample epoch=7",
               "EE-GAME 48 p2 sample epoch=8", "EE-GAME 60 p1 sample epoch=8"]
        self.assertIsNone(target.epoch(log, 1, 19))
        self.assertEqual(target.epoch(log, 1, 40), 7)
        self.assertEqual(target.epoch(log, 1, 59), 7)


if __name__ == "__main__":
    unittest.main()
