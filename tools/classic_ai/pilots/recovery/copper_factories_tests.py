"""Verify separation of missing producers, stock, and the advance reserve."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_factories as f

MARK = ("EE-AI 100 p1 next next.print classic_lua fort.factory group=3 state=wait elapsed=90 "
        "unit=gun_siege04_catapult open=2 pending=2 sites=1 idle=1 total=0 busy=0 live=1 stock=1 "
        "allow=0 reserve=1000 short=- room=300 | f=100 w=200 s=0 g=500 i=100")


class Factory(unittest.TestCase):
    def test_a_gun_needs_its_own_training_receipt_in_the_same_step(self):
        train = "EE-AI 30 p1 next next.cmd train n=1 a=4028 b=1 first=7 result=ok"
        mark = "EE-AI 30 p1 next next.print classic_lua fort.prepaid name=gun_siege04_catapult age=3 army=17"
        self.assertEqual(list(f.purchases([train, mark], 1, 30)), [(30, "gun_siege04_catapult")])
        self.assertEqual(list(f.purchases([train, mark], 1, 29)), [])
        self.assertEqual(list(f.purchases([train, mark], 2, 30)), [])
        for orders in ([train, mark, mark], [train.replace("p1", "p2"), mark],
                       [train.replace("=ok", "=rejected"), mark], [train.replace("30 ", "29 "), mark],
                       [train.replace("4028", "7"), mark], [mark, train]):
            with self.assertRaisesRegex(ValueError, "matching order"):
                list(f.purchases(orders, 1, 30))

    def test_site_budget_and_stock_are_different_reasons_and_late_events_must_match(self):
        base = ["EE-AI 9 p1 next next.print classic_lua build.queue b_siege_factory e=3 | w=100",
                "EE-AI 100 p1 next next.print classic_lua build.start b_siege_factory | w=0"]
        mark = " p1 next next.print classic_lua fort.yard cause="
        trial = [base[0], "EE-AI 25"+mark+"budget x=-1 y=-1", "EE-AI 30"+mark+"budgeted x=-1 y=-1",
                 "EE-AI 100"+mark+"built x=2 y=3", base[1]]
        stats = f.yard_events(base, trial, 1, 90)
        self.assertEqual([stats[k] for k in ("events", "budget", "budgeted", "built")], [2, 1, 1, 0])
        self.assertEqual(f.construction(base, 1, 90), dict(queue_ms=9, build_ms=100, started_by_departure=0))
        with self.assertRaisesRegex(ValueError, "changed event"):
            f.yard_events(base, trial[:-1]+["different"], 1, 90)

    def test_events_and_seat_are_checked_while_other_requests_are_not_pooled(self):
        other = MARK.replace(" p1 ", " p2 ")
        n, rows = f.observe([other, "rest"], [other, MARK, MARK.replace("group=3", "group=4"), "rest"], 1, "3", 10, 110)
        self.assertEqual(n, 2)
        self.assertEqual(len(rows), 1)
        self.assertEqual(rows[0]["ms"], 100)
        self.assertEqual(rows[0]["reserve"], 1000)
        self.assertEqual(rows[0]["short"], "-")
        with self.assertRaisesRegex(ValueError, "changed event"):
            f.observe(["rest"], [MARK, "altered"], 1, "3", 10, 110)

    def test_invalid_observations_cannot_create_positive_evidence(self):
        for marked in ([MARK, MARK], [MARK.replace("idle=1", "idle=2")], [MARK.replace("group=3", "group=2")],
                       [MARK.replace("elapsed=90", "elapsed=85")], [MARK.replace("100 p1", "120 p1")]):
            with self.subTest(marked=marked), self.assertRaises(ValueError):
                f.observe(["end"], marked+["end"], 1, "3", 10, 110)

    def test_each_stage_requires_all_previous_conditions_in_the_same_check(self):
        _, rows = f.observe(["end"], [MARK, "end"], 1, "3", 10, 110)
        data = [dict(rows[0], allow=1, **change) for change in
                (dict(live=-1), dict(room=0), dict(sites=0, idle=0), dict(idle=0), dict(stock=0), {})]
        self.assertEqual(f.cost_stages(data + rows), dict(samples=7, tech_room=5, factory=4,
                                                        free=3, enough=2, permitted=1))


if __name__ == "__main__":
    unittest.main()
