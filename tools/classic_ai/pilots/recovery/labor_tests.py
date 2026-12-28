from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import labor


class Labor(unittest.TestCase):
    def test_job_target_includes_boats_and_matches_the_same_step(self):
        jobs = ("EE-AI 1 p1 next next.print classic_lua labor.jobs patches=24 fields=8 hunt=0 wood=15 "
                "boats=6 spare=12 ceiling=61 land_target=55")
        plan = "EE-AI 1 p1 next next.print classic_lua t=1 cit=40/61 gat=0/10/12 want=6/12 stock=5/60"
        data = labor.measure([jobs, plan], 1, 0, None, True)
        self.assertEqual((data["limited"], data["land_peak"], data["last_target"]), (1, 55, 61))
        self.assertEqual(data["enough_land"], 0)
        updated = plan.replace("40/61", "40/55") + " boats=6"
        self.assertEqual(labor.measure([jobs, updated], 1, 0, None, True), data)
        self.assertEqual(labor.measure([updated], 1, 0, None)["last_target"], 61)
        for bad in (updated.replace("40/55", "40/61"), updated.replace("boats=6", "boats=5")):
            with self.assertRaises(ValueError):
                labor.measure([jobs, bad], 1, 0, None, True)
        capped = labor.measure([jobs, plan.replace("40/61", "56/61")], 1, 0, None, True)
        self.assertEqual((capped["enough_land"], capped["full_reserve"], capped["above_target"]), (1, 0, 1))
        for bad in ([jobs], [plan], [jobs, jobs], [jobs.replace("55", "59"), plan],
                    [jobs, plan.replace("AI 1", "AI 2")], [jobs, plan.replace("/61", "/55")]):
            with self.assertRaises(ValueError):
                labor.measure(bad, 1, 0, None, True)

    def test_boats_alone_can_use_the_entire_budget(self):
        budget = dict(boats="8", ceiling="6", land_target="0")
        self.assertEqual(labor.worker_counts(dict(cit="1/0", boats="8"), budget), (1, 6))
        self.assertEqual(labor.worker_counts(dict(cit="1/6"), budget), (1, 6))

    def test_land_headcount_excludes_boats_and_paid_training(self):
        lines = []
        for stamp, citizens in enumerate((14, 15, 26, 27, 28), start=1):
            event = f"EE-AI {stamp} p1 next next.print classic_lua"
            lines.append(event + " labor.jobs patches=0 fields=0 hunt=0 wood=15 boats=10 spare=12 ceiling=243 land_target=27")
            lines.append(event + f" t=1 cit={citizens}/37 gat=0/10/12 want=6/12 stock=5/60")
        lines.append(event + " labor.reopen pending=1 paid=2 add=3")
        data = labor.measure(lines, 1, 0, None, True)
        self.assertEqual((data["enough_land"], data["full_reserve"], data["above_target"]), (4, 2, 1))
        self.assertEqual((data["orders"], data["reopened"]), (0, 3))

    def test_counts_both_citizen_technologies(self):
        lines = [
            "EE-AI 1 p1 next next.cmd train n=1 a=1451 result=ok | f=10",
            "EE-AI 1 p1 next next.cmd train n=0 a=1074 result=refused reason=cannot_afford",
            "EE-AI 1 p1 next next.cmd train n=0 a=1451 result=refused reason=cannot_afford",
            "EE-AI 1 p1 next next.cmd train n=0 a=4023 result=refused reason=cannot_afford",
            "EE-AI 2 p1 next next.cmd cancel n=1 a=1451 result=ok",
        ]
        data = labor.measure(lines, 1, 0, None)
        self.assertEqual((data["orders"], data["under_30"], data["cancels"]), (1, 1, 1))
        self.assertEqual((data["short_steps"], data["short_orders"]), (1, 1))

    def test_receipts_and_refusals(self):
        lines = [
            "EE-AI 1 p1 next next.cmd train n=2 a=1074 result=ok | f=0",
            "EE-AI 2 p2 next next.cmd train n=2 a=1074 result=ok | f=15",
            "EE-AI 2 p1 next next.cmd train n=1 a=1074 result=ok | f=42",
            "EE-AI 2 p1 next next.cmd train n=1 a=1074 result=ok | f=20",
            "EE-AI 2 p1 next next.cmd train n=0 a=4023 result=refused reason=cannot_afford",
            "EE-AI 2 p1 next next.cmd train n=0 a=4038 result=refused reason=cannot_afford",
            "EE-AI 3 p1 next next.cmd train n=0 a=4023 result=refused reason=cannot_afford",
            "EE-AI 3 p1 next next.cmd cancel n=1 a=1074 result=ok",
            "EE-AI 3 p1 next next.print classic_lua labor.trim pending=3 cut=3",
            "EE-AI 4 p1 next next.cmd train n=2 a=1074 result=ok | f=96",
        ]
        data = labor.measure(lines, 1, 2, 3)
        self.assertEqual((data["orders"], data["under_30"], data["cancels"], data["unpaid_trimmed"]), (2, 1, 1, 3))
        self.assertEqual((data["short_steps"], data["short_orders"]), (1, 2))

    def test_deletion_needs_confirmation(self):
        lines = [
            "EE-AI 1 p2 next next.cmd delete n=2 a=0 result=ok",
            "EE-AI 1 p2 next next.print classic_lua army.kill citizens=2 surplus=2",
            "EE-AI 1 p2 cp stats cap=540 pop=301",
            "EE-AI 2 p2 next next.print classic_lua t=1 cit=50/80 gat=5/20/38/5/5/4 want=25/15/6/6/6 stock=5/612/7/8/9",
        ]
        data = labor.measure(lines, 2, 0, None)
        self.assertEqual((data["delete_steps"], data["workers_deleted"], data["room_above_50"]), (1, 2, 1))
        self.assertEqual((data["excess_wood"], data["last_target"]), (1, 80))
        with self.assertRaisesRegex(ValueError, "unmatched worker deletion"):
            labor.measure(lines[1:], 2, 0, None)


if __name__ == "__main__":
    unittest.main()
