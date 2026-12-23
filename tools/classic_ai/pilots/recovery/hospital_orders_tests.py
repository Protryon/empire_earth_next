"""Link hospital orders, visits and loss records in the selected seat."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from hospital_orders import count


def trace(ms, message, seat=1):
    return f"EE-AI {ms} p{seat} {message} | f=0 w=0 s=0 g=0 i=0"


def order(ms, unit):
    return trace(ms, f"next next.cmd build n=1 a=62 b={unit} first=10 result=ok")


def gone(ms, unit, built=1, last=2, distance=13):
    return trace(ms, f"cp building.lost unit=b_hospital id={unit} x=5 y=6 d={distance} built={built} last_owner={last}")


def note(ms, message):
    return trace(ms, "next next.print classic_lua " + message)


def measure(*lines):
    return count(lines, 1, 300000, {"62": "b_hospital", "61": "b_tower"})


class Orders(unittest.TestCase):
    def test_refusals_retries_and_lost_foundations(self):
        d = measure(trace(1, "next next.cmd build n=1 a=62 b=0 result=failed"),
                    trace(1, "next next.cmd build n=1 a=61 b=91 result=ok"),
                    trace(1, "next next.cmd build n=1 a=62 b=92 result=ok", 2),
                    order(100, 8), order(110, 8), gone(120101, 8),
                    order(120102, 9), gone(121000, 9, 0, distance=12), gone(121001, 10, 0, last=-1),
                    order(300001, 11))
        self.assertEqual((d["starts"], d["finished"], d["finished_early"], d["finished_far"]), (2, 1, 0, 1))
        self.assertEqual((d["site"], d["site_repeat"], d["site_far"], d["site_early"], d["other"]), (1, 1, 0, 1, 1))

    def test_orders_before_the_save(self):
        d = measure(gone(5, 42, distance=-1))
        self.assertEqual((d["finished_unknown"], d["finished_far"], d["unmatched"]), (1, 0, 1))

    def test_visits_are_not_unique_users(self):
        d = measure(order(1, 40), note(1, "ward.site id=40 d2=144"),
                    note(4, "clinic.visit id=1 site=40"), note(5, "clinic.end id=1 gain=0 why=gone"),
                    note(9, "clinic.visit id=2 site=40"), note(10, "clinic.end id=2 gain=3 why=well"))
        self.assertEqual((d["at_home"], d["visits"], d["used"], d["well"], d["gained"]), (1, 2, 1, 1, 1))

    def test_reject_unlinked_trace_and_duplicate_removal(self):
        with self.assertRaises(ValueError):
            measure(order(10, 42), note(11, "ward.site id=42 d2=121"))
        with self.assertRaises(ValueError):
            measure(gone(5, 9), gone(6, 9))


if __name__ == "__main__":
    unittest.main()
