from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import economy_windows as windows


def samples():
    rows = []
    for i in range(3):
        data = dict(citizens=10, boats=1, idle=0, army=1, strength=50, towers=0, buildings=1,
                    value=20, result=0, epoch=2, gather=f"{2 * i}/2/0/0/0", got="25/10/0/0/0",
                    lost="0/0/0", stock="20/70/0/5/10")
        rows.append((i * 30000 + 1, data))
    return windows.local_duel.timeline(rows)


class EconomyWindows(unittest.TestCase):
    def test_only_recorded_deliveries_inside_the_observation_window_count(self):
        lines = ["EE-AI 999 p1 - deposit res=2 amount=8",
                 "EE-AI 1000 p1 - deposit res=2 amount=5",
                 "EE-AI 1001 p2 - deposit res=3 amount=7",
                 "EE-AI 1040 p1 - deposit res=5 amount=4",
                 "EE-AI 1090 p1 - deposit res=6 amount=11",
                 "EE-AI 1100 p1 - deposit res=4 amount=20"]
        self.assertEqual(windows.deliveries(lines, 1, 1000, 1100),
                         dict(delivered=20, food=5, wood=0, stone=0, gold=4, iron=11))
        self.assertEqual(windows.deliveries(lines, 2, 2000, 2100)["delivered"], 0)
        self.assertIsNone(windows.deliveries([], 1, 1000, 1100)["delivered"])
        for bad in ("res=7 amount=2", "res=2 amount=-10"):
            with self.assertRaises(ValueError):
                windows.deliveries(["EE-AI 10 p1 - deposit " + bad], 1, 0, 11)

    def test_elapsed_time_and_start_balance(self):
        result = windows.summarize(samples(), {}, [], 30, 60)
        self.assertEqual(result["gathered"], 35)
        self.assertEqual((result["food_minutes"], result["wood_minutes"], result["working_minutes"]),
                         (1.5, 1, 2.5))
        self.assertIsNone(result["delivered"])
        self.assertIsNone(result["staffed"])

    def test_interval_boundaries_and_fish(self):
        lines = ["EE-AI 30001 p2 - deposit amount=7 res=2 cls=12",
                 "EE-AI 40001 p2 - deposit amount=20 res=2 cls=33",
                 "EE-AI 40001 p1 - deposit amount=55 res=2 cls=33",
                 "EE-AI 60000 p2 cp building.lost unit=b_farm built=0",
                 "EE-AI 60001 p2 cp building.lost unit=b_farm built=1",
                 "EE-AI 60001 p2 - deposit amount=15 res=2 cls=12",
                 "EE-AI 60002 p2 next next.death unit=boat x=1 y=4"]
        events = list(windows.events(lines, 2, {"33"}))
        result = windows.summarize(samples(), {60001: {"staffed": "3"}}, events, 30, 60)
        self.assertEqual((result["delivered_fish"], result["delivered_food"], result["delivered"]), (20, 15, 35))
        self.assertEqual((result["lost_built_farms"], result["lost_unfinished_farms"]), (1, 1))
        self.assertEqual((result["boat_deaths"], result["staffed"]), (0, "3"))

    def test_require_available_matching_samples(self):
        for interval in [(-30, 60), (0, 61), (30, 30), (0, 90)]:
            with self.assertRaises(ValueError):
                windows.summarize(samples(), {}, [], *interval)

    def test_paired_clock_and_cutoff(self):
        pair = [(dict(seed="8", seat="2", policy=label, last_sample_ms="60001"), Path(label))
                for label in ("control", "other")]
        first = dict(start_ms=1, end_ms=60001)
        for second in (dict(first, start_ms=2), dict(first, end_ms=60000), first):
            with patch.object(windows, "windows", side_effect=([first], [second])) as read:
                if second != first:
                    with self.assertRaisesRegex(ValueError, "unmatched observation"):
                        list(windows.paired_windows([pair], [(0, 60)]))
                    continue
                rows = list(windows.paired_windows([pair], [(0, 60)]))
                self.assertEqual([r["policy"] for r in rows], ["control", "other"])
                self.assertTrue(all(r["seat"] == 2 for r in rows))
                read.assert_called_with(Path("other"), 2, [(0, 60)])
        late = dict(first, end_ms=60002)
        with patch.object(windows, "windows", side_effect=([late], [late])), self.assertRaises(ValueError):
            list(windows.paired_windows([pair], [(0, 60)]))

    def test_resumed_windows_keep_original_timestamps(self):
        resumed = {k + 220: dict(row, ms=row["ms"] + 6600000) for k, row in samples().items()}
        with self.assertRaisesRegex(ValueError, "starting sample"):
            windows.summarize(resumed, {}, [], 6570, 6660)
        row = windows.summarize(resumed, {}, [], 6600, 6660)
        self.assertEqual((row["start_ms"], row["end_ms"], row["wood_minutes"]), (6600001, 6660001, 2))


if __name__ == "__main__":
    unittest.main()
