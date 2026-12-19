"""Tests for trace attribution in the hospital experiment."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import hospital


def event(at, msg, seat=2):
    return f"debugstring EE-AI {at} p{seat} {msg} | f=0"


SEND = "next next.print classic_lua hospital.send id=12 group=1 site=3 hp=5 max=20 d2=10"
HEAL = "next next.print classic_lua hospital.finish id=12 reason=healed near=1 ms=5000 gain=13"
HIT = "combat hit source=12 victim=55 owner=3 x=1 y=1 hp=4"


class HospitalTests(unittest.TestCase):
    def test_same_unit_can_recover_twice(self):
        data = hospital.inspect([
            event(0, HIT), event(30000, SEND), event(35000, HEAL),
            event(36000, HIT), event(37000, HIT), event(68000, SEND), event(73000, HEAL),
            event(74000, HIT, 3), event(75000, SEND), event(76000, HIT),
        ], 2)
        self.assertEqual(data["sent"], 3)
        self.assertEqual(data["recent_hit"], 1)
        self.assertEqual(data["hit_again"], 1)
        self.assertEqual(data["pending"], 1)
        self.assertEqual(data["healed_near"], 2)
        self.assertEqual(data["hp_gained"], 26)
        self.assertEqual(data["damage"], 16)

    def test_deaths_exclude_pathpoints_and_ships(self):
        units = ["arch03_simple_bowman", "inf03_maceman", "cav03_horseman", "pathpoint", "s04_bronze_galley"]
        lines = [event(0, f"cp unit.death unit={name} x=0") for name in units]
        self.assertEqual(hospital.inspect(lines, 2)["land_deaths"], 3)

    def test_early_death_on_long_route(self):
        lines = [event(0, SEND.replace("d2=10", "d2=401")),
                 event(5000, "next next.print classic_lua hospital.finish id=12 reason=dead near=0 ms=5000 gain=0")]
        data = hospital.inspect(lines, 2)
        self.assertEqual(data["dead_in_5s"], 1)
        self.assertEqual(data["short_completed"], 0)

    def test_duplicate_retreat_is_invalid(self):
        with self.assertRaises(ValueError):
            hospital.inspect([event(0, SEND), event(100, SEND)], 2)


if __name__ == "__main__":
    unittest.main()
