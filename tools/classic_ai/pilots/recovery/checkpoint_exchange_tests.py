"""Check checkpoint comparisons and prevent counting one control twice."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import checkpoint_exchange as report


class PairTests(unittest.TestCase):
    def setUp(self):
        self.config = dict(source="before", checkpoint={"at_ms": 500_000}, candidate_seat=2)
        self.labels = ("baseline", "candidate")
        self.trial = Path("trial")
        self.patch(report.arrivals, "source", (self.config, 17, 500_012, 900_200))
        self.patch(report.territory_rows, "control_folder", Path("resume"))
        self.modules = self.patch(report.territory_rows, "modules", {"p1.lua": 1})
        row = dict(first_sample_ms=500_012, last_sample_ms=900_200)
        self.score = self.patch(report.local_trial, "score", [row, row.copy()])
        result = dict(seed=17, seat=2)
        self.summary = self.patch(report.dispatch_panel, "exchange_row", result)

    def patch(self, module, key, value):
        change = patch.object(module, key, return_value=value)
        self.addCleanup(change.stop)
        return change.start()

    def rows(self, n=1):
        return list(report.collect([self.trial] * n, self.labels, {}))

    def test_second_seat_uses_resume_and_keeps_the_absolute_clock(self):
        a, b = self.rows()
        self.assertEqual(a["save_ms"], 500_000)
        self.assertEqual(b["first_sample_ms"], 500_012)
        self.modules.assert_called_with(self.trial, 1)
        self.score.assert_called_once_with(Path("resume"), self.trial, 17, {})
        calls = self.summary.call_args_list
        self.assertEqual([c.args[1:4] for c in calls],
                         [(Path("resume"), 2, "baseline"), (self.trial, 2, "candidate")])
        self.assertEqual([c.kwargs["start_ms"] for c in calls], [500_000, 500_000])

    def test_requires_same_opponent_and_seat(self):
        self.config["control_seat"] = 1
        with self.assertRaisesRegex(ValueError, "same seat"):
            self.rows()
        self.config["control_seat"] = 2
        self.modules.side_effect = [{"unit.lua": 5}, {"unit.lua": 4}]
        with self.assertRaisesRegex(ValueError, "opponent"):
            self.rows()

    def test_rejects_duplicate_or_unmatched_sample(self):
        with self.assertRaisesRegex(ValueError, "repeated checkpoint"):
            self.rows(n=2)
        self.score.return_value[1]["last_sample_ms"] += 1
        with self.assertRaisesRegex(ValueError, "window changed"):
            self.rows()
