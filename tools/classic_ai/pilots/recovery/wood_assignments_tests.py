"""Only a confirmed worker assignment can cut short a trip to a warned tree."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from wood_assignments import audit


def order(t, verb="gather", uid=4, target=51, n=1, status="ok"):
    return t, "next.cmd", f"{verb} first={uid} a={target} n={n} result={status}"


def died(t, uid=4, hit=12, doing="build"):
    return (t, "next.death", f"unit=citizen id={uid} x=5 y=8 d=12 killer=2:bow:s doing={doing} now={doing} hit={hit}")


def warning(t, at=100, uid=4, tree=51, until=0):
    return t, "next.print", f"classic_lua cutters.loss worker={uid} tree={tree} order={at} until_ms={until}"


class Assignments(unittest.TestCase):
    def test_first_accepted_job_and_first_hit(self):
        for kind in ("build", "repair", "wall", "garrison"):
            events = [order(100), order(120, kind), order(140, "repair"), died(165), warning(171)]
            row, = audit(events, start=161)
            self.assertEqual((row["job"], row["reassigned_ms"], row["hit_ms"], row["before_hit"]),
                             (kind, 120, 153, 1))
            self.assertFalse(list(audit(events, start=166)))

    def test_cannot_claim_an_earlier_reassignment(self):
        for hit in (-1, 45, 50):
            row, = audit([order(100), order(120, "repair"), died(165, hit=hit), warning(168)])
            self.assertFalse(row["before_hit"])
        for cmd in (order(120, "wall", n=2), order(120, "build", uid=5), order(120, "repair", status="bad")):
            row, = audit([order(100), cmd, died(165), warning(168)])
            self.assertFalse(row["job"])

    def test_new_gather_replaces_a_previous_job(self):
        records = [order(80), order(90, "repair"), order(100), died(165, doing="wood"), warning(170)]
        row, = audit(records)
        self.assertEqual((row["job"], row["order_ms"], row["doing"]), ("", 100, "wood"))
        self.assertFalse(row["warned_at_dispatch"])

    def test_dispatch_windows_ignore_future_or_expired_warnings(self):
        first = [order(100), died(120), warning(130, until=200)]
        for when, active in [(129, 0), (131, 1), (199, 1), (200, 0)]:
            for tree in (51, 65):
                second = [(when, "next.print", "classic_lua cutters.offer worker=6 tree=51 dest=0"),
                          order(when, uid=6, target=tree), died(230, 6, doing="wood")]
                row, = audit(first+second, start=150)
                self.assertEqual(row["warned_at_dispatch"], active if tree==51 else 0)
                self.assertEqual(row["failed_search"], int(tree==51))

    def test_no_imputed_death_and_no_unmatched_trip(self):
        row, = audit([order(100), warning(150)])
        self.assertIsNone(row["death_ms"])
        self.assertFalse(row["before_hit"])
        for events in ([order(100), warning(150, tree=52)], [order(100), warning(150, at=101)],
                       [order(100), died(160), died(170)], [order(100), warning(150), warning(151)],
                       [died(95, doing="wood"), order(100)]):
            with self.assertRaises(ValueError):
                list(audit(events))


if __name__ == "__main__":
    unittest.main()
