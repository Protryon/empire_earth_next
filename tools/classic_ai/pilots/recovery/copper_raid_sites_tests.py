"""Follow actual party members and preserve full intervals around a mine diversion."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_raid_sites as sites


def out(ms, text, p=1):
    return f"EE-AI {ms} p{p} next next.print {text} | f=0"


def hit(ms, source, target, x, player):
    return (f"EE-AI {ms} p{player} combat hit source={source} victim={target} owner={3-player} "
            f"x={x} y=22 hp=82 | f=0")


SWITCH = "party.mine id=12 crew=3 age=500 from=23,24 to=15,22"
AIM = "group next id=12 task=raid to=15,22"


class Destinations(unittest.TestCase):
    def test_match_destination_and_party(self):
        lines = [out(10, SWITCH, p=2), out(11, SWITCH), out(11, AIM)]
        goal, = sites.diversions(lines, 1)
        self.assertEqual((goal["at_ms"], goal["group"], goal["count"], goal["age_ms"]), (11, "12", 3, 500))
        now, = sites.diversions([out(10, SWITCH.replace("crew=3 age=500", "busy=4")), out(10, AIM)], 1)
        self.assertEqual((now["count"], now["age_ms"]), (4, 0))
        for lines in ([out(10, SWITCH)], [out(10, SWITCH), out(12, AIM)],
                      [out(10, SWITCH), out(10, AIM.replace("raid", "push"))],
                      [out(10, SWITCH), out(10, AIM.replace("15,22", "15,21"))],
                      [out(10, SWITCH.replace("23,24", "15,22"))]):
            with self.assertRaises(ValueError):
                list(sites.diversions(lines, 1))

    def test_roster_and_victim_coordinate(self):
        goal, = sites.diversions([out(100, SWITCH), out(100, AIM)], 1)
        lines = [out(40, "classic_lua party.sent id=12 members=1,2 n=2 phase=2"),
                 hit(60, 1, 20, 15, 1), out(100, AIM.replace("15,22", "19,22")), hit(102, 8, 1, 18, 2),
                 hit(103, 2, 9, 13, 1), out(104, "classic_lua party.swap id=12 old=1 new=3"),
                 hit(105, 8, 1, 15, 2), hit(106, 7, 3, 19, 2), hit(107, 3, 9, 12, 1),
                 out(109, AIM), out(111, "group gone id=12 task=raid lost=2"), hit(115, 2, 9, 15, 1)]
        r = sites.contacts(lines, 1, goal, 300)
        self.assertEqual((r["roster"], r["target_wait_ms"], r["tracking_ms"]), (1, 9, 11))
        self.assertEqual((r["closest_dealt2"], r["hits_dealt_near"]), (4, 2))
        self.assertEqual((r["closest_taken2"], r["hits_taken_near"]), (9, 1))
        self.assertIsNone(sites.contacts(lines, 1, goal, 108)["target_wait_ms"])

    def test_do_not_impute_deliveries_or_missing_minutes(self):
        goal, = sites.diversions([out(500000, SWITCH), out(500000, AIM)], 1)
        loads = [sites.recovery.Load(t, "1", "gold", 15, k, 0)
                 for t, k in ((200000, 2), (500000, 2), (500001, 8), (800000, 2), (800001, 2))]
        ore = {2: ("gold", 15, 22)}
        r = sites.payments(goal, 800001, ore, loads)
        self.assertEqual((r["paid_before"], r["paid_five"], r["paid_ten"]), (15, 15, None))
        self.assertEqual(sites.payments(goal, 1100000, ore, loads)["paid_ten"], 15)
        self.assertIsNone(sites.payments(goal, 1100000, {}, loads)["paid_five"])
        with self.assertRaises(ValueError):
            sites.payments(goal, 1100000, ore | {4: ("iron", 15, 22)}, loads)


if __name__ == "__main__":
    unittest.main()
