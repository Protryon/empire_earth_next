"""Test mine access and measured returns against independent log events."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import dark_mines


def trip(at, unit=4, resource=5, store=8):
    return (f"EE-AI {at} p1 - deposit unit={unit} cls=32 res={resource} carried=15 "
            f"amount=19 bonus=0.250 store={store} t={at} | f=25")


class Mines(unittest.TestCase):
    def test_complete_window_and_intervening_jobs(self):
        logs = [trip(10), trip(15), trip(20, 5), trip(25), trip(35, resource=3),
                trip(55), trip(60, store=9), trip(70), trip(75, resource=6),
                trip(80).replace("p1", "p2"), trip(90, resource=6)]
        gold, iron = dark_mines.measure(logs, 1, 10, 75)
        self.assertEqual((gold["loads"], gold["gaps"], gold["median_gap_ms"]), (6, 1, 10))
        self.assertEqual((gold["carried"], gold["credited"], gold["bonus_loads"]), (90, 114, 6))
        self.assertEqual((iron["loads"], iron["gaps"], iron["median_gap_ms"]), (1, 0, None))

    def test_one_sample_per_report_and_only_open_jobs(self):
        logs = ["EE-AI 50 p1 next next.print classic_lua supply.mines kind=gold want=12 assigned=10 "
                "limit=6 from=1,2 omitted=4 sites=20:3,4:4:open/21:5,6:6:full/22:7,8:0:enemy",
                "EE-AI 80 p1 next next.print classic_lua supply.mines kind=gold want=12 assigned=0 "
                "limit=6 from=1,2 omitted=0 sites=20:3,4:0:open",
                "EE-AI 80 p1 cp trips mean=1/3/0/3/2 n=4/7/0/8/2 far=1/2/0/2/0 dropoff=6 nodrop=1/3/0/1/0"]
        gold, iron = dark_mines.measure(logs, 1, 0, 100)
        self.assertEqual((gold["samples"], gold["assigned"], gold["active"], gold["exposed"]), (2, 10, 2, 1))
        self.assertEqual((gold["room"], gold["vacant_samples"], gold["omitted"]), (8, 1, 4))
        self.assertEqual((gold["n"], gold["far"], gold["nodrop"]), (8, 2, 1))
        self.assertEqual((iron["n"], iron["samples"]), (2, 0))

    def test_do_not_silently_reorder_deliveries(self):
        with self.assertRaisesRegex(ValueError, "out of order"):
            list(dark_mines.measure([trip(20), trip(15)], 1, 1, 30))


if __name__ == "__main__":
    unittest.main()
