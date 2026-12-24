"""Bound event credit to the sampled Classic assault."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import breach_group as log


GUN = "gun_siege04_catapult"
COST = {GUN: 300, "sword": 80}


def report(ms, detail):
    return f"EE-AI {ms} p1 next next.print {detail} | f=1"


def roster(n=2, ids="7,8"):
    return [report(5, f"group id=26 task=attack units={n}"), report(5, f"group.roster id=26 units={ids}")]


def tally(lines):
    return log.follow(lines, 1, 26, COST)


class Assault(unittest.TestCase):
    def test_count_requested_units_separately_from_the_attack_party(self):
        plan = f"classic_lua fort.ranks group=26 slots=3 guns=1 held=0 have=0 kinds={GUN}/1,sword/2"
        gun = f"classic_lua fort.gun group=26 task=attack id=7 type={GUN}"
        rows = [report(1, plan), report(2, gun), report(3, gun), *roster(),
                f"EE-AI 6 p1 cp unit.death unit={GUN} id=7 killer=2:b_guard_tower_middle:t",
                "EE-AI 7 p2 cp unit.death unit=sword id=19 last=8 killer=1:sword:s",
                "EE-AI 8 p2 cp unit.death unit=female_citizen id=21 last=8 killer=1:sword:s"]
        r = tally(rows)
        self.assertEqual((r["requested"], r["guns_requested"], r["held"], r["initial"]), (3, 1, 0, 2))
        self.assertEqual((r["seen_guns"], r["guns_lost"], r["tower_kills"], r["workers"]), (1, 1, 1, 1))
        self.assertEqual((r["units"], r["exchange"], r["end_ms"]), (1, -220, None))
        for wrong in ("held=-1", "guns=2", "slots=4"):
            key = wrong.split("=")[0]
            old = next(v for v in plan.split() if v.startswith(key+"="))
            with self.assertRaisesRegex(ValueError, "choice"):
                tally([report(1, plan.replace(old, wrong)), *roster()])

    def test_roster_chunks_and_transfer(self):
        r = tally([report(4, "group id=26 task=defend units=10"),
                   *roster(29, ",".join(str(i) for i in range(1, 29))), report(5, "group.roster id=26 units=29"),
                   "EE-AI 6 p2 cp building.lost unit=b_wall_bronze id=131 last=29 last_owner=1",
                   report(7, "group id=26 task=attack units=1"), report(7, "group.roster id=26 units=4"),
                   "EE-AI 8 p1 cp unit.death unit=sword id=29 killer=2:sword:s",
                   "EE-AI 9 p2 cp building.lost unit=b_gate_bronze id=132 last=29 last_owner=1",
                   report(10, "group id=26 task=defend units=1"),
                   "EE-AI 11 p1 cp unit.death unit=sword id=4 killer=2:sword:s"])
        self.assertEqual((r["initial"], r["end_ms"], r["walls"], r["gates"], r["lost"]), (29, 10, 1, 0, 0))

    def test_partial_or_duplicate_roster(self):
        for rows in ([], roster()[:1], roster()[1:], roster(3), roster(ids="8,8"),
                     roster()+[report(5, "group.roster id=26 units=8")],
                     roster(3)+[report(8, "group gone id=26")]):
            with self.subTest(rows=rows), self.assertRaises(ValueError):
                tally(rows)

    def test_check_event_ownership_and_time(self):
        death = "EE-AI 8 p1 cp unit.death unit=sword id=7 killer=2:sword:s"
        for extra in (["EE-AI 6 p2 cp building.lost unit=b_house id=32 last=7 last_owner=2"],
                      ["EE-AI 6 p2 cp unit.death unit=sword id=33 last=7 killer=2:sword:s"],
                      [death, death], [death, report(1, "out of time")], [report(9, "budget exceeded")],
                      [death, report(9, "group id=26 task=attack units=1"), report(9, "group.roster id=26 units=7")]):
            with self.subTest(extra=extra), self.assertRaises(ValueError):
                tally(roster()+extra)


if __name__ == "__main__":
    unittest.main()
