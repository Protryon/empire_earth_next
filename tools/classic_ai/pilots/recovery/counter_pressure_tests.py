"""Check full-game loss prices, clocks and casualty attribution."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import counter_pressure as c

PRICES = {"cav04_bronze_spear_cavalry": 120, "gun_siege04_catapult": 300,
          "citizen": 50, "inf04_phalanx": 60}


class CounterPressure(unittest.TestCase):
    def test_follow_only_the_release_in_the_window(self):
        lines = [
            "EE-AI 100 p2 next next.print classic_lua siege.wave target=51 pool=2 ready=2 elapsed=0 members=7,8",
            "EE-AI 100 p2 next next.cmd attack n=1 a=51 first=8 result=ok",
            "EE-AI 100 p2 next next.print classic_lua siege.respond target=51 sent=1 cavalry=2 selected=2 continuing=1 eligible=2",
            "EE-AI 115 p2 combat hit source=8 victim=51 owner=1 hp=9",
            "EE-AI 120 p2 combat hit source=7 victim=51 owner=1 hp=9",
        ]
        d = c.engagement(lines, 2, 100, 120, PRICES)
        self.assertEqual((d["wave_crew"], d["wave_ordered"], d["wave_tracked_ms"]), (2, 1, 20))
        self.assertEqual((d["wave_gun_damage"], d["wave_hit_gun"]), (9, 1))
        self.assertNotIn("wave_crew", c.engagement(lines, 2, 101, 124, PRICES))

    def test_tower_cost_and_wait_clock(self):
        lines = [
            "EE-AI 99 p2 cp unit.death unit=inf04_phalanx id=1",
            "EE-AI 100 p2 next next.print classic_lua siege.wait target=51 pool=1 ready=0 elapsed=0",
            "EE-AI 101 p2 cp unit.death unit=cav04_bronze_spear_cavalry id=7 killer=1:b_guard_tower_bronze:t",
            "EE-AI 102 p1 cp unit.death unit=gun_siege04_catapult id=51 killer=2:inf04_phalanx:s",
            "EE-AI 103 p2 cp building.lost unit=b_guard_tower_bronze id=9 built=0",
            "EE-AI 3100 p2 cp building.lost unit=b_guard_tower_bronze id=10 built=1",
            "EE-AI 3101 p2 cp building.lost unit=b_stable id=11 built=1",
            "EE-AI 3150 p2 cp unit.death unit=inf04_phalanx id=15 killer=1:inf04_phalanx:s",
        ]
        d = c.engagement(lines, 2, 100, 3150, PRICES)
        self.assertEqual((d["to_tower"], d["riders_to_tower"], d["riders"]), (120, 1, 1))
        self.assertEqual((d["sites"], d["towers"], d["while_waiting"], d["during_wait"]), (2, 1, 1, 1))
        self.assertEqual((d["exchange"], d["enemy_guns"], d["military"]), (180, 1, 120))
        self.assertEqual(c.engagement(lines, 1, 100, 3151, PRICES)["exchange"], -120)
        with self.assertRaisesRegex(ValueError, "duplicate loss"):
            c.engagement(lines+lines[-1:], 1, 100, 3151, PRICES)

    def test_partial_panels_are_errors(self):
        a = dict(seed="1", seat="1", offset="0", policy="control", order_ms="", sample_ms="1234")
        for rows in ([], [a], [a,a], [a,a | dict(seat="2",policy="change")]):
            with self.subTest(rows=rows), self.assertRaises(ValueError):
                list(c.matched([], rows))


if __name__ == "__main__":
    unittest.main()
