"""Checks for a fishing boat temporarily leaving a queued dock."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from copper_fishing_tests import drop, note, train
import copper_launch as launch


WITNESS = note(100000, "dock.berth dock=21 x=3 y=4 boat=94 bx=3 by=5 queue=2 target=7 since=10000")
SEND = "EE-AI 100000 p2 next next.cmd explore n=1 a=0 b=0 ids=af first=94 result=ok reason=none |"
BACK = SEND.replace("explore", "gather").replace("100000", "120000")


class Launch(unittest.TestCase):
    def test_witness_and_commands(self):
        observed = launch.departure([WITNESS], 2, active=False)
        self.assertEqual((observed["berth_ms"], observed["range2"], observed["boat_id"]), (100000, 1, 94))
        self.assertIsNone(observed["back_ms"])
        pilot = launch.departure([WITNESS, SEND, BACK], 2, active=True)
        self.assertEqual(pilot["back_ms"], 120000)
        self.assertEqual(launch.departure([WITNESS, SEND], 1, active=True), {})

    def test_eligibility_and_exact_order(self):
        for line in [WITNESS.replace("since=10000", "since=10001"), WITNESS.replace("bx=3", "bx=11"),
                     WITNESS.replace("target=7", "target=-1"), WITNESS.split(" by=")[0]]:
            with self.assertRaises(ValueError):
                launch.departure([line], 2, active=False)
        with self.assertRaises(ValueError):
            launch.departure([WITNESS, SEND], 2, active=False)
        for cmd in [SEND.replace("n=1", "n=2"), SEND.replace("=94", "=93"), SEND.replace("ok", "fail"),
                    SEND.replace("100000", "100057"), WITNESS]:
            with self.assertRaises(ValueError):
                launch.departure([WITNESS, cmd], 2, active=True)

    def test_observation_clock(self):
        timeline = {1: {"boats": 2, "ms": 40}, 0: {"boats": 1, "ms": 10}, 2: {"boats": 3, "ms": 50}}
        self.assertEqual(launch.launches(timeline, 40),
                         {"fleet_1_ms": 10, "fleet_2_ms": 40, "fleet_3_ms": None})
        records = [drop(60, 1), train(110), drop(110, 2), drop(140, 1), drop(141, 1),
                   drop(145, 3, 480), drop(150, 3), drop(180, 4)]
        deliveries = launch.receipts(records, 2, 100, 150, 1)
        self.assertEqual(list(deliveries.values()), [50, 140, 110, 40, 20, 1, 2])
        self.assertIsNone(launch.receipts(records, 2, 100, 99, 1)["other_food"])
        with self.assertRaises(ValueError):
            launch.receipts([train(110, 0)], 2, 100, 150, 1)
        with self.assertRaises(ValueError):
            launch.receipts([drop(110, 1).replace("res=2", "res=1")], 2, 100, 150, 1)


if __name__ == "__main__":
    unittest.main()
