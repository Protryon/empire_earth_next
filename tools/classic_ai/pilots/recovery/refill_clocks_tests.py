"""Use the first paid age after the changed recruitment decision within the common clock."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import refill_clocks as report


def line(ms, body, seat=1):
    return f"EE-AI {ms} p{seat} next {body} | f=10"


class AgeClock(unittest.TestCase):
    def test_age_and_payment(self):
        pay = "next.cmd research n=1 a=5 b=1 result=ok"
        rows = [line(1, pay), line(2, pay, 2), line(3, pay.replace("a=5", "a=6")),
                line(4, pay.replace("ok", "failed")), line(5, pay), line(6, pay)]
        self.assertEqual(report.advance(rows, 1, 2, 6, 4), 5)
        self.assertEqual(report.advance(rows, 2, 2, 6, 4), 2)
        self.assertIsNone(report.advance(rows, 1, 2, 5, 4))

    def test_first_measured_advance(self):
        samples = [dict(seat="local", ms=5, epoch=5), dict(seat="opponent", ms=5, epoch=4),
                   dict(seat="opponent", ms=8, epoch=5)]
        self.assertEqual(report.entered(samples, 2, 2, 8, 4), 8)
        self.assertIsNone(report.entered(samples, 2, 2, 7, 4))

    def test_multiple_estimates_but_only_one_order(self):
        note = "next.print classic_lua refill.wait name="
        rows = [line(7, note+"old eta=3"), line(8, note+"horse eta=19"),
                line(8, note+"gun eta=19"), line(8, "next.print classic_lua army.refill name=pike"),
                line(9, note+"pike eta=1")]
        paid, held = report.decision(rows, 1, 8)
        self.assertEqual(paid, ["pike"])
        self.assertEqual(set(held), {"horse", "gun"})
        self.assertEqual(held["horse"]["eta"], "19")


if __name__ == "__main__":
    unittest.main()
