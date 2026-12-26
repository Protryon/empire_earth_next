"""A transfer comparison only represents a column when its members and timing match."""
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import battery_objectives as objectives


def march(at="45,81", members="11,12", names="11:inf04_phalanx,12:gun_siege04_catapult"):
    start = "EE-AI 555 p1 next next.print classic_lua "
    return [start + s + " | w=1" for s in (
        f"army.task id=20 mission=2 territory at={at} units=2",
        f"army.roster id=20 lost=0 at={at} units={members}",
        f"army.march id=20 n=2 at=1 ids={names}",
    )]


class Objectives(unittest.TestCase):
    def test_common_clock_uses_milliseconds(self):
        def run(end):
            series = {1: {0: {"ms": 0}, 30: {"ms": end}}}
            return ("goal", SimpleNamespace(game=(None, None, series)), ())
        self.assertEqual(objectives.last_observation([run(900002), run(899985)], 1), 899985)

    def test_unchanged_raid_and_attacker_ids_across_the_two_destinations(self):
        first = ({"joined": 1}, {"4": "gun", "5": "spear"})
        second = ({"joined": 1}, {"4": "gun", "6": "spear"})
        with patch.object(objectives.transfers, "transfer", side_effect=[first, first, first, second]):
            self.assertEqual(objectives.cohort([1, 2, 3, 4], 1, 10), first)
            with self.assertRaises(ValueError):
                objectives.cohort([1, 2, 3, 4], 1, 10)

    def test_new_goal_with_the_same_column(self):
        group, team, goals = objectives.matched([march(), march("53,82")], 1, 555)
        self.assertEqual((group, list(team), goals), (20, ["11", "12"], ((45, 81), (53, 82))))

    def test_distant_reassignment_needs_surviving_members_and_move(self):
        departure = march(members="11,13,12", names="11:inf04_phalanx,13:inf04_phalanx,12:gun_siege04_catapult")
        departure = [s.replace("units=2", "units=3").replace("n=2", "n=3") for s in departure]
        death = "EE-AI 600 p1 cp unit.death unit=inf04_phalanx id=13 | w=1"
        task = march("63,65")[0].replace("555", "800")
        receipt = "EE-AI 800 p1 next next.cmd move n=2 a=61 b=54 ids=638cdf32 first=11 result=ok reason=none | w=1"
        records = departure + [death, task, receipt]
        group, team, goal = objectives.column(records, 1, 800, retask=True)
        self.assertEqual((group, list(team), goal), (20, ["11", "12"], (63, 65)))
        for before, after in (("p1 cp", "p2 cp"), ("id=13", "id=11"), (" 600 ", " 810 "),
                              ("first=11", "first=12"), ("=638cdf32", "=12345678"), ("=ok", "=busy")):
            with self.assertRaises(ValueError):
                objectives.column([s.replace(before, after) for s in records], 1, 800, retask=True)
        swap = "EE-AI 710 p1 next next.print classic_lua army.swap id=20 old=11 new=90 type=spear | w=1"
        before = [s.replace("11", "90") if "555" in s else s for s in records]
        upgrade = swap.replace("old=11 new=90", "old=90 new=11")
        _, team, _ = objectives.column(before[:-2]+[upgrade]+before[-2:], 1, 800, retask=True)
        self.assertEqual(list(team.items()), [("11", "spear"), ("12", "gun_siege04_catapult")])
        for invalid in (records[:-1], records+[receipt], records+[swap], records[3:]):
            with self.assertRaises(ValueError):
                objectives.column(invalid, 1, 800, retask=True)
        with self.assertRaises(ValueError):
            objectives.column(records, 1, 800)

    def test_completed_roster_restores_dropped_slot_before_an_upgrade(self):
        team = dict.fromkeys(("11", "12", "13"), "spear")
        prefix = "EE-AI 650 p1 next next.print "
        records = [
            prefix + "group id=20 task=attack units=2 | w=1",
            prefix + "group.roster id=20 home=4,5 units=11 | w=1",
            prefix + "group.roster id=20 home=4,5 units=13 | w=1",
            "EE-AI 700 p1 next next.print classic_lua army.swap id=20 old=13 new=14 type=pike | w=1",
            "EE-AI 800 p1 next next.cmd move n=2 first=11 ids="
            + objectives.fingerprint([11, 14]) + " result=ok | w=1",
        ]
        def surviving(lines):
            return objectives.survivors(iter(lines), 1, 20, 555, team, 800)
        self.assertEqual(list(surviving(records).items()), [("11", "spear"), ("14", "pike")])
        for invalid in (records[:2] + records[3:], records[:2] + records[1:2] + records[3:],
                        records[:1] + records[2:0:-1] + records[3:]):
            with self.assertRaises(ValueError):
                surviving(invalid)
        for old, new in (("units=13", "units=42"), (" 650 ", " 800 "),
                         ("units=2 ", "units=3 "), ("ids=", "ids=ff")):
            with self.assertRaises(ValueError):
                surviving([s.replace(old, new) for s in records])

    def test_one_survivor_still_needs_a_matching_receipt(self):
        receipt = "EE-AI 800 p1 next next.cmd move n=1 first=11 ids={} result=ok | w=1"
        def read(uid):
            lines = [receipt.format(objectives.fingerprint([uid]))]
            return objectives.survivors(lines, 1, 20, 555, {"11": "spear"}, 800)
        self.assertEqual(read(11), {"11": "spear"})
        with self.assertRaises(ValueError):
            read(12)

    def test_needs_a_real_territory_change(self):
        for at in ("45,81", "-1,52", "4"):
            with self.assertRaises(ValueError):
                objectives.matched([march(), march(at)], 1, 555)
        lines = march("53,82")
        cases = [lines[:1] + march()[1:], lines+lines[:1], lines[:2]]
        for old, new in (("territory", "location"), ("mission=2", "mission=0"), ("units=2", "units=3"),
                         ("id=20", "id=10"), ("555", "556"), ("p1", "p2")):
            cases.append([line.replace(old,new) for line in lines])
        for case in cases:
            with self.assertRaises(ValueError):
                objectives.matched([march(), case], 1, 555)

    def test_changing_a_member_or_type_invalidates_pair(self):
        for new in (march("53,82", "11,13", "11:inf04_phalanx,13:gun_siege04_catapult"),
                    march("53,82", "12,11", "12:gun_siege04_catapult,11:inf04_phalanx"),
                    march("53,82", "11,12", "11:inf04_phalanx,12:gun_siege06_trebuchet")):
            with self.assertRaises(ValueError):
                objectives.matched([march(), new], 1, 555)


if __name__ == "__main__":
    unittest.main()
