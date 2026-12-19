"""Tests for the sampled Classic attack funnel."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import operations


def event(t, player, msg):
    return f"debugstring EE-AI {t} p{player} next next.print {msg} | f=0"


PLAN = "classic_lua army.attack id=2 kind=0 mission=2 target=3 size=42 held=2 slots=40 str=15 sea=0 air=0 airslots=0 carriers=0"
GROUP = "group id=2 task=attack state=fighting units=14 str=500 x=12 y=17 tx=15 ty=20"


class OperationsTests(unittest.TestCase):
    def test_orders_stay_with_their_player_and_first_sample(self):
        plans = operations.inspect([
            event(100, 2, PLAN), event(200, 3, PLAN),
            event(500, 2, GROUP.replace("attack", "defend")),
            event(600, 2, "classic_lua army.release id=2 filled=14 cancelled=28"),
            event(800, 2, GROUP), event(1200, 2, GROUP.replace("units=14", "units=7")),
        ], 800000)
        self.assertEqual(plans[0]["attack_ms"], 700)
        self.assertEqual(plans[0]["first_force"], 14)
        self.assertEqual(plans[0]["cancelled"], 28)
        self.assertTrue(plans[0]["near_goal"])
        self.assertIsNone(plans[1]["attack_ms"])
        self.assertEqual(operations.summarize(plans)["fighting"], 1)

    def test_exclude_naval_plans_and_censor_late_plans(self):
        plans = operations.inspect([event(0, 2, PLAN + " navy"), event(500, 3, PLAN),
                                    event(800, 3, GROUP.replace("x=12", "x=-1"))], 660000)
        self.assertEqual(len(plans), 1)
        self.assertFalse(plans[0]["near_goal"])
        self.assertEqual(operations.summarize(plans)["mature"], 0)


if __name__ == "__main__":
    unittest.main()
