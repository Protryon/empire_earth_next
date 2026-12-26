import sys
from pathlib import Path
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import crossing_orders as c


def note(at, text):
    return f"EE-AI {at} p1 next next.print classic_lua {text} | f=1 w=2 s=3 g=4 i=5"


class Openings(unittest.TestCase):
    old = "move n=2 a=9 b=8 ids=abc first=99 result=ok reason=none"
    new = "move n=6 a=9 b=8 ids=def first=99 result=ok reason=none"
    receipt = "EE-AI 2000 p1 next next.cmd "
    report = note(2000, "fort.passage group=7 task=attack target=45 at=10,9")
    prefix = [
        note(1200, "army.march id=7 n=7 at=1 ids=99:gun_siege04_catapult,100:gun_siege04_catapult,"
                   "55:bow,56:bow,57:bow,58:bow,59:bow"),
        note(1200, "army.roster id=7 at=1,1 units=99,100,55,56,57,58,59"),
        "EE-AI 1270 p1 combat hit source=99 victim=1 owner=2 hp=90",
        "EE-AI 1350 p2 cp unit.death unit=horse id=21 last=58",
        "EE-AI 1370 p1 cp unit.death unit=bow id=58 killer=2:horse:s last=2",
        report,
    ]
    suffix = [
        "EE-AI 2000 p1 combat hit source=100 victim=2 owner=2 hp=17",
        "EE-AI 2200 p2 cp unit.death unit=horse id=2 last=60",
        note(2440, "army.swap id=7 old=57 new=60 type=bow2"),
        note(2460, "fort.volley group=77 target=42 type=b_guard_tower_bronze"),
        note(3000, "fort.volley group=7 target=42 type=b_guard_tower_bronze"),
        "EE-AI 3000 p1 cp unit.death unit=bow2 id=60 killer=2:b_guard_tower_bronze:s last=42",
    ]
    a = dict(seed="1988", seat="1", order_ms="", policy="shipPair", offset="0", sample_ms="3300")
    b = a | dict(policy="shipPass", order_ms="2000", original=old, changed=new)
    prices = {"horse": 120, "bow": 80, "bow2": 90}

    def replay(self, change=False):
        return self.prefix + [self.receipt + (self.new if change else self.old)] + self.suffix

    def test_orders_require_same_group_target_goal_and_exact_accepted_commands(self):
        a, b = self.replay(), self.replay(True)
        self.assertEqual(c.match(a, b, 1, 2000, (self.a, self.b))[0], (7, "45", "10,9"))
        for edit in (("group=7 ", "group=6 "), ("at=10,9", "at=11,9"), ("attack", "raid"),
                     ("n=6 ", "n=2 "), ("first=99", "first=55"), ("result=ok", "result=no"),
                     ("a=9 ", "a=5 "), ("2000 p1 next next.cmd", "2001 p1 next next.cmd")):
            with self.assertRaises(ValueError):
                c.match(a, [s.replace(*edit) for s in b], 1, 2000, (self.a, self.b))
        with self.assertRaises(ValueError):
            c.match(a, b, 1, 2000, (self.a, self.b | dict(changed=self.new.replace("def", "df0"))))
        with self.assertRaises(ValueError):
            c.match(a, b+b, 1, 2000, (self.a, self.b))
        for bad in (b+b, b[1:], b[5:6]+[self.receipt+"attack n=1"]+b[6:]):
            with self.assertRaises(ValueError):
                c.trace(bad, 1, (7, "45", "10,9"), self.new, 2000, 3300, [1], self.prices)

    def test_only_changed_decisions_and_verified_draw_pairs(self):
        same = [row | dict(seed="1987", order_ms="") for row in (self.a, self.b)]
        self.assertEqual([key for key, _ in c.assault.decisions(same+[self.a, self.b])], [(1988, 1, 2000, 0)])
        rows = [row | dict(count="2", draws="8/7", order_ms="2000") for row in (self.a, self.b)]
        self.assertEqual([key for key, _ in c.assault.decisions(rows)], [(1988, 1, 2000, 2)])
        for bad in (same, [self.a, self.b | dict(sample_ms="3200")], [self.a, self.b | dict(offset="1")],
                    [self.a, self.b | dict(order_ms="3400")], [rows[0], rows[1] | dict(draws="0/1")]):
            with self.assertRaises(ValueError):
                list(c.assault.decisions(bad))

    def run_pair(self, a, b):
        with (patch.object(c.march.escort.exchange, "prices", return_value=self.prices),
              patch.object(c.assault, "draw_lines", side_effect=[a, b])):
            return list(c.score(None, [self.a, self.b], (1, 2)))

    def test_window_includes_the_decision_and_excludes_prior_fighting(self):
        before, after, _, clipped = self.run_pair(self.replay(), self.replay(True))
        self.assertEqual((before["moving"], after["moving"], after["guns"]), (2, 6, 2))
        self.assertEqual((after["before_dead"], after["before_exchange"]), (1, 40))
        self.assertEqual((after["dead"], after["exchange"], after["gun_damage"]), (0, 120, 17))
        self.assertEqual((after["tower_ms"], after["complete"]), (None, 1))
        self.assertEqual((clipped["tower_ms"], clipped["complete"], clipped["observed_ms"]), (3000, 0, 1300))
        self.assertEqual((clipped["dead"], clipped["by_tower"], clipped["exchange"]), (1, 1, 30))

    def test_refuse_other_roster_or_prior_damage_or_leader(self):
        for edit in (("hp=90", "hp=89"), ("55:bow", "55:bow2"), ("99:gun_siege04_catapult", "99:bow")):
            with self.assertRaises(ValueError):
                self.run_pair(self.replay(), [s.replace(*edit) for s in self.replay(True)])

    def test_only_credit_a_separate_escort_order_after_the_same_gun_move(self):
        side = "move n=4 a=7 b=8 ids=def first=55 result=ok reason=none"
        mark = note(2000, "fort.trailing group=7 guns=2 n=4 at=7,8 origin=3,8 wall=10,9 threat=0")
        trial = self.prefix+[self.receipt+self.old, self.receipt+side, mark]+self.suffix
        cases = (self.a, self.b | dict(policy="passTrail", original="", changed=side))
        key, orders = c.match(self.replay(), trial, 1, 2000, cases)
        self.assertEqual(orders, ((self.old, ""), (self.old, side)))
        _, (row,) = c.trace(trial, 1, key, self.old, 2000, 3300, [1], self.prices, trail=side)
        self.assertEqual((row["moving"], row["trail"]), (6, side))
        with self.assertRaises(ValueError):
            c.trace(trial, 1, key, self.old, 2000, 3300, [1], self.prices, trail=side.replace("55", "100"))
        for change in (("group=7 guns", "group=5 guns"), ("at=7,8", "at=7,9"),
                       ("wall=10,9", "wall=10,8"), ("n=4 at", "n=3 at"), ("ids=abc", "ids=ffc")):
            with self.assertRaises(ValueError):
                c.match(self.replay(), [s.replace(*change) for s in trial], 1, 2000, cases)


if __name__ == "__main__":
    unittest.main()
