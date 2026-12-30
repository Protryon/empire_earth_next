"""An unreported mine is different from an explicitly empty one."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import mine_control as control


def phase(start, left, right, samples=4):
    for at in range(start, start + samples):
        for p, n in [(1, left), (2, right)]:
            if n is not None:
                yield at * 30000, p, n


def handovers(*parts):
    return list(control.control([row for part in parts for row in part], (1, 2)))


class ControlTests(unittest.TestCase):
    def test_retake(self):
        rows = handovers(phase(0, 3, None), phase(4, 0, 6), phase(8, 5, 1), phase(12, 4, 0))
        self.assertEqual([x["current"] for x in rows], [2, 1])
        self.assertEqual([x["start_ms"] for x in rows], [120000, 240000])
        self.assertEqual([x["confirmed_ms"] for x in rows], [210000, 330000])

    def test_absence_does_not_count(self):
        for n in [None, 2, 3]:
            self.assertFalse(handovers(phase(0, 3, 0), phase(4, n, 6)))

    def test_both_reports_must_span_the_window(self):
        for last in [(0, None), (None, 4)]:
            rows = handovers(phase(0, 3, 0), phase(4, 0, 4, 3), phase(7, *last, 1))
            self.assertFalse(rows)
        # The original miner reports five seconds later. Both sides
        # cover ninety seconds only when the new crew reports again.
        series = [(at + (5000 if p == 1 else 0), p, n) for at, p, n in phase(4, 0, 4)]
        self.assertFalse(handovers(phase(0, 3, 0), series))
        rows = handovers(phase(0, 3, 0), series, [(240000, 2, 5)])
        self.assertEqual([(r["start_ms"], r["confirmed_ms"]) for r in rows], [(125000, 240000)])
        self.assertEqual(rows[0]["workers"], 5)

    def test_shared_crew_is_not_a_handover(self):
        rows = handovers(phase(0, 3, 0), phase(4, 3, 3), phase(8, 0, 3))
        self.assertEqual([r["start_ms"] for r in rows], [240000])
        self.assertFalse(handovers(phase(0, 3, 3), phase(4, 0, 6)))

    def test_old_contact_expires_but_does_not_block_retake(self):
        rows = handovers(phase(0, 3, 0), phase(45, 0, 3), phase(49, 5, 0))
        self.assertEqual([r["current"] for r in rows], [1])

    def test_too_short_or_sparse(self):
        self.assertFalse(handovers(phase(0, 6, 0, 3), phase(4, 0, 6)))
        self.assertFalse(handovers(phase(0, 6, 0), phase(4, 0, 6, 3)))
        self.assertFalse(handovers(phase(0, 6, 0), phase(4, 0, 6, 2), phase(7, 0, 6, 2)))
        self.assertFalse(handovers(phase(0, 6, 0), phase(45, 0, 6)))

    def test_logs(self):
        def line(ms, p, n):
            return (f"EE-AI {ms} p{p} next next.print classic_lua supply.mines "
                    f"kind=iron want=6 assigned={n} limit=6 from=29,95 orders={n} "
                    f"omitted=2 sites=271:37,45:{n}:open | f=9 w=2")
        rows = [line(*r) for r in [*phase(0, 6, 0), *phase(4, 0, 6)]]
        self.assertFalse(control.switches(rows, stop=209999))
        self.assertEqual(control.switches(rows), [dict(kind="iron", patch=271, x=37, y=45,
            previous=1, current=2, previous_ms=90000, start_ms=120000, confirmed_ms=210000,
            workers=6, remaining=0)])
        with self.assertRaises(ValueError):
            control.switches(rows, players=(1, 3))


if __name__ == "__main__":
    unittest.main()
