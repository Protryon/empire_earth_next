"""Focused Classic interception receipt and replay checks."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import response_orders as responses


def recorded():
    ids = [10, 20, 30]
    checksum = 2166136261
    for unit in ids:
        checksum = ((checksum ^ unit) * 16777619) & 0xffffffff
    return [
        f"EE-AI 100 p1 next next.cmd attack n=3 a=50 b=0 ids={checksum:08x} first=10 result=ok reason=none",
        "EE-AI 100 p1 next next.print classic_lua militia.assign target=50 town=20,30 "
        "rows=10:move:army:defend:4:10,10/20:idle:push:push:5:13,14/30:idle:-:-:0:14,14",
        "EE-AI 100 p1 next next.print classic_lua militia.intercept sent=3 at=12,15 raiders=6",
        "EE-AI 100 p1 next next.print classic_lua militia.approach id=50 at=12,15 raiders=6 "
        "nearby=1 available=11 idle=5 ready=3 | f=9",
    ]


class ResponseTests(unittest.TestCase):
    def test_short_intervals_are_local_to_the_seat_and_previous_order(self):
        def call(at, target, xy, seat=1):
            return (f"EE-AI {at} p{seat} next next.print classic_lua militia.approach id={target} at={xy} "
                    "raiders=6 nearby=1 available=11 idle=5 ready=3")
        lines = [call(1, 1, "2,1"), call(5, 3, "2,1", 2), call(30000, 2, "10,1"),
                 call(40000, 2, "18,2"), call(70000, 2, "18,2"), call(70001, 3, "19,2")]
        self.assertEqual(responses.intervals(lines, 1, 70000),
                         dict(calls=4, selected=12, within_30s=2, same_target=1, within_8_tiles=1))
        with self.assertRaises(ValueError):
            responses.intervals(lines[:1] * 2, 1, 70000)

    def test_orders_match_the_actual_members_at_dispatch(self):
        rows = list(responses.responses(recorded(), 1, 100))
        self.assertEqual(len(rows), 1)
        r = rows[0]
        self.assertEqual((r["idle"], r["idle_available"], r["moving"], r["sent"]), (2, 5, 1, 3))
        self.assertEqual((r["defending"], r["attacking"], r["raiding"]), (1, 1, 0))
        self.assertEqual(list(responses.responses(recorded(), 2, 100)), [])
        self.assertEqual(list(responses.responses(recorded(), 1, 99)), [])

    def test_truncated_or_mismatched_records_fail(self):
        for index, old, new in [(0, "attack ", "move "), (0, "a=50", "a=51"), (0, "n=3", "n=4"),
                                (1, "/20:", "/21:"), (1, "/20:", "/10:"), (1, "100 p1", "101 p1"),
                                (3, "id=50", "id=51"), (3, "ready=3", "ready=4")]:
            lines = recorded()
            lines[index] = lines[index].replace(old, new)
            with self.subTest(old=old, new=new), self.assertRaises(ValueError):
                list(responses.responses(lines, 1, 200))
        for lines in (recorded()[1:], recorded()[:-1], recorded()[:2] + recorded()):
            with self.assertRaises(ValueError):
                list(responses.responses(lines, 1, 200))


if __name__ == "__main__":
    unittest.main()
