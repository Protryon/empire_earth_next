"""Verify identity and timing when following a siege party after it leaves a fight."""
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_fallback as retreat


ROSTER = "EE-AI 70 p1 next next.print group.roster id=44 home=50,50 units=7,3,4"
DEAD = "EE-AI 78 p1 cp unit.death unit=infantry id=3"
HIT = "EE-AI 79 p2 combat hit source=10 victim=4 owner=1 x=80 y=20 hp=5"
CALL = "EE-AI 80 p1 next next.print classic_lua fort.fallback group=44 gun=4 foe=10 guns=2"
CMD = f"EE-AI 80 p1 next next.cmd move n=2 first=7 ids={retreat.fingerprint([7, 4])} result=ok"
ROW = dict(order_ms="80", sample_ms="80000", tick_ms="81")
OLD = [ROSTER, DEAD, HIT]


class FallbackTests(unittest.TestCase):
    def test_gun_can_be_second_and_the_last_escort_already_dead(self):
        call, guns = retreat.first(OLD, OLD+[CALL, CMD], 1, ROW)
        self.assertEqual((call["hit_ms"], call["prefix"], guns), (79, 3, ["7", "4"]))

    def test_require_same_hit_and_accepted_receipt(self):
        for old, command in ((OLD[:-1], CMD), (OLD, CMD.replace("ok", "denied")),
                             (OLD, CMD.replace("ids=", "ids=1")),
                             ([ROSTER, HIT], CMD), (OLD, CMD.replace("first=7", "first=4"))):
            with self.subTest(old=old, command=command), self.assertRaises(ValueError):
                retreat.first(old, old+[CALL, command], 1, ROW)
        with self.assertRaises(ValueError):
            retreat.first(OLD, OLD+["unrelated", CALL, CMD], 1, ROW)
        with self.assertRaises(ValueError):
            retreat.first(OLD, OLD+[CALL, CMD], 1, dict(ROW, opponent_ms="71"))
        self.assertEqual(retreat.first(OLD, OLD, 1, {}), (None, []))

    def test_damage_before_after_and_uncertain_targets(self):
        def fire(ms, unit):
            return f"EE-AI {ms} p1 combat hit source=4 victim={unit} owner=2 x=9 y=18 hp=35"

        rows = [fire(80, 2), fire(83, 2), fire(60080, 5), fire(60112, 7),
                "EE-AI 60500 p2 cp building.lost id=2 unit=b_wall_bronze",
                "EE-AI 60600 p2 cp building.lost id=5 unit=b_guard_tower_bronze",
                fire(65000, 9)]
        result = retreat.outcomes(rows, 1, 80, 65000, ["4"])["4"]
        self.assertEqual((result["damage_60"], result["damage"]), (35, 105))
        self.assertEqual((result["wall"], result["tower"], result["unknown"]), (35, 35, 35))


if __name__ == "__main__":
    unittest.main()
