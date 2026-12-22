"""Offline tests for the paired Classic militia measurements."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from militia import measure


class MilitiaMeasurements(unittest.TestCase):
    def test_decisions_are_per_player_and_count_only_citizen_orders(self):
        report = {"players": [{"index": i, "human": i == 1, "citizens": 12} for i in (1, 2, 3)]}
        lines = [
            "debugstring EE-AI 0 p2 cp gatheract gather=2 dropoff=1",
            "debugstring EE-AI 0 p3 cp gatheract gather=1 dropoff=1",
            "debugstring EE-AI 100 p2 - next.print classic_lua militia run citizens=2",
            "debugstring EE-AI 200 p3 next next.print classic_lua militia fight citizens=2",
            "debugstring EE-AI 210 p2 - next.print classic_lua militia fight citizens=0",
            "debugstring EE-AI 5100 p2 next next.print classic_lua militia fight citizens=2",
            "debugstring EE-AI 10101 p2 - next.print classic_lua militia run citizens=1",
            "debugstring EE-AI 30000 p2 cp gatheract gather=4 dropoff=0",
            "debugstring EE-AI 30000 p2 cp losses citizens=3 buildings=0",
            "debugstring EE-AI 30000 p2 cp income got=2/3/4/5/6 gatherers=1/1/1/1/1",
            "debugstring EE-AI 30000 p2 combat hit source=5 victim=6 owner=3 x=1 y=1 hp=9",
            "debugstring EE-AI 30000 p2 combat hit source=5 victim=6 owner=2 x=1 y=1 hp=5",
        ]
        trips = [dict(player=2, kind=k, status="ended", domain="land", next_activity="Attack",
                      repeat_attack=True) for k in (32, 480, 788)]
        data = measure(lines, trips, report)
        self.assertEqual(data[2], dict(citizens=12, deaths=3, gather_seconds=90, income=20, damage=9,
                                       fights=1, retreats=2, reversals_5s=1, citizen_attacks=2,
                                       citizen_repeats=2, idle_stalls=0))
        self.assertEqual(data[3]["reversals_5s"], 0)
        self.assertNotIn(1, data)

    def test_missing_ai_trace_fails(self):
        with self.assertRaises(ValueError):
            measure([], [], {"players": [dict(index=2, human=False, citizens=5)]})


if __name__ == "__main__":
    unittest.main()
