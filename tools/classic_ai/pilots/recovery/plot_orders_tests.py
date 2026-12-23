from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from plot_orders import measure


def offer(time=10, site=1, worker=3, fields="short=1 n=0 wait=0", hp=1):
    return f"EE-AI {time} p1 next next.print classic_lua plot.check site={site} worker={worker} hp={hp} {fields} | w=2"


def order(time=10, site=1, worker=3, result="ok"):
    return f"EE-AI {time} p1 next next.cmd repair n=1 a={site} b=0 first={worker} result={result} | w=2"


class Plots(unittest.TestCase):
    def test_one_offer_still_writes_numeric_counts(self):
        row = measure([offer(), order()], 1, 10)
        self.assertEqual([str(row[k]) for k in ("short", "building", "both", "started")], ["1", "0", "0", "0"])

    def test_orders_match_time_site_worker_and_seat(self):
        r = measure([offer(), order(11), order(site=2), order(worker=4), order().replace("p1", "p2"),
                     offer(20), order(20, result="refused"), offer(21), order(21)], 1, 20)
        self.assertEqual((r["offers"], r["unmatched"], r["refused"], r["accepted"]), (2, 1, 1, 0))

    def test_delayed_and_repeated_repairs(self):
        r = measure([offer(), order(), offer(20, fields="short=1 n=2 wait=1"), order(20),
                     offer(30, worker=4, hp=45, fields="short=0 n=3 wait=0"), order(30, worker=4)], 1, 30)
        self.assertEqual((r["short"], r["building"], r["both"], r["started"], r["deferred"]), (2, 2, 1, 1, 1))
        self.assertEqual((r["accepted"], r["workers"], r["sites"], r["most"]), (2, 2, 1, 2))


if __name__ == "__main__":
    unittest.main()
