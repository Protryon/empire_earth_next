"""Reconcile command receipts, the first delivery and off-map promotions."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import worker_retries as wr


START = "EE-AI 3 p2 cp start exp=,deposits,spending,"
JOB = "EE-AI 41 p2 next next.cmd gather n=1 a=55 first=17 result=ok"


class WorkerRetries(unittest.TestCase):
    def test_split_fishing_from_land_retries_without_losing_unidentified_workers(self):
        rows = wr.ledger([
            START, JOB,
            JOB.replace("first=17", "first=18"),
            JOB.replace("first=17", "first=19").replace("a=55", "a=57"),
            JOB.replace("first=17", "first=20").replace("a=55", "a=58"),
            "EE-AI 42 p2 - deposit unit=17 cls=109 res=2 amount=20",
            "EE-AI 43 p2 - deposit unit=20 cls=480 res=2 amount=15",
            "EE-AI 44 p1 next next.death unit=boat id=19",
            "EE-AI 80 p2 next next.death unit=boat id=19",
        ], 2, 60)
        self.assertEqual([r.kind for r in rows], ["boat", "fish_order", "unknown", "citizen"])
        self.assertEqual([r.credited for r in rows], [20, 0, 0, 15])

    def test_boat_without_a_return_trip(self):
        rows = wr.ledger([
            START, JOB,
            JOB.replace("first=17", "first=18"),
            "EE-AI 42 p2 next next.death unit=boat id=17 killer=3:frigate:n",
            "EE-AI 43 p2 next next.print classic_lua fishing.retry boat=18 from=55 to=57",
        ], 2, 60)
        self.assertEqual([r.kind for r in rows], ["boat", "boat"])
        self.assertTrue(all(r.first_delivery_ms is None for r in rows))

    def test_refusals_do_not_count_and_bonus_counts_once(self):
        rows = wr.ledger([
            START, JOB,
            "EE-AI 43 p2 next next.print classic_lua cutters.exit worker=17 at=1,3 site=55 kind=wood",
            "EE-AI 45 p2 next next.cmd gather n=1 a=33 first=17 result=failed",
            "EE-AI 51 p2 - deposit unit=17 res=3 amount=15",
            "EE-AI 57 p2 next next.cmd gather n=1 a=10 first=17 result=ok",
            "EE-AI 61 p2 - deposit unit=17 res=5 amount=19 carried=15",
            "EE-AI 72 p2 - deposit unit=17 res=5 amount=19 carried=15",
        ], 2, 61)
        worker, = rows
        self.assertEqual((worker.first_order_ms, worker.first_site), (41, 55))
        self.assertEqual((worker.exit_ms, worker.at, worker.exit_site), (43, "1,3", 55))
        self.assertEqual((worker.before_first_delivery, worker.gather, worker.first_delivery_ms), (1, 2, 51))
        self.assertEqual((worker.deliveries, worker.credited, worker.metal), (2, 34, 19))

    def test_every_group_member_counts_and_promotion_is_not_a_combat_loss(self):
        key = wr.game_log.selection_hash([17, 18])
        first, second = wr.ledger([
            START, JOB,
            f"EE-AI 46 p2 next next.members garrison ids={key} units=17,18",
            f"EE-AI 46 p2 next next.cmd garrison n=2 a=44 ids={key} first=17 result=ok",
            "EE-AI 59 p2 next next.death unit=citizen id=17 x=-10000 y=-10000 killer=3:spearman:s",
            "EE-AI 59 p2 next next.death unit=citizen id=18 x=40 y=12 killer=3:spearman:s",
        ], 2, 60)
        self.assertEqual((first.before_first_delivery, second.before_first_delivery), (2, 1))
        self.assertEqual((first.entered_ms, first.combat_death_ms), (59, None))
        self.assertEqual((second.entered_ms, second.combat_death_ms), (None, 59))

    def test_do_not_guess_an_omitted_worker(self):
        with self.assertRaisesRegex(ValueError, "membership"):
            wr.ledger([START, JOB.replace("n=1", "n=2")], 2, 60)

    def test_old_exit_trace_and_current_idle_cutter_are_both_land_jobs(self):
        rows = wr.ledger([
            START, JOB, JOB.replace("first=17", "first=18"),
            "EE-AI 42 p2 next next.print classic_lua cutters.exit worker=17 at=1,4 tree=55 to=2,4",
            "EE-AI 43 p2 next next.print classic_lua cutters.stall worker=18 tree=55 left=500",
        ], 2, 60)
        self.assertEqual([r.kind for r in rows], ["citizen", "citizen"])
        self.assertEqual([r.exit_site for r in rows], [55, None])

    def test_do_not_count_missing_receipts_as_zero(self):
        with self.assertRaisesRegex(ValueError, "deposit tracing"):
            wr.ledger([START.replace("deposits", "other"), JOB], 2, 60)


if __name__ == "__main__":
    unittest.main()
