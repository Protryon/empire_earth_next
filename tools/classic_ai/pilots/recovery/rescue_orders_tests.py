"""Test attribution of combat losses to the group at the first rescue call."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import rescue_orders as r
from battery_objectives_tests import march


class Rescue(unittest.TestCase):
    order = "attack n=1 a=77 first=11 result=ok"
    prefix = "EE-AI 1000 p1 next next.print classic_lua "
    call = prefix + "fort.rescue group=20 gun=12 target=77 at=6,6 near=5,5 | w=1"

    def test_follow_only_the_observed_gun_and_its_actual_escort(self):
        lines = march() + [self.call]
        group, gun, enemy, members = r.rescue(lines, 1, 8999, self.order)
        self.assertEqual((group, gun, enemy), (20, "12", "77"))
        self.assertEqual(dict(members), {"11": "inf04_phalanx", "12": "gun_siege04_catapult"})
        with self.assertRaisesRegex(ValueError, "no rescue"):
            r.rescue(lines, 1, 9000, self.order)
        with self.assertRaisesRegex(ValueError, "no rescue"):
            r.rescue(lines, 1, 1000, self.order.replace("77", "88"))

    def test_reject_an_unrelated_receipt(self):
        for order in ("move n=1 a=77 first=11 result=ok", self.order.replace("ok", "fail"),
                      self.order.replace("11", "12"), self.order.replace("11", "13"),
                      self.order.replace("n=1", "n=3")):
            with self.assertRaises(ValueError):
                r.rescue(march() + [self.call], 1, 1000, order)

    def test_release_an_escort_already_attacking_without_a_second_order(self):
        prior = f"EE-AI 1150 p1 next next.cmd {self.order} reason=none | w=1"
        first = r.objectives.fingerprint([12])
        shared = r.objectives.fingerprint([11, 12])
        move = f"move n=1 a=5 b=1 first=12 ids={first} result=ok"
        joined = f"move n=2 a=5 b=1 first=11 ids={shared} result=ok"
        lines = march() + [self.call, prior]
        self.assertEqual(r.rescue(lines, 1, 1400, move, joined)[:3], (20, "12", "77"))
        for bad in (joined.replace("b=1", "b=2"), joined.replace(shared, first),
                    joined.replace("n=2", "n=3"), joined.replace("ok", "fail")):
            with self.assertRaisesRegex(ValueError, "single escort"):
                r.rescue(lines, 1, 1400, move, bad)
        for bad in (lines[:-1], lines + [prior.replace("a=77", "a=88")],
                    lines + [prior.replace("attack", "move")]):
            with self.assertRaises(ValueError):
                r.rescue(bad, 1, 1400, move, joined)

    def test_upgrades_before_and_after_the_call(self):
        lines = march() + [self.prefix.replace("1000", "777")+"army.swap id=20 old=11 new=13 type=inf06_pikeman | w=1",
                           self.call,
                           self.prefix.replace("1000", "1240")+"army.swap id=20 old=12 new=14 type=gun_siege06_trebuchet | w=1",
                           "EE-AI 1300 p1 cp unit.death unit=gun_siege06_trebuchet killer=2:rider:s id=14 | w=1",
                           "EE-AI 1400 p2 cp unit.death unit=rider killer=1:other:s id=77 | w=1"]
        roster = r.rescue(lines, 1, 1000, self.order.replace("11", "13"))
        self.assertEqual(list(dict(roster[-1])), ["13", "12"])
        results = r.losses(lines, 1, 1000, 1400, roster, r.orders.losses.exchange.prices())
        self.assertEqual((results["dead"], results["guns_lost"]), (1, 1))
        self.assertEqual((results["gun_death_ms"], results["enemy_death_ms"]), (300, 400))
        self.assertEqual(results["killed"], 0)

    def test_attack_type_belongs_to_the_original_assailant(self):
        death = "EE-AI 1200 p2 cp unit.death unit=rider killer=1:archer:s id=77 | w=1"
        other = death.replace("rider", "knight")
        lines = [other.replace("id=77", "id=770"), other.replace("1200", "999"),
                 other.replace("p2", "p1")]
        self.assertEqual(r.attackers(lines, 1, 1000, "77"), set())
        self.assertEqual(r.attackers(lines + [death], 1, 1000, "77"), {"rider"})


if __name__ == "__main__":
    unittest.main()
