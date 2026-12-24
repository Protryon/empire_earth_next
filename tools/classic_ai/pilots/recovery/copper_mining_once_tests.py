from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_mining_once as guard


class QueueGuard(unittest.TestCase):
    def test_checks_the_last_event(self):
        self.assertEqual(guard.compare_events(["order", "hit"], ["order", "hit"]), 2)
        for bad in ([], ["order"], ["order", "hit", "end"], ["order", "other"]):
            with self.assertRaises(ValueError):
                guard.compare_events(["order", "hit"], bad)
        with self.assertRaises(ValueError):
            guard.compare_events([], [])

    def test_require_both_seats_and_all_draws(self):
        pairs = guard.draws([5101, 5102])
        self.assertEqual(len(pairs), 16)
        rows = [dict(policy="paymine", seed=n, seat=s, offset=i, verified_ticks="")
                for (n, s, i), _ in pairs]
        rows[5]["verified_ticks"] = "100"
        rows.append({**rows[0], "policy": "home", "verified_ticks": "1000"})
        self.assertEqual(guard.draws([5101, 5102], rows), pairs+[((5101, 2, 1), 18000)])
        for bad in (rows[1:], rows+[rows[0]], rows+[dict(rows[0], seed=5103)]):
            with self.assertRaises(ValueError):
                guard.draws([5101, 5102], bad)
        for seeds in ([], [5101, 5101]):
            with self.assertRaises(ValueError):
                guard.draws(seeds)


if __name__ == "__main__":
    unittest.main()
