"""Require inventory, assignment and launch to agree in both scripts."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import push_inventory as report


class Inventory(unittest.TestCase):
    def setUp(self):
        self.a = (10, report.TAG + "at_push id=42 class=gun index=0 held=lua role=army group=3 "
                                    "state=arrived phase=wait mission=2")
        self.b = (10, report.TAG + "group id=42 at=6,5 town=5,4 inside=0 hp=10/10 party=10 "
                                    "tgt=0 job=defend")
        self.c = (10, report.TAG + "count n=21 pool=31 towers=140 owned=1 paid=0 sent=0")
        self.column = dict(at_ms=10, group="7", phase=3, sent=21, guns=0, towers=140)

    def test_assignment_and_empty_inventory(self):
        rows = list(report.align([self.column], report.inventory([self.a, self.b, self.c])))
        self.assertEqual((rows[0]["unit"], rows[0]["group"], rows[0]["column"]), ("42", "3", "7"))
        empty = (10, self.c[1].replace("owned=1", "owned=0"))
        self.assertEqual(list(report.inventory([empty]))[0][2], [])

    def test_gun_in_reserve_or_in_line(self):
        for i in (1, 21, 22, 31):
            a = 10, self.a[1].replace("index=0", f"index={i}")
            sent = int(i <= 21)
            c = 10, self.c[1].replace("sent=0", f"sent={sent}")
            guns = list(report.inventory([a, self.b, c]))[0][2]
            self.assertEqual(guns[0]["chosen"], sent)

    def test_mismatches(self):
        for events in ([self.a, self.c], [self.a, self.b, self.a, self.c], [self.a, self.b],
                       [self.a, self.b, (11, self.c[1])], [self.a, self.b, (10, self.c[1].replace("sent=0", "sent=1"))]):
            with self.subTest(events=events), self.assertRaises(ValueError):
                list(report.inventory(events))
        for bad in (dict(at_ms=11), dict(sent=22), dict(guns=1), dict(towers=0), dict(phase=2)):
            with self.subTest(fields=bad), self.assertRaises(ValueError):
                list(report.align([self.column | bad], report.inventory([self.a, self.b, self.c])))


if __name__ == "__main__":
    unittest.main()
