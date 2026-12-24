"""Protect the armed-force clock and the much longer epoch payment observation."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_forces as forces


def army(ms, seat=1, count=4):
    return f"EE-AI {ms} p{seat} next next.view epoch=4 cit=32 army={count}/180 threat=20 | f=2 w=3 s=1 g=2 i=3"


class Forces(unittest.TestCase):
    def test_delay_follows_a_reissue_of_the_same_age(self):
        rows = [dict(epoch=4, start_ms=10, until_ms=30, reason="retry"),
                dict(epoch=4, start_ms=31, until_ms=95, reason="paid")]
        before = forces.pending(iter(rows), 20, 95)
        self.assertEqual((before["paid_ms"], before["censored"]), (None, 1))
        after = forces.pending(iter(rows), 20, 96)
        self.assertEqual((after["paid_ms"], after["censored"], after["wait_ms"]), (95, 0, 75))
        rows[1]["epoch"] = 5
        self.assertEqual(forces.pending(rows, 20, 96)["censored"], 1)
        self.assertIsNone(forces.pending(rows, 30, 96)["target"])

    def test_two_views_at_one_time_rejected(self):
        with self.assertRaises(ValueError):
            forces.views([army(10), army(10)], 1)

    def test_missing_half_minute_has_no_estimated_area(self):
        data = forces.views([army(120), army(30120, count=8), army(90120, count=30)], 1)
        self.assertEqual(forces.observed(data, sorted(data))["field_minutes"], 3)
        self.assertIsNone(forces.observed(data, [])["field"])

    def test_separate_player_clocks_and_a_common_window(self):
        logs = {"home": [army(100), army(103, 2), army(30100), army(30103, 2), army(60100)],
                "test": [army(100), army(103, 2), army(30100, 1, 10), army(30103, 2), army(50000)]}
        rows = [dict(seed=1, seat=1, offset=0, policy=k, order_ms=100, end_ms=finish, sample_ms=30100)
                for k, finish in (("home", 60000), ("test", 80000))]
        with (patch.object(forces.audit.LOG, "path_lines", side_effect=lambda p: logs[p.parent.name]),
              patch.object(forces.panel, "folder_for", side_effect=lambda bank, row: bank/row["policy"]),
              patch.object(forces, "departures", return_value={})):
            a, b = forces.summary(Path("."), rows, [2], {})
        self.assertEqual((a["samples"], b["samples"], b["enemy_samples"]), (2, 2, 2))
        self.assertEqual((a["stop_ms"], b["stop_ms"]), (60000, 60000))
        self.assertEqual((b["field"], b["enemy_field"], b["enemy_last_ms"]), (10, 4, 30103))
        self.assertEqual((a["covered_ms"], b["enemy_covered_ms"]), (30000, 30000))

    def test_count_only_new_sorties_and_stop_on_first_excluded_tick(self):
        def sample(lines, seat, end, pushes):
            self.assertEqual((seat, end), (2, 59))
            if pushes:
                return
            for moment in (39, 40, 59, 60):
                yield dict(at_ms=moment, sent=15, members=14, hits=3, citizens=1, lost=0,
                           lost_value=0, killed_value=10)
        with patch.object(forces.sorties, "parties", side_effect=sample):
            result = forces.departures([], 2, 40, 60)
        self.assertEqual((result["raids"], result["pushes"]), (2, 0))
        self.assertEqual((result["raid_members"], result["raid_sent"], result["raid_hits"]), (28, 30, 6))


if __name__ == "__main__":
    unittest.main()
