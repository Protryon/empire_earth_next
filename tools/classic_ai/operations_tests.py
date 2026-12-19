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

    def test_crossing_and_damage_use_the_current_roster_and_objective(self):
        def hit(t, source, x=15, player=2):
            return f"debugstring EE-AI {t} p{player} combat hit source={source} victim=97 owner=3 x={x} y=20 hp=5 | f=1"

        roster = "group.roster id=2 home=1,1 units="
        plan, = operations.inspect([
            event(0, 2, PLAN), event(100, 2, GROUP.replace("attack", "wait").replace("x=12 y=17", "x=2 y=2")),
            event(200, 2, GROUP), event(200, 2, roster + "5,7"), event(200, 2, roster + "9"),
            hit(250, 5), hit(260, 9), hit(270, 7, x=60), hit(280, 7, player=3),
            event(30200, 2, GROUP), event(30200, 2, roster + "9"),
            hit(30300, 5), hit(62000, 9),
            event(63200, 2, GROUP), event(63200, 2, roster + "9"),
            event(63300, 2, "group gone id=2 task=attack lost=3"), hit(63400, 9),
        ], 800000)
        self.assertEqual(plan["departure_ms"], 200)
        self.assertEqual(operations.summarize([plan])["median_departure_s"], 0.2)
        self.assertEqual(plan["damage"], 15)
        self.assertEqual(plan["objective_damage"], 10)

    def test_first_seen_away_is_not_a_confirmed_crossing(self):
        plan, = operations.inspect([event(0, 2, PLAN), event(200, 2, GROUP),
                                    event(200, 2, "group.roster id=2 home=1,1 units=7")], 800000)
        self.assertEqual(plan["outside_ms"], 200)
        self.assertIsNone(plan["departure_ms"])

    def test_exclude_naval_plans_and_censor_late_plans(self):
        plans = operations.inspect([event(0, 2, PLAN + " navy"), event(500, 3, PLAN),
                                    event(800, 3, GROUP.replace("x=12", "x=-1"))], 660000)
        self.assertEqual(len(plans), 1)
        self.assertFalse(plans[0]["near_goal"])
        self.assertEqual(operations.summarize(plans)["mature"], 0)


if __name__ == "__main__":
    unittest.main()
