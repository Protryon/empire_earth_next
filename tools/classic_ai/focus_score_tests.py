"""Check militia target attribution across calls and seats."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from focus_score import coverage


def event(at, seat, msg):
    return f"debugstring EE-AI {at} p{seat} - next.print classic_lua {msg} | f=1"


class FocusScoreTests(unittest.TestCase):
    def test_call_composition_and_cutoff(self):
        lines = []
        for i, (c, s) in enumerate([(2, 0), (0, 3), (1, 1), (1, 0)], 1):
            lines.extend([event(i, 2, f"militia fight citizens={c} soldiers={s} raiders=2"),
                          event(i, 3, "trial.focus redirected=8"),
                          event(i, 2, "trial.focus redirected=2")])
        self.assertEqual(coverage(lines, 2, 3), dict(fights=3, multiple_raiders=3, multiple_with_soldiers=2,
                         changed_calls=3, redirected=6, mixed_calls=1,
                         citizen_only_calls=1, soldier_only_calls=1))

    def test_nearest_fallback(self):
        row = coverage([event(1, 2, "militia fight citizens=1 soldiers=0 raiders=1")], 2, 5)
        self.assertEqual((row["fights"], row["multiple_raiders"], row["changed_calls"]), (1, 0, 0))

    def test_invalid_redirect(self):
        fight = event(1, 2, "militia fight citizens=1 soldiers=0 raiders=2")
        for at, n in [(2, 1), (1, 2)]:
            with self.assertRaises(ValueError):
                coverage([fight, event(at, 2, f"trial.focus redirected={n}")], 2, 2)

    def test_soldier_limit_in_mixed_defense(self):
        fight = event(1, 2, "militia fight citizens=3 soldiers=1 raiders=2")
        with self.assertRaises(ValueError):
            coverage([fight, event(1, 2, "trial.focus redirected=2 soldiers_only=1")], 2, 2)
