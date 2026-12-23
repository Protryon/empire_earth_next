"""Checks for Classic's estimates and the forces available for a tower attack."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from enemy_power import edge, prices, sight, stock, weapons
from granary_pairs import check_weapons


def estimate(old, new, **extra):
    d = dict(role="launch", own=100, estimate=old, observed=new, seen=2, diff=1)
    d.update(extra)
    return d


def tower(**extra):
    d = dict(n=20, power=300, army=40, risk=60, hp_atk=60, cover=0, lead=2, raid=0, engines=1, ranged=1, samson=0)
    d.update(extra)
    return d


class EnemyPower(unittest.TestCase):
    def test_only_strength_and_derived_ratio_can_change(self):
        header = "EE-AI 1200 p1 next next.print classic_lua army.push "
        look = header + "look n=23 own=120 army=80 towers=20 ratio=120 cit=30/9 epoch=3/2"
        sent = header + "sent=24 enemy=2 at=48,40 town=true own=120 army=80 towers=20"
        back = header + "back why=bled ms=5000 sent=24 alive=12 own=600 foe=100 at=49,45"
        order = "EE-AI 1200 p1 next next.cmd attack n=23"
        new = look.replace("army=80", "army=60").replace("ratio=120", "ratio=150")
        check_weapons([look, sent, order, back],
                      [new, sent.replace("army=80", "army=50"), order, back.replace("foe=100", "foe=130")], 1)
        for altered in ([], [new], [new, order, order], [new.replace("=150", "=152"), order],
                        [new.replace("cit=30", "cit=31"), order], [new, order.replace("23", "20")]):
            with self.subTest(altered=altered), self.assertRaises(ValueError):
                check_weapons([look, order], altered, 1)
        with self.assertRaises(ValueError):
            check_weapons([look], [new], 2)

    def test_launch_counts_changed_decisions_and_same_side_of_cutoff(self):
        r, = sight([(0, estimate(51, 50)), (8, estimate(21, 49)), (9, estimate(50, 50, diff=0))])
        self.assertEqual((r["checks"], r["first_ms"], r["high"], r["low"], r["threshold"]), (3, 0, 1, 1, 1))
        self.assertEqual((r["visible"], r["differing_attack"], r["changed"]), (6, 2, 2))

    def test_losing_is_strict_but_attrition_is_inclusive(self):
        r, = sight([(n, estimate(a, b, role="battle")) for n, (a, b) in enumerate(
            [(149, 150), (151, 150), (49, 50), (51, 50)])])
        self.assertEqual((r["first_ms"], r["threshold"], r["half"]), (1, 1, 1))

    def test_different_attacks_can_cancel(self):
        r, = sight([(8, estimate(2, 2, diff=2, changed_towers=1))])
        self.assertEqual((r["changed"], r["differing_attack"], r["changed_towers"]), (0, 2, 1))
        self.assertIsNone(r["first_ms"])

    def test_invalid_decision(self):
        for kw in (dict(role="raid"), dict(diff=0), dict(own=-1), dict(diff=3), dict(changed_towers=2)):
            with self.subTest(kw=kw), self.assertRaises(ValueError):
                list(sight([(12, estimate(1, 2, **kw))]))

    def test_individual_attack(self):
        d = dict(id=7, hp=240, ours=21, theirs=17)
        a, b = weapons([(6, d), (7, dict(d, ours=15))])
        self.assertEqual((a["difference"], b["difference"]), (960, -480))
        for other in (d, dict(d, id=9, hp=-1), dict(d, id=8, theirs=21)):
            with self.subTest(other=other), self.assertRaises(ValueError):
                list(weapons([(6, d), (6, other)]))

    def test_tower_thresholds(self):
        data = [tower(), tower(power=200), tower(raid=1), tower(cover=2), tower(cover=3)]
        self.assertEqual([(r["solo"], r["strong"]) for r in edge(enumerate(data))],
                         [(1, 1), (1, 0), (0, 0), (0, 1), (0, 0)])

    def test_inconsistent_tower(self):
        for kw in (dict(n=19), dict(cover=-1), dict(risk=61), dict(lead=1), dict(ranged=2), dict(raid=2)):
            with self.subTest(kw=kw), self.assertRaises(ValueError):
                list(edge([(15, tower(**kw))]))

    def test_busy_and_nearby_can_overlap(self):
        d = dict(units=1, nearby=1, fighting=1, ranged=1, samson=0, factories=1, idle=1, waiting=2)
        r, = stock([(17, d)])
        self.assertEqual(r["waiting"], 2)
        for kw in (dict(units=0), dict(idle=2), dict(waiting=-1)):
            with self.subTest(kw=kw), self.assertRaises(ValueError):
                list(stock([(17, dict(d, **kw))]))

    def test_order_may_leave_untouched_resources_below_goal(self):
        d = dict(price="0/150/0/150/0", stock="0/150/0/650/0", reserve="500/0/0/1001/0",
                 share=500, idle=1, shops=1)
        a, b, c = list(prices(enumerate([d, dict(d, share=501), dict(d, stock="0/149/0/650/0")])))
        self.assertEqual([(r["enough"], r["preserves"]) for r in (a, b, c)], [(1, 1), (1, 0), (0, 0)])
        with self.assertRaises(ValueError):
            list(prices([(7, dict(d, share=1001))]))


if __name__ == "__main__":
    unittest.main()
