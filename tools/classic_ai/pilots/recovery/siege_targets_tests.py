"""Require evidence of the same tower in Classic's replay and control."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from siege_targets import assaults, losses, match


ROSTER = "classic_lua push.guns id=8 sent=28 selected=1 candidates=2 owned=3"
AIM = "tactics siege group=8 target=b_guard_tower_bronze at=55,22 from=61,22 siege=1"
DEATH = "unit=b_guard_tower_bronze id=777 x=55 y=22 built=1 last=43 last_owner=1"


class SiegeTargets(unittest.TestCase):
    def test_tower_identity(self):
        attack, = assaults([(12, "next.print", ROSTER), (15, "next.print", AIM)])
        after = list(losses([(22, "building.lost", DEATH)], 1))
        before = list(losses([(48, "building.lost", DEATH.replace("last=43", "last=66"))], 1))
        r, = match(attack, before, after)
        self.assertEqual((r["tower_id"], r["last_attacker"], r["earlier_ms"]), (777, 43, 26))
        replaced = list(losses([(11, "building.lost", DEATH.replace("777", "778"))], 1))
        r, = match(attack, replaced, after)
        self.assertIsNone(r["control_lost_ms"])
        r, = match(attack, before, replaced)
        self.assertIsNone(r["lost_ms"])
        with self.assertRaises(ValueError):
            list(match(attack, before, after + after))

    def test_destruction_requires_finished_tower_and_credited_attacker(self):
        for report in (DEATH.replace("built=1", "built=0"), DEATH.replace("owner=1", "owner=2"),
                       DEATH.replace("guard_tower_bronze", "tower_of_babylon")):
            self.assertFalse(list(losses([(16, "building.lost", report)], 1)))

    def test_roster_without_shots(self):
        attack, = assaults([(3, "next.print", ROSTER)])
        row, = match(attack, [], [])
        self.assertEqual(row["selected"], 1)
        self.assertIsNone(row["aim_ms"])

    def test_missing_and_inconsistent_rosters(self):
        for lines in ([AIM], [ROSTER, ROSTER], [ROSTER, AIM.replace("siege=1", "siege=2")],
                      [ROSTER.replace("owned=3", "owned=1")]):
            with self.subTest(lines=lines), self.assertRaises(ValueError):
                list(assaults((ms, "next.print", line) for ms, line in enumerate(lines)))


if __name__ == "__main__":
    unittest.main()
