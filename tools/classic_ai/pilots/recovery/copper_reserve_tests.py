"""Check the window, payment and draw clocks independently of the final result."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_reserve as reserve


REQUEST = "next.print classic_lua epoch.advance from=1 to=2 t=1800"
RESEARCH = "next.cmd research n=1 a=2 b=1 ids=05 first=5 result=ok reason=none"
REPORT = "next.print classic_lua purchases pending=17/0/0/0 deferred=[reserve_food=5,reserve_iron=12]"
DRAW = "next.print classic_lua copper.draw count=5 scheduled=2500000 target=1800000"


def event(ms, text, player=2):
    return f"EE-AI {ms} p{player} next {text} | f=55 w=130 s=80 g=111 i=50"


def run(events):
    # Values of seven and zero at the two ends. Exclude minute 60.
    samples = {i: dict(ms=i*30_000, army={60: 7, 61: 0, 120: 0}.get(i, 8)) for i in range(121)}
    return reserve.audit(events, samples, 2, reserve.STOP)


class CopperReserve(unittest.TestCase):
    def test_report_counts_are_distinct_from_deferred_unit_counts(self):
        r = run([event(1_800_000, REQUEST), event(1_810_000, REPORT), event(1_820_000, REPORT, 1),
                 event(1_860_000, RESEARCH), event(1_860_000, REPORT), event(1_900_000, RESEARCH)])
        self.assertEqual((r["reports_saving"], r["reports_deferred"], r["reports_iron"], r["reports_food"]),
                         (1, 1, 1, 1))
        self.assertEqual((r["saving_ms"], r["minimum_soldiers"], r["samples_below_eight"]), (60_000, 0, 2))
        self.assertEqual((r["samples_below_eight_30_60"], r["samples_zero_30_60"]), (2, 1))

    def test_censored_order_never_counts_as_paid(self):
        r = run([event(1_830_000, REQUEST), event(1_850_000, RESEARCH.replace("ok", "failed")),
                 event(3_600_001, RESEARCH)])
        self.assertIsNone(r["paid_ms"])
        self.assertIsNone(r["saving_ms"])
        self.assertEqual(r["samples_below_eight"], 2)

    def test_absent_request_still_counts_the_fixed_window(self):
        r = run([event(1_800_000, REQUEST, 1)])
        self.assertIsNone(r["request_ms"])
        self.assertIsNone(r["minimum_soldiers"])
        self.assertEqual((r["samples_below_eight"], r["samples_below_eight_30_60"]), (0, 2))

    def test_payment_needs_request(self):
        with self.assertRaises(ValueError):
            run([event(1_850_000, RESEARCH)])

    def test_perturbation_precedes_each_strategy(self):
        marker = event(1_800_000, DRAW)
        a = dict(seed=23, seat=2, policy="soon", sample_ms=reserve.STOP, **run([marker, event(1_800_000, REQUEST)]))
        b = dict(seed=23, seat=2, policy="wait", sample_ms=reserve.STOP, **run([marker, event(2_500_001, REQUEST)]))
        reserve.compare(a, b)
        for key in ("sample_ms", "seed", "draws", "draw_ms", "seat"):
            with self.assertRaises(ValueError):
                reserve.compare(a, dict(b, **{key: 1}))
        with self.assertRaises(ValueError):
            reserve.compare(a, a)

    def test_repeated_or_late_draw(self):
        marker = event(1_800_000, DRAW)
        for events in ([marker, marker], [event(1_800_001, DRAW)], [event(1_790_000, REQUEST), marker]):
            with self.assertRaises(ValueError):
                run(events)

    def test_incomplete_sample_window(self):
        with self.assertRaises(ValueError):
            reserve.audit([], {}, 1, reserve.STOP)
        with self.assertRaises(ValueError):
            reserve.audit([], {}, 1, reserve.STOP - 1)


if __name__ == "__main__":
    unittest.main()
