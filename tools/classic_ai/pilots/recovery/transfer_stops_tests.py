"""Match the same civilian IDs across the first changed set of accepted stops."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import transfer_stops as survey


def event(ms, body, seat=1):
    return f"EE-AI {ms} p{seat} {body} | f=0 w=510 s=1 g=2 i=3"


def halt(worker, n=1, result="ok"):
    return f"next next.cmd stop n={n} first={worker} result={result}"


def deposit(worker, res=5):
    return f"- deposit unit={worker} cls=32 res={res} amount=15"


class TransferStops(unittest.TestCase):
    def test_only_removed_suffix(self):
        lines = [event(78, halt(1)), event(78, halt(2, 2)), event(79, halt(3, result="no")),
                 event(80, halt(1)), event(80, halt(2)), event(80, halt(3)), event(80, halt(4), 2),
                 event(81, halt(5))]
        base = survey.stops(survey.trace(lines, 1, 80))
        self.assertEqual(base, {78: [1], 80: [1, 2, 3]})
        self.assertEqual(survey.first(base, base), (None, []))
        self.assertEqual(survey.first(base, {78: [1], 80: [1]}), (80, [2, 3]))
        for other in ({77: [5]}, {78: [2]}, {78: [1, 3]}, {78: [1], 80: [1, 3]}):
            with self.assertRaises(ValueError):
                survey.first(base, other)
        with self.assertRaises(ValueError):
            survey.first({78: [1, 1]}, {})

    def test_all_assignments_and_deaths_inside_window(self):
        lines = [event(49, deposit(1)), event(50, halt(1)), event(57, deposit(2)), event(58, deposit(2, 3)),
                 event(59, deposit(2, 2)), event(60, deposit(3)), event(61, deposit(1), 2),
                 event(62, "next next.death unit=citizen id=1"), event(63, deposit(2, 6))]
        self.assertEqual(survey.outcomes(survey.trace(lines, 1, 64), [1, 2], 50, 63),
                         dict(paid=1, stops=1, dead=1, kept_wood=15, kept_metal=15, kept_nonwood=30))


if __name__ == "__main__":
    unittest.main()
