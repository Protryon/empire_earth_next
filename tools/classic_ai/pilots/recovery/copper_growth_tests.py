"""Keep purchases, messages and sample clocks distinct."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_growth as growth
from copper_temple_tests import buy


def message(ms, body):
    return f"EE-AI {ms} p2 next next.print classic_lua army.{body} | f=20"


class TestGrowth(unittest.TestCase):
    def test_a_failed_order_is_not_a_purchase(self):
        failed = buy(2, 3011, 20, outcome="refused").replace("reason=none", "reason=cannot_afford")
        result = growth.counts(growth.history([failed, buy(3, 3011, 10)], 2, 0, 4), 4)
        self.assertEqual((result["mace_refused"], result["mace"]), (1, 1))

    def test_ties_share_one_map(self):
        rows = [dict(minutes=10, seed=s, rank=r, workers=n)
                for s, r, n in [(1, "best", 22), (1, "best", 18), (1, "worst", 10),
                                (2, "best", 2), (2, "worst", 4), (3, "tied", 100)]]
        summary, = growth.summarize(rows)
        self.assertEqual((summary["difference"], summary["higher"], summary["lower"]), (4, 1, 1))
        with self.assertRaises(ValueError):
            list(growth.summarize(rows[:-2]))

    def test_boat_deposits_and_deaths_are_separate_from_training(self):
        lines = ["EE-AI 10 p2 - deposit unit=17 cls=108 res=2 carried=20 amount=20 bonus=0.000",
                 "EE-AI 10 p2 - deposit unit=18 cls=88 res=2 carried=20 amount=20 bonus=0.000",
                 "EE-AI 12 p2 - deposit unit=17 cls=109 res=2 carried=20 amount=20 bonus=0.000",
                 "EE-AI 14 p2 next next.death unit=boat x=20 y=14 id=17"]
        actions = growth.history(lines, 2, 10, 20)
        result = growth.counts(actions, 14)
        self.assertEqual((result["fish"], result["delivered"], result["boats_lost"]), (40, 1, 1))
        self.assertEqual(growth.counts(actions, 13)["boats_lost"], 0)

    def test_two_bows_one_flaming_without_double_counting(self):
        orders = [buy(1, 3019, 50), buy(1, 3018, 20), buy(2, 3011, 20, outcome="refused"),
                  buy(2, 1074, 20, n=2), buy(3, 2000, 10), buy(3, 2009, 0).replace("p2", "p1")]
        buys = growth.counts(growth.history(orders, 2, 1, 2), 2)
        self.assertEqual((buys["bow"], buys["flaming"], buys["mace"]), (2, 1, 0))
        self.assertEqual((buys["citizen"], buys["fisher"], buys["slinger"]), (2, 0, 0))
        self.assertEqual(buys["largest_2m"], 2)

    def test_one_producer_with_open_left_boundary(self):
        starts = [(1, "mace", 2, 1), (10, "horse", 2, 2), (120_001, "spear", 3, 1),
                  (120_002, "mace", 1, 1)]
        self.assertEqual(growth.counts(starts, 120_001)["largest_2m"], 3)
        self.assertEqual(growth.counts(starts, 120_002)["largest_2m"], 4)

    def test_departures_do_not_include_preexisting_raid_or_the_return(self):
        lines = [message(10, "raid done ms=9 sent=6 back=5 why=fled task=retreat"),
                 message(11, "push look n=16 own=41903"),
                 message(12, "push sent=10 enemy=1 town=true"),
                 message(13, "raid sent=12 enemy=1 town=10,10"),
                 message(19, "raid done ms=6 sent=12 back=9 why=fled task=retreat")]
        summary = growth.counts(growth.history(lines, 2, 10, 19), 19)
        self.assertEqual((summary["raids"], summary["raiders"], summary["returned"]), (1, 12, 9))
        self.assertEqual((summary["pushes"], summary["flights"]), (1, 1))

    def test_malformed_order_and_unordered_history(self):
        order = buy(1, 2009, 10)
        partial = order.replace("b=1", "b=5")
        self.assertEqual(growth.history([partial], 2, 0, 3), growth.history([order], 2, 0, 3))
        for lines in [[order.replace("n=1", "n=2")], [buy(2, 3011, 0), buy(1, 3011, 0)]]:
            with self.assertRaises(ValueError):
                growth.history(lines, 2, 0, 3)

    def test_shared_clock_and_ties(self):
        rows = [dict(seed=1, seat=2, roll_ms=10, sample_ms=20, offset=i, deposit_net_advantage=score)
                for i, score in zip(growth.OFFSETS, (10, -1, 2, 10), strict=True)]
        self.assertEqual(growth.rank(rows), ["best", "worst", "middle", "best"])
        self.assertEqual(growth.rank([dict(r, deposit_net_advantage=0) for r in rows]), ["tied"]*4)
        with self.assertRaises(ValueError):
            growth.rank(rows[:-1])
        rows[1]["sample_ms"] += 1
        with self.assertRaises(ValueError):
            growth.rank(rows)


if __name__ == "__main__":
    unittest.main()
