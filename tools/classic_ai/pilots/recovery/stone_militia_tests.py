"""Checks for Stone militia selection, missing receipts and the age boundary."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import stone_militia as study


def event(ms, text, seat=2):
    return f"EE-AI {ms} p{seat} next {text} | f=1 w=1 s=1 g=1 i=1"


def orders(ms, assessed=4):
    return [
        event(ms, f"next.print classic_lua militia fight citizens=2 soldiers=1 assessed={assessed}"),
        event(ms, "next.members attack ids=4c15293c units=16777365,16777351,16777217"),
        event(ms, "next.cmd attack n=3 a=44 b=0 ids=4c15293c first=16777365 result=ok"),
    ]


def death(ms, worker, killer=1):
    return event(ms, f"next.death unit=citizen id={worker} killer={killer}:spear:s now=fight")


class StoneOrders(unittest.TestCase):
    def test_last_call_and_nonleading_members(self):
        reports = orders(1100, 1) + orders(9000) + [
            death(12000, 16777351), death(69000, 16777217), death(70000, 16777299)]
        row = study.audit(reports, 2, 1000, 60000)
        self.assertEqual((row["volunteers"], row["against_group"]), (4, 2))
        self.assertEqual((row["called_killed"], row["against_many"], row["died_15s"]), (2, 2, 1))
        self.assertEqual((row["stone_killed"], row["died_fighting"]), (1, 2))

    def test_reused_soldier_id_is_not_a_citizen_call(self):
        loss = "EE-AI 2500 p2 cp unit.death unit=inf02_spearman id=16777217 killer=1:archer:s"
        reports = orders(1100) + [loss, death(7500, 16777217)]
        row = study.audit(reports, 2, 1000, 60000)
        self.assertEqual((row["stone_killed"], row["called_killed"]), (1, 0))

    def test_followup_excludes_new_copper_call_or_late_death(self):
        reports = orders(3000) + orders(61000) + [death(62000, 16777351), death(65000, 16777217)]
        row = study.audit(reports, 2, 1000, 60000)
        self.assertEqual((row["militia"], row["called_killed"]), (1, 0))
        row = study.audit(orders(3000) + [death(63001, 16777351), death(64000, 16777217, -1)], 2, 1000, 80000)
        self.assertEqual((row["stone_killed"], row["called_killed"]), (1, 0))

    def test_screen_matches_one_alarm_and_uses_full_enemy_count(self):
        screen = "next.print classic_lua militia.screen sent=1 at=4,8"
        hold = "next.print classic_lua militia.hold at=4,8 soldiers=2 raiders=1 assessed=5"
        lines = [event(500, screen), event(2000, hold, 1), event(4000, screen), event(4000, hold),
                 event(5000, hold.replace("assessed=5", "assessed=2"))]
        row = study.audit(lines, 2, 1000, 10000)
        self.assertEqual((row["outmatched"], row["held"], row["losing_sent"]), (1, 2, 1))
        self.assertEqual((row["limited_visibility"], row["singles"]), (1, 1))
        with self.assertRaisesRegex(ValueError, "sites"):
            study.audit([event(4000, screen), event(4000, hold.replace("4,8", "4,7"))], 2, 1000, 10000)

    def test_refuse_unverified_selection(self):
        a, b, c = orders(1000)
        for tail in ([], [c], [b, c.replace("result=ok", "result=no")],
                     [b, c.replace("4c15293c", "00000000")], [b, c.replace("1000", "1001")]):
            with self.assertRaises(ValueError):
                study.audit([a, *tail], 2, 500, 10000)


if __name__ == "__main__":
    unittest.main()
