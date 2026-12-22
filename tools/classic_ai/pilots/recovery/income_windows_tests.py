"""Exercise the Classic advance forecasts without a simulator."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import income_windows as windows


def line(ms, event, seat=2):
    return f"EE-AI {ms} p{seat} {event} | f=100 w=300 s=30 g=60 i=10"


def delivered(ms, n, seat=2):
    return line(ms, f"- deposit unit=1 res=5 carried=15 amount={n}", seat)


def request(ms):
    return line(ms, "next next.print classic_lua epoch.advance from=2 to=3")


def report(ms):
    return line(ms, "next next.print classic_lua demand t2=100/0/0/120/10")


def pay(ms, result="ok", tech=3):
    return line(ms, f"next next.cmd research n=1 a={tech} result={result}")


class Forecast(unittest.TestCase):
    def test_use_longest_wait_and_round_up_to_milliseconds(self):
        self.assertEqual(windows.forecast([110, 0, 0, 100, 100], [100, 0, 0, 70, 90],
                                          [100, 0, 0, 30, 7]), (85715, "iron"))
        self.assertEqual(windows.forecast([0] * 5, [0] * 5, [0] * 5), (0, ""))

    def test_missing_income_is_an_unknown_wait(self):
        self.assertEqual(windows.forecast([10] * 5, [10] * 4 + [0], [100] * 4 + [0]), (None, "iron"))

    def test_three_real_minutes_of_credits_and_no_future_information(self):
        lines = [delivered(20_000, 999), delivered(20_001, 15), delivered(140_000, 30),
                 delivered(140_001, 60), delivered(148_000, 999, 1),
                 request(193_000), report(200_000), delivered(200_000, 99), report(230_000),
                 pay(251_000, "blocked"), pay(252_000, tech=25), pay(270_000)]
        point, = windows.observations(lines, 2)
        self.assertEqual(point["at_ms"], 200_000)
        self.assertEqual(point["remaining_ms"], 70_000)
        self.assertEqual((point["last_rate"], point["steady_rate"], point["mean_rate"]),
                         ("0/0/0/60/0", "0/0/0/45/0", "0/0/0/35/0"))
        self.assertEqual((point["last_ms"], point["steady_ms"], point["mean_ms"]),
                         (60_000, 80_000, 102_858))

    def test_keep_unpaid_orders_and_payment_before_first_report(self):
        lines = [delivered(10, 60), request(20), pay(21), request(30), report(31), report(180_030),
                 report(360_030), report(540_030)]
        paid, start, middle, late = windows.observations(lines, 2)
        self.assertEqual((paid["paid_ms"], paid["minute"]), (21, None))
        self.assertEqual([p["minute"] for p in (start, middle, late)], [0, 3, 6])
        self.assertIsNone(late["remaining_ms"])
        self.assertIsNone(middle["mean_ms"])

    def test_reject_incomplete_traces(self):
        for lines in ([request(10)], [delivered(10, -1)]):
            with self.assertRaises(ValueError):
                list(windows.observations(lines, 2))


if __name__ == "__main__":
    unittest.main()
