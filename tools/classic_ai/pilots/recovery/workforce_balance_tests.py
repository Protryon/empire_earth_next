"""Check staffing comparisons on the same seat, jobs and census clock."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import workforce_balance as balance


def report(ms=100, number=10, food=1000, room=20):
    start = f"EE-AI {ms} p2 next next.print classic_lua "
    return [start + "labor.jobs patches=6 wood=4 fields=8 hunt=0 boats=5 spare=12 ceiling=60 land_target=30",
            start + f"t=0 cit={number}/30 boats=5 pop=20/{20 + room} stock={food}/0 gat=0/0/0 want=0/0"]


def receipt(ms, action="train", result="ok", unit=1074):
    return f"EE-AI {ms} p2 next next.cmd {action} n=1 a={unit} result={result} | f=50"


class Workforce(unittest.TestCase):
    def test_previous_format_and_boundaries(self):
        lines = report(99) + report() + report(200, food=999) + report(300, room=19) + report(301)
        data = balance.staffing(lines, 2, 100, 300)
        self.assertEqual((data["samples"], data["missing"], data["rooms20"]), (3, 60, 1))
        old = [x.replace("/30 boats=5", "/35") for x in lines]
        self.assertEqual(balance.staffing(old, 2, 100, 300), data)
        for bad in (lines[:-1], lines[1:], [lines[0], *lines], [lines[0], lines[3]]):
            with self.assertRaises(ValueError):
                balance.staffing(bad, 2, 1, 301)

    def test_no_deficit_transfer_from_a_surplus_minute(self):
        lines = report(number=50) + report(200, food=40)
        data = balance.staffing(lines, 2, 1, 200)
        self.assertEqual((data["short"], data["short_low"], data["missing"]), (1, 1, 20))
        self.assertEqual(balance.staffing(lines, 1, 1, 200)["samples"], 0)

    def test_purchases_are_separate_from_living_headcount(self):
        row = dict(seed=1, seat=2, sample_ms=200, policy="a", workers=10,
                   lost_land=5, land_combat_deaths=3, land_off_map=2)
        lines = [receipt(10), receipt(55, result="failed"), receipt(56, unit=1234), receipt(99)]
        lines.extend(report() + [receipt(150, unit=1451), receipt(200, "cancel"), receipt(201)])
        data = balance.measure(lines, row, 100)
        self.assertEqual((data["workers"], data["net"], data["since"]), (10, 2, 0))
        with self.assertRaises(ValueError):
            balance.measure(lines, row, 201)

    def test_windows_use_the_same_pair_and_end_time(self):
        a, b = (dict(seed=1, seat=2, policy=name, sample_ms=200) for name in ("a", "b"))
        x, y = (dict(r, at_ms=100, end_ms=200) for r in (a, b))
        self.assertEqual(list(balance.windows([a, b], [y, x])), [(a, 100), (b, 100)])
        for rows in ([x], [x, x], [x, y, y], [x, dict(y, seat=1)], [x, dict(y, at_ms=101)],
                     [dict(x, end_ms=300), dict(y, end_ms=300)]):
            with self.assertRaises(ValueError):
                list(balance.windows([a, b], rows))
        with self.assertRaises(ValueError):
            list(balance.windows([a], [x]))
        self.assertEqual(list(balance.windows([a, b], [dict(r, at_ms="") for r in (x, y)])), [])
