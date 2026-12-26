"""Protect the first decision and its exact group in full-game pursuit comparisons."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import pursuit_orders as pursuit
from siege_escorts_tests import group


def note(t=60, xy="8,4", member=82):
    return (f"EE-AI {t} p1 next next.print classic_lua fort.cover id=7 gun_at=2,3 "
            f"member={member} target=150 at={xy} | f=0 w=0 s=0 g=0 i=0")


class Contact(unittest.TestCase):
    def test_roster_at_first_changed_order(self):
        row, team = pursuit.decision((group(), group()+[note(), note(80)]), 1, 60)
        self.assertEqual((row["distance_sq"], row["target"], row["kind"]), (37, "150", team["82"]))
        self.assertEqual(row["kind"], "inf04_phalanx")
        row, _ = pursuit.decision((group(), group()+[note(member=81)]), 1, 60)
        self.assertEqual(row["kind"], "gun_siege04_catapult")

    def test_require_first_marker_at_the_requested_turn_and_seat(self):
        for logs in ((group(), group()), (group(), group()+[note(59), note()]),
                     (group()+[note()], group()+[note()]), (group(), group()+[note(61)]),
                     (group(), group()+[note().replace("p1 ", "p2 ")])):
            with self.assertRaisesRegex(ValueError, "first pursuit"):
                pursuit.decision(logs, 1, 60)

    def test_radius_roster_and_membership(self):
        for lines, pattern in ((group()+[note(xy="8,3")], "too close"),
                               (group()+[note(member=90)], "different army"),
                               (group(1, 3)+[note()], "different departure"),
                               (group(0)+[note()], "missing siege")):
            with self.assertRaisesRegex(ValueError, pattern):
                pursuit.decision((group(), lines), 1, 60)

    def test_marker_exception_is_specific(self):
        marker = pursuit.rolls.cf.passive_marker
        self.assertEqual(marker("home", "stayGuns", ("lib/groups.lua",)), "fort.cover")
        self.assertIsNone(marker("home", "stayGuns", ("units.lua",)))
        self.assertIsNone(marker("other", "stayGuns", ("lib/groups.lua",)))

    def test_original_attack_and_eligible_member(self):
        row, _ = pursuit.decision((group(), group()+[note()]), 1, 60)
        attack = "attack n=2 a=150 first=82 ids=5243 result=ok"
        other = "attack n=1 a=151 first=83 ids=2445 result=ok"
        pursuit.check_order(row, "stayCrew", [attack], [])
        pursuit.check_order(row, "stayCrew", [other, attack], [other.replace("151", "150")])
        for old in ("move a=150 result=ok", "attack a=150 result=failed", other):
            with self.assertRaisesRegex(ValueError, "original attack"):
                pursuit.check_order(row, "stayCrew", [old], [])
        with self.assertRaisesRegex(ValueError, "original attack"):
            pursuit.check_order(row, "stayCrew", [other, attack], [attack])
        with self.assertRaisesRegex(ValueError, "affected a gun"):
            pursuit.check_order(row | dict(kind="gun_siege04_catapult"), "stayCrew", [attack], [])

    def test_first_changed_attack_batch_can_be_a_different_shooter(self):
        old = "attack n=1 a=151 first=81 ids=1252 result=ok"
        new = "attack n=1 a=151 first=82 ids=1410 result=ok"
        logs = (group(2), group(2))
        row, team = pursuit.focus_decision(logs, 1, 60, (["move", old], ["move", new]))
        self.assertEqual((row["member"], row["next_member"]), ("81", "82"))
        self.assertEqual(row["kind"], team["81"])
        self.assertEqual(row["next_kind"], team["82"])
        self.assertEqual(row["target"], row["next_target"])
        changed = old.replace("151", "152")
        row, _ = pursuit.focus_decision(logs, 1, 60, ([old], [changed]))
        self.assertEqual(row["next_target"], "152")
        for invalid in (old, "move result=ok", new.replace("ok", "failed"), new.replace("82", "99"),
                        old + " reason=none"):
            with self.assertRaises(ValueError):
                pursuit.focus_decision(logs, 1, 60, ([old], [invalid]))
        with self.assertRaisesRegex(ValueError, "different departure"):
            pursuit.focus_decision((group(2), group(2, 5)), 1, 60, ([old], [new]))
        with self.assertRaisesRegex(ValueError, "one siege group"):
            pursuit.focus_decision(logs, 1, 20, ([old], [new]))

    def test_release_may_replace_a_rally_but_both_must_use_the_same_army(self):
        logs = (group(2), group(2))
        move = "move n=1 a=133 b=90 first=82 ids=1212 result=ok"
        attack = "attack n=1 a=133 b=0 first=82 ids=1212 result=ok"
        row, _ = pursuit.focus_decision(logs, 1, 60, ([move], [attack]), release=True)
        self.assertEqual((row["rally_at"], row["target"], row["next_target"]), ("133,90", "", "133"))
        with self.assertRaises(ValueError):
            pursuit.focus_decision(logs, 1, 60, ([move], [attack]))
        for left in (move.replace("82", "99"), move.replace("ok", "failed"), move.replace("move", "build")):
            with self.assertRaises(ValueError):
                pursuit.focus_decision(logs, 1, 60, ([left], [attack]), release=True)

    def test_count_surviving_escorts_at_each_loss(self):
        gun = "gun_siege04_catapult"
        team = {"81": gun, "82": gun, "83": "inf04_phalanx", "84": "inf04_phalanx"}
        lines = [
            "EE-AI 35 p1 cp unit.death unit=inf04_phalanx id=83 killer=2:inf04_phalanx:s | f=0",
            "EE-AI 40 p1 combat hit source=82 victim=150 owner=2 hp=50 | f=0",
            "EE-AI 60 p1 next next.print classic_lua army.swap id=7 old=81 new=91 type=gun_siege06_trebuchet | f=0",
            "EE-AI 70 p1 combat hit source=91 victim=150 owner=2 hp=50 | f=0",
            "EE-AI 80 p1 cp unit.death unit=gun_siege06_trebuchet id=91 killer=2:inf04_phalanx:s | f=0",
            "EE-AI 82 p1 cp unit.death unit=inf04_phalanx id=84 killer=2:inf04_phalanx:s | f=0",
            "EE-AI 90 p1 cp unit.death unit=gun_siege04_catapult id=82 killer=2:b_guard_tower_bronze:t | f=0",
        ]
        deaths = list(pursuit.gun_losses(lines, 1, team, 30, 50, 100))
        self.assertEqual(deaths, [(80, 1, True, "inf04_phalanx"), (90, 0, False, "b_guard_tower_bronze")])
        self.assertEqual(pursuit.cover(deaths, 80, 1)["no_escort"], 0)
        self.assertEqual(pursuit.cover(deaths, 100, 2),
                         dict(no_escort=1, few_escorts=2, no_gun_hit=1, killers="inf04_phalanx b_guard_tower_bronze"))
        with self.assertRaisesRegex(ValueError, "casualties"):
            pursuit.cover(deaths, 100, 1)


if __name__ == "__main__":
    unittest.main()
