"""Compare consecutive orders and consecutive distinct destinations."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_redirects as routes


def move(ms, x):
    return dict(ms=ms, action="move", a=x, b=2, n=1, withdrawal="militia")


class TestRoutes(unittest.TestCase):
    def test_repeat_does_not_erase_a_reversal(self):
        orders = [move(0, 5), move(4000, 16), move(8000, 16), move(12000, 5), move(16000, 5)]
        history = list(routes.history(orders))
        self.assertEqual([x[1] for x in history], [None, "other_change", "repeated", "other_change", "repeated"])
        self.assertEqual([x[2] for x in history], [None, "other_change", "other_change", "turnback", "turnback"])
        death = dict(ms=17500, worker=9, now="move", before_death=orders[-1])
        trace = dict(histories={9: dict(orders=orders)}, casualties=[death])
        data = routes.count(trace, 0, 20000)
        self.assertEqual((data["redirected"], data["turnbacks"], data["distinct_turns"]), (2, 0, 1))
        self.assertEqual((data["dead_after_repeat"], data["dead_after_distinct_turn"]), (1, 1))

    def test_window_excludes_the_next_death_but_preserves_prior_orders(self):
        orders = [move(0, 4), move(4000, 16), move(8000, 4)]
        death = dict(ms=10000, worker=2, now="move", before_death=orders[-1])
        trace = dict(histories={2: dict(orders=orders)}, casualties=[death])
        data = routes.count(trace, 6500, 9999)
        self.assertEqual((data["selections"], data["turnbacks"], data["distinct_turns"]), (1, 1, 1))
        self.assertEqual(data["dead_after_distinct_turn"], 0)

    def test_new_job_or_timeout_starts_another_chain(self):
        a, b = move(100, 1), move(12100, 8)
        self.assertEqual(list(routes.history([a, b]))[-1][1], "other_change")
        for more in ([move(24101, 1)], [dict(ms=13000, action="repair"), move(13100, 1)]):
            self.assertEqual(list(routes.history([a, b, *more]))[-1][1:], (None, None))

    def test_out_of_order_history(self):
        with self.assertRaises(ValueError):
            list(routes.history([move(500, 2), move(200, 5)]))

    def test_tower_withdrawal_can_precede_a_militia_order(self):
        orders = [dict(move(0, 4), withdrawal="tower"), move(4000, 16), move(7000, 4)]
        result = routes.count(dict(histories={5: dict(orders=orders)}, casualties=[]), 0, 8000)
        self.assertEqual((result["selections"], result["distinct_turns"]), (2, 1))


if __name__ == "__main__":
    unittest.main()
