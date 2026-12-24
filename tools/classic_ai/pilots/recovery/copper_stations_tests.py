"""Guard arrival and refusal accounting."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_stations as station


def records(*events):
    return list(station.records((f"EE-AI {ms} p2 next next.print {line} | f=0" for ms, line in events), 2))


TASK = "classic_lua army.task id=40 mission=3 aid at=101,33 units=15"
REPAIR = "classic_lua army.station id=40 town=3 missing=101,33 at=77,50"
FIXED = TASK.replace("101,33", "77,50")
ERR = "classic_lua company.failed id=40 at=101,33 leg=99,34 result=refused reason=bad_argument"
ARRIVED = "group id=40 task=defend state=arrived units=15 tx=77 ty=50"


class GuardTest(unittest.TestCase):
    def test_count_assignments_and_arrival(self):
        original = records((1, TASK), (8, ERR), (9, ERR.replace("bad_argument", "limit")),
                           (11, ERR), (14, FIXED), (16, ERR))
        changed = records((1, REPAIR), (1, FIXED), (6, ARRIVED), (9, ARRIVED),
                          (13, REPAIR), (13, FIXED), (14, ARRIVED))
        a, b, c = station.assignments(original, changed)
        self.assertEqual((a["refused"], a["first_refused_ms"], a["last_refused_ms"]), (2, 8, 11))
        self.assertIsNone(a["wait_ms"])
        self.assertEqual((b["wait_ms"], b["views"], b["size"]), (5, 2, 15))
        self.assertEqual((c["wait_ms"], c["first"]), (1, 0))

    def test_retask_or_loss_ends_assignment(self):
        for end in (TASK, ARRIVED.replace("tx=77", "tx=81"), "group gone id=40 task=defend lost=15"):
            sample = records((1, FIXED), (2, end), (3, ARRIVED))
            self.assertIsNone(station.progress(sample, 1, "40", "77,50")["wait_ms"])

    def test_reject_mismatch(self):
        sample = records((1, REPAIR), (1, FIXED))
        for wrong in ([], records((2, TASK)), records((1, FIXED)), records((1, TASK.replace("15", "12")))):
            with self.assertRaises(ValueError):
                list(station.assignments(wrong, sample))
        self.assertEqual(list(station.assignments(records((1, TASK)), records((1, TASK)))), [])


if __name__ == "__main__":
    unittest.main()
