"""A matched wall loss is distinct from an order to use its opening."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import breach_follow as breach


def note(time, body):
    return f"EE-AI {time} p1 next next.print classic_lua {body}"


class Breaches(unittest.TestCase):
    march = note(12, "army.march id=2 n=2 at=1 ids=11:gun_siege04_catapult,12:inf02_spearman")
    raid = note(12, "party.sent id=2 n=2 phase=3 members=11,12")
    volley = note(23, "fort.volley group=2 target=83 at=4,8 gun=11 task=raid type=b_wall_bronze")
    lost = ("EE-AI 30 p2 cp building.lost unit=b_wall_bronze id=83 x=4 y=8 built=1 "
            "last=11 last_owner=1")
    opened = note(35, "fort.passage group=2 task=raid target=83 at=4,8")

    def test_raid_army_push_and_upgrade(self):
        for group in (self.raid, self.march, self.raid.replace("party", "push")):
            loss, order, team, departed = breach.assignment([group, self.volley, self.lost], 1, 30)
            self.assertEqual((loss, order["group"], list(team), departed),
                             (("83", 4, 8, "11", 1), "2", ["11", "12"], 12))
        swap = note(20, "army.swap id=2 old=11 new=13 type=gun_siege06_trebuchet")
        source = [self.march, swap, self.volley.replace("gun=11", "gun=13"), self.lost]
        self.assertEqual(breach.assignment(source, 1, 30)[1]["gun"], "13")

    def test_survivors_include_upgrades_and_exclude_earlier_deaths(self):
        swap = note(20, "army.swap id=2 old=11 new=13 type=gun_siege06_trebuchet")
        lines = [self.march, swap, self.volley.replace("gun=11", "gun=13"), self.lost]
        death = "EE-AI 30 p1 cp unit.death unit=gun_siege06_trebuchet id=13"
        anchor = breach.assignment(lines, 1, 30)
        self.assertEqual(breach.surviving(lines + [death], 1, 30, anchor), 1)
        for other in ("EE-AI 31", "EE-AI 11"):
            self.assertEqual(breach.surviving(lines + [death.replace("EE-AI 30", other)], 1, 30, anchor), 2)
        with self.assertRaises(ValueError):
            breach.surviving(lines + [death, death.replace("id=13", "id=11")], 1, 30, anchor)

    def test_raids_and_pushes_keep_upgraded_guns_and_kill_credit(self):
        for role in ("party", "push"):
            swap = note(20, f"{role}.swap id=2 old=11 new=13")
            lines = [self.raid.replace("party", role), swap, self.volley.replace("gun=11", "gun=13"), self.lost]
            _, order, team, sent = breach.assignment(lines, 1, 30)
            self.assertEqual(order["gun"], "13")
            lines.append("EE-AI 31 p2 cp unit.death unit=horse id=29 last=13")
            fight = breach.march.fight(lines, 1, team, 31, 50, {"horse": 110}, group=2, departed=sent)
            self.assertEqual(fight["killed"], 110)
            with self.assertRaises(ValueError):
                breach.assignment(lines + [swap], 1, 30)

    def test_ambiguous_or_unmatched_dispatch_is_rejected(self):
        for changes in ([self.raid, self.raid], [self.march, self.raid],
                        [self.march.replace("at=1", "at=2")], [self.raid.replace("n=2", "n=3")],
                        [self.raid.replace("11,12", "12,12")], [self.raid.replace("11,12", "12,13")]):
            with self.assertRaises(ValueError):
                breach.assignment([*changes, self.volley, self.lost], 1, 30)
        for loss in ([], [self.lost, self.lost], [self.lost.replace("built=1", "built=2")],
                     [self.lost.replace("x=4", "x=5")], [self.lost.replace("last_owner=1", "last_owner=2")]):
            with self.assertRaises(ValueError):
                breach.assignment([self.raid, self.volley, *loss], 1, 30)

    def test_same_coordinates_do_not_make_a_foundation_a_completed_wall(self):
        foundation = self.lost.replace("built=1", "built=0")
        loss, *_ = breach.assignment([self.raid, self.volley, foundation], 1, 30)
        self.assertEqual(loss, ("83", 4, 8, "11", 0))
        self.assertNotEqual(loss, breach.wall([self.lost], 1, 30))

    def test_another_target_or_another_groups_opening_does_not_count(self):
        loss, order, _, _ = breach.assignment([self.raid, self.volley, self.lost], 1, 30)
        def read(*lines):
            return breach.passages(lines, 1, 30, 100, order, loss)

        along = note(52, "fort.volley group=2 target=93 type=b_gate_bronze at=8,8")
        target = note(60, "fort.volley group=2 target=95 type=b_wall_bronze at=5,9")
        self.assertIsNone(read(self.opened.replace("group=2", "group=1"), along)["notice_ms"])
        result = read(self.opened, along, along, target)
        self.assertEqual(result, dict(notice_ms=5, next_ms=22, next_type="b_gate_bronze",
                                      next_xy="8,8", aligned_targets=1))
        for other in (along.replace("8,8", "4,8"),
                      along.replace("8,8", "4,19"), along.replace("52", "100"), target):
            self.assertEqual(read(other)["aligned_targets"], 0)
        for data in ([self.opened]*2, [self.opened.replace("4,8", "4,9")]):
            with self.assertRaises(ValueError):
                read(*data)


if __name__ == "__main__":
    unittest.main()
