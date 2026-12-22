"""Trace fixtures for worker cover, renewal and exposure."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from intercept import measure


def order(at, guards=" guards=11,12", seat=2):
    return f"debugstring EE-AI {at} p{seat} next next.print classic_lua hospital.post group=4 troops=2 worker=7 enemy=9{guards} | f=1"


def hit(at, player=3, source=9, victim=7, damage=1):
    return (f"debugstring EE-AI {at} p{player} combat hit source={source} victim={victim} "
            f"owner={5-player} x=3 y=5 hp={damage} | f=1")


class InterceptTests(unittest.TestCase):
    def test_adjacent_reservations_extend_coverage(self):
        events = [hit(9000), order(10000), hit(10000), hit(11000, 2, 12, 9),
                  hit(12000, 2, 11, 9), order(20000), hit(29000), hit(30000)]
        result = measure(events, 2, 0, 40000)
        self.assertEqual(result, dict(orders=2, tracked_orders=2, target_hit=1, windows=1,
                                      observed=1, before=1, first=1, after=1))

    def test_gaps_and_cap_do_not_bias_comparison(self):
        events = [order(15000), order(27000), order(50000)]
        result = measure(events, 2, 0, 55000)
        self.assertEqual(result["tracked_orders"], 2)
        self.assertEqual(result["windows"], 3)
        self.assertEqual(result["observed"], 0)

    def test_legacy_guards_and_unrelated_hits(self):
        events = [order(10000, ""), order(10000, seat=3), hit(11000, 2, 11, 9),
                  hit(15000, damage=0), hit(16000, victim=8), hit(30000)]
        result = measure(events, 2, 0, 40000)
        self.assertEqual(result, dict(orders=1, tracked_orders=0, windows=1, observed=1))

    def test_target_must_match_and_hit_must_be_in_window(self):
        events = [order(10000, " guards=11,0"), hit(12000, 2, 11, 8),
                  hit(13000, 2, 12, 9), hit(14000, 2, 0, 9), hit(20000, 2, 11, 9)]
        result = measure(events, 2, 0, 40000)
        self.assertEqual(result["target_hit"], 0)


if __name__ == "__main__":
    unittest.main()
