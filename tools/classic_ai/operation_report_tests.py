"""Regression tests for the strategy timeline in human and duel logs."""

import unittest

import operation_report as report


def entry(ms, state, kind="raid", seat=1, have=0):
    return (f"debugstring EE-AI {ms} p{seat} next next.print classic_lua strategy.operation "
            f"kind={kind} state={state} have={have} need=16 | f=500 w=0")


class OperationTimeline(unittest.TestCase):
    def test_heartbeat_clipping_and_independent_clocks(self):
        lines = ["other line", entry(10, "muster"), entry(15, "home", seat=2),
                 entry(18, "active", "push").removeprefix("debugstring "),
                 entry(25, "muster", have=4), entry(28, "home", "push"),
                 entry(32, "muster", have=15), entry(40, "sent", have=14),
                 entry(42, "active"), entry(44, "cover", have=-1),
                 entry(55, "sent", have=9)]
        totals = report.summarize(report.events(lines, 1), 20, 55)
        self.assertEqual(totals["raid", "muster"], report.Totals(1, 20, 20))
        self.assertEqual(totals["raid", "sent"], report.Totals(1, 2, 2, 14))
        self.assertEqual(totals["raid", "cover"], report.Totals(1, 11, 11))
        self.assertEqual(totals["push", "home"], report.Totals(1, 27, 27))
        for kind in ("raid", "push"):
            self.assertEqual(sum(t.ms for (k, _), t in totals.items() if k == kind), 35)

    def test_actual_departure_only_and_repeated_wait(self):
        lines = [entry(10, "sent", have=35), entry(21, "active"), entry(28, "home"),
                 entry(40, "muster"), entry(50, "home"), entry(54, "home")]
        totals = report.summarize(report.events(lines, 1), 20)
        self.assertEqual(totals["raid", "sent"], report.Totals(1, 1, 1, 0))
        self.assertEqual(totals["raid", "home"], report.Totals(2, 16, 12))

    def test_empty_invalid_and_repeated_trace(self):
        with self.assertRaisesRegex(ValueError, "no operation"):
            report.summarize(report.events([entry(20, "home")], 2))
        with self.assertRaisesRegex(ValueError, "invalid"):
            report.summarize([], 5000, 1000)
        with self.assertRaisesRegex(ValueError, "overlap"):
            list(report.events([entry(20, "home"), entry(12, "home")], 1))
        with self.assertRaisesRegex(ValueError, "unrecognized"):
            list(report.events([entry(20, "muster").replace("need=", "??")], 1))


if __name__ == "__main__":
    unittest.main()
