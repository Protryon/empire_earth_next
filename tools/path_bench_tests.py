"""Offline regression checks for the real-match path benchmark."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import path_bench as bench


def trip(ms, status="ended", activity="Attack", unit=1):
    return dict(unit=unit, player=2, domain="land", start_ms=ms, seconds=1.0,
                status=status, next_activity=activity, distance=5, remaining=2,
                speed=1, progress_speed=1, longest_stop_s=0, peak_wait_rate=None)


class MetricsTests(unittest.TestCase):
    def test_attack_is_an_interruption_and_idle_counts_against_navigation(self):
        rows = [trip(0, "arrived"), trip(2000), trip(4000), trip(6000, activity="Idle"),
                trip(8000, "retargeted"), trip(10000, "open"), trip(12000, "removed")]
        rows[3].update(longest_stop_s=5, seconds=6)
        result = bench.metrics(list(bench.mark_churn(rows)))
        self.assertEqual(result["completion_pct"], 25)
        self.assertEqual(result["navigation_pct"], 50)
        self.assertEqual(result["attack_pct"], 50)
        self.assertEqual(result["repeat_attacks"], 1)
        self.assertEqual(result["idle_stopped_5s"], 1)
        self.assertEqual(result["observed_arrival_pct"], 14.29)

    def test_repeat_window_starts_at_attack_and_resets_on_intervening_move(self):
        rows = [trip(0), trip(1, unit=2), trip(11000), trip(22001),
                trip(24000, "arrived"), trip(26000)]
        marked = list(bench.mark_churn(rows))
        self.assertEqual([r["repeat_attack"] for r in marked], [False, False, True, False, False, False])
        self.assertEqual(marked[2]["previous_attack_gap_ms"], 10000)
        self.assertIsNone(marked[-1]["previous_attack_gap_ms"])

    def test_no_navigation_evidence_is_not_zero_percent(self):
        self.assertIsNone(bench.metrics([])["attack_pct"])
        for activity in ("Attack", "Gather", "Unknown"):
            result = bench.metrics(list(bench.mark_churn([trip(0, activity=activity)])))
            self.assertIsNone(result["navigation_pct"])
            self.assertEqual(result["completion_pct"], 0)


if __name__ == "__main__":
    unittest.main()
