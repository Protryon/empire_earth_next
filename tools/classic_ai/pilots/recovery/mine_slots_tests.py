"""A search is useful only when it results in an accepted gather."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import mine_slots as slots


class MineSlots(unittest.TestCase):
    def test_first_unused_and_mismatched_markers_do_not_count(self):
        found = "next next.print classic_lua crew.alternate kind=gold worker=8 site=52 skipped=27"
        order = "next next.cmd gather n=1 first=8 a=52 result=ok"
        history = [(120, found), (121, order), (130, found), (130, order.replace("52", "25")),
                   (140, found), (140, order.replace("ok", "failed")), (160, found), (160, order)]
        self.assertEqual(slots.accepted(history, "crew.alternate"), [(160, "8", "52", "gold")])

    def test_unmarked_fallback_can_issue_the_same_order(self):
        order = "next next.cmd gather n=1 first=8 a=52 result=ok"
        control = [(12, order), (13, order.replace("ok", "failed")), (14, order.replace("52", "20"))]
        trial = [(t, "8", "52", "stone") for t in (12, 13, 14, 15)]
        self.assertEqual(slots.earlier_orders(control, trial), (1, 1))
        self.assertEqual(slots.earlier_orders(control, trial[1:]), (0, 0))

    def test_substitution_requires_a_receipt_first(self):
        accepted = 120, "next next.cmd gather n=1 first=8 a=52 result=ok"
        mark = 120, "next next.print classic_lua crew.local kind=stone worker=8 site=52 front=11 skipped=1"
        with self.assertRaises(ValueError):
            slots.accepted([mark, accepted], "crew.local")
        self.assertEqual(slots.accepted([accepted, mark], "crew.local"), [(120, "8", "52", "stone")])

    def test_original_worker_through_new_job_and_death(self):
        deposit = "- deposit unit=8 res=4 amount=15"
        order = "next next.cmd gather n=1 first=8 a=52 result=ok"
        history = [(25, deposit), (30, order), (31, deposit), (32, deposit.replace("unit=8", "unit=9")),
                   (33, order), (34, deposit), (35, deposit.replace("res=4", "res=3")),
                   (36, "next next.death unit=citizen id=8"), (39, deposit)]
        self.assertEqual(slots.worker_window(history, "8", "stone", 30, 39),
                         dict(dead=1, paid=1, first_ms=1, uninterrupted=15, same=30, other_wood=15, own_nonwood=30))
        with self.assertRaises(ValueError):
            slots.worker_window(history, "8", "stone", 30, 40)

    def test_inspection_excludes_already_filled_job(self):
        mark = ("EE-AI 550 p1 next next.print classic_lua crew.short kind=gold worker=100 goal=4 crew=3 used=3 "
                "idle=1 full=0 foe=1 recent=0 empty=0 reach=1 road=0 available=0 offline=0 | w=300")
        row, = slots.vacancies([mark, mark.replace("crew=3", "crew=4"), mark.replace("p1", "p2")], 1)
        self.assertEqual((row["worker"], row["crew"], row["reach"]), (100, 3, 1))


if __name__ == "__main__":
    unittest.main()
