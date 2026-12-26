"""Verify the timer, target, receipts and deposit ledger for one worker."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import work_cycles as cycles


def line(ms, body, context="next"):
    return f"debugstring EE-AI {ms} p2 {context} {body} | w=400"


def command(ms, verb, target=0):
    return line(ms, f"next.cmd {verb} n=1 a={target} b=0 ids=00 first=8 result=ok")


def history(mode):
    events = [command(20, "gather", 50),
              line(20, "next.print cycle.start at=20 id=8 from=7,2 target=50 to=7,8 kind=wood stock=400 ok=ok n=1")]
    if mode == "both":
        events.append(command(10020, "stop"))
    if mode != "keep":
        events.append(command(10020, "gather", 50))
    events.extend([line(10020, "next.print cycle.active at=10020 id=8 x=7 y=8"),
                   line(50000, "deposit unit=8 cls=32 res=3 amount=15", "-"),
                   line(600020, "next.print cycle.end at=600020 id=8 total=15 orders=1")])
    return events


class WorkCycles(unittest.TestCase):
    def test_orders_and_credited_delivery(self):
        for mode in cycles.MODES:
            row = cycles.read(history(mode), 2, "wood", mode)
            self.assertEqual((row["worker"], row["deposits"], row["total"], row["first_ms"]), ("8", 1, 15, 49980))

    def test_require_the_specified_treatment(self):
        for change in (command(10020, "gather", 49), command(9999, "gather", 50),
                       command(10020, "gather", 50).replace("result=ok", "result=no")):
            records = history("both")
            records[3] = change
            with self.subTest(change=change), self.assertRaises(ValueError):
                cycles.read(records, 2, "wood", "both")
        with self.assertRaisesRegex(ValueError, "sequence"):
            cycles.read(history("both"), 2, "wood", "gather")

    def test_a_different_worker_or_stock_change_cannot_explain_the_load(self):
        for old, new in (("unit=8", "unit=7"), ("amount=15", "amount=16"), ("res=3", "res=4")):
            records = [l.replace(old, new) for l in history("keep")]
            with self.subTest(new=new), self.assertRaises(ValueError):
                cycles.read(records, 2, "wood", "keep")

    def test_missing_patch_is_distinct_from_incomplete_test(self):
        self.assertIsNone(cycles.read([line(20, "next.print cycle.missing at=20 kind=gold")], 2, "gold", "both"))
        with self.assertRaisesRegex(ValueError, "incomplete"):
            cycles.read(history("both")[:-1], 2, "wood", "both")


if __name__ == "__main__":
    unittest.main()
