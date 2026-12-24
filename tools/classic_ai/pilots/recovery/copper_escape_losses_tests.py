"""Only prior samples and accepted orders can describe a retreat casualty."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_escape_losses as escape


def recall(ms, x=14):
    return dict(ms=ms, withdrawal="militia", action="move", a=x, b=20)


def death(last, ms=40_000):
    return dict(worker=7, ms=ms, now="move", d=12, tower=6, own=0, before_death=last, before_contact=None)


class EscapeTests(unittest.TestCase):
    def test_last_accepted_tile_and_clock(self):
        a, b, c = recall(3000), recall(15000, 21), recall(27000)
        counts = escape.tally(death(c), [a, b, c, recall(40000, 16)])
        self.assertEqual((counts["fleeing"], counts["redirect"], counts["reversal"]), (1, 1, 1))
        self.assertEqual(counts["repeat"], 0)
        self.assertFalse(escape.tally(death(c), [recall(14999), c])["repeat"])
        self.assertTrue(escape.tally(death(c), [recall(15000), c])["repeat"])
        with self.assertRaisesRegex(ValueError, "final order"):
            escape.tally(death(b), [a, b, c])

    def test_new_job_unknown_order_and_stationary_death(self):
        job = dict(ms=32000, action="gather")
        result = escape.tally(death(job), [recall(20000), job])
        self.assertEqual((result["moving_other"], result["job_after_recall"], result["fleeing"]), (1, 1, 0))
        result = escape.tally(death(None), [])
        self.assertEqual((result["moving_unknown"], result["moving_other"], result["fleeing"]), (1, 0, 0))
        d = death(recall(20000)) | {"now": "idle"}
        self.assertEqual(escape.tally(d, [recall(20000)])["moving"], 0)

    def test_count_until_cutoff_with_prior_income_and_stock(self):
        samples = [dict(ms=0, age=1, staffed=0, food_5=0, stock=0),
                   dict(ms=10_000, age=2, staffed=7, food_5=600, stock=199),
                   dict(ms=20_000, age=3, staffed=8, food_5=599, stock=200),
                   dict(ms=30_000, age=3, staffed=9, food_5=601, stock=0)]
        report = dict(histories={7: {"orders": []}},
                      casualties=[death(None, t) for t in (9999, 10000, 10001, 30000, 30001)])
        groups = escape.split(report, samples, 40, 10000, 30000)
        self.assertEqual({k: c["dead"] for k, c in groups.items()},
                         {(False, False, False, False): 1, (True, False, True, False): 1,
                          (True, True, False, True): 1})
        with self.assertRaisesRegex(ValueError, "window"):
            escape.split(report, samples, 40, 10000, 25000)


if __name__ == "__main__":
    unittest.main()
