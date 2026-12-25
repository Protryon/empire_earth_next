"""Check the payment preceding a changed battle and the named weapon's first target."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_range as trace


CALL = ("EE-AI 900 p1 next next.print classic_lua fort.range group=2 gun=4 type=gun_siege04_catapult"
        " range=700 level=1 price=0/100/0/100/0 stock=80/170/13/120/5 | f=80 w=70 s=13 g=20 i=5")
A = dict(seed=11, seat=1, offset=0, policy="plain", sample_ms=2000, end_ms=3000)
B = dict(A, policy="test", tick_ms=950, order_ms=1300)


def order(ms, gun=4, reach=700, kind="b_guard_tower_bronze"):
    return (f"EE-AI {ms} p1 next next.print classic_lua fort.volley group=2 gun={gun} range={reach}"
            f" reply=600 target=90 type={kind}")


class Range(unittest.TestCase):
    def test_upgrade_precedes_first_changed_command_and_payment_is_exact(self):
        x = trace.first_payment(["a", "next"], ["a", CALL, "next"], B)
        self.assertEqual((x["prefix"], x["paid_ms"], x["gun"]), (1, 900, "4"))
        self.assertIsNone(trace.first_payment(["a"], ["a"], A))
        for bad in (CALL.replace("w=70", "w=170"), CALL.replace("p1", "p2"),
                    CALL.replace("level=1", "level=2")):
            with self.assertRaises(ValueError):
                trace.first_payment([], [bad], B)
        with self.assertRaises(ValueError):
            trace.first_payment([], [], B)
        with self.assertRaises(ValueError):
            trace.first_payment([CALL], [CALL], A)
        for key in ("tick_ms", "opponent_ms", "order_ms"):
            with self.assertRaises(ValueError):
                trace.first_payment([], [CALL], dict(B, **{key:899}))

    def test_use_the_first_roster_with_the_gun_in_this_party(self):
        events = ["EE-AI 10 p1 next next.print classic_lua party.sent id=1 n=1 members=4",
                  "EE-AI 12 p2 next next.print classic_lua party.sent id=2 n=1 members=4",
                  "EE-AI 18 p1 next next.print classic_lua party.sent id=2 n=2 members=5,7",
                  "EE-AI 19 p1 next next.print classic_lua party.swap id=2 old=5 new=4",
                  "EE-AI 25 p1 next next.print group.roster id=2 units=4,7",
                  order(30), order(33, gun=7), order(34, gun=9),
                  "EE-AI 55 p1 next next.print group.roster id=2 units=4,7,9"]
        got = [(r["joined"], r["observation"]) for r in trace.assignments(events, 1, 100)]
        self.assertEqual(got, [(19, "party.swap"), (18, "party.sent"), (None, None)])

    def test_compare_only_the_ordered_gun_and_window(self):
        head = [order(30), order(200, kind="b_wall_bronze")]
        a = head + [order(1200)]
        b = head + [CALL, order(1200, gun=5), order(1300, reach=805),
                    "EE-AI 1400 p1 combat hit source=4 victim=90 owner=2 hp=71",
                    "EE-AI 1410 p2 combat hit source=90 victim=4 owner=1 hp=15",
                    "EE-AI 1500 p1 cp unit.death id=4 killer=2:b_guard_tower_bronze:b",
                    order(2000)]
        totals = dict(guns=3, batteries=1, guns_lost=1)
        with patch.object(trace, "source", side_effect=(a, b)), \
                patch.object(trace.cf.escort.fort, "inspect", return_value=(totals, None, None, None)):
            left, right = trace.compare([A, B], [])
        self.assertEqual((right["trained"], right["special_orders"], right["dead"]), (3, 1, 1))
        self.assertEqual((left["orders"], left["increased_ms"], left["hits"]), (1, None, 0))
        self.assertEqual((right["first_ms"], right["increased_ms"], right["hits"]), (1300, 1300, 1))
        self.assertEqual((right["damage"], right["received"], right["lost_on_order"]), (71, 15, 1))
        with patch.object(trace, "source", return_value=b):
            self.assertEqual(len(list(trace.tower_orders([B], []))), 3)
            self.assertEqual(len(list(trace.tower_orders([B], [], True))), 4)
            with self.assertRaises(ValueError):
                list(trace.tower_orders([B, B], []))


if __name__ == "__main__":
    unittest.main()
