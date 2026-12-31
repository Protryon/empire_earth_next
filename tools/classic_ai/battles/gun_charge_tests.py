"""Check the roster, the paid Phalanx queue, and the visible gun orders."""

from collections import Counter
from dataclasses import replace
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gun_charge as g
import scenarios as s
from score_tests import deployment


def prepared():
    b = s.Battle("fire", 1, (s.TREBUCHET,), (s.PIKE,), seat=1, start_epoch=5,
                 guard_upgrades="line", response="charge_gun")
    lines, roster, live = deployment(b)
    for attr, paid in ((1, 60), (1, 180), (9, 240), (9, 360), (14, 420)):
        lines.append(f"EE-AI 2100 p2 next next.cmd improve n=1 a=25 b={attr} first=20 result=ok"
                     f" | f={15000-paid} i={10000-paid}")
    lines.extend(f"EE-AI {i*10000} p0 sim hash pt=1" for i in range(1, 31))
    roster[2][0] = roster[2][0].replace(":155:", ":201:")
    lines.extend(("EE-AI 303100 p1 next next.print battle.go policy=classic",
                  "EE-AI 303100 p2 next next.print classic_lua test.equipment hp=201 max=201 attack=31 speed=66 n=1",
                  "EE-AI 303100 p2 next next.print battle.go policy=charge_gun",
                  f"EE-AI 303100 {live(1)}", f"EE-AI 303100 {live(2)}",
                  "EE-AI 304100 p2 next next.cmd attack a=10 first=20 n=1 result=ok",
                  "EE-AI 304100 p2 next next.print classic_lua test.charge gun=10 n=1"))
    return b, lines


class GunCharge(unittest.TestCase):
    def test_group_and_controls(self):
        self.assertEqual(Counter(g.LINE), {s.TREBUCHET: 2, s.BARBARIAN: 6, s.COMPOSITE: 14, g.CROSS: 8})
        self.assertEqual([i+1 for i, u in enumerate(g.LINE) if u == s.TREBUCHET], [17, 20])
        for mode in ("", "stock", "attack", "line"):
            cases = g.schedule(forward=True, equipment=mode)
            self.assertEqual(len(cases), 24)
            self.assertEqual(len(set(b.encounter() for b in cases)), len(cases))
            for a, b in zip(cases[::2], cases[1::2], strict=True):
                self.assertEqual(a.response, "hunt")
                self.assertEqual(replace(a, response="charge_gun"), b)
                self.assertEqual(s.Battle.read(b.record()), b)
                self.assertEqual(b.guard_upgrades, mode)
                if not mode:
                    self.assertNotIn("guard_upgrades", b.record())
        trials = g.schedule(trial=True)
        for a, b in zip(trials[::2], trials[1::2], strict=True):
            self.assertEqual(replace(a, order="pilot"), b)

    def test_screen_moves_only_the_guns(self):
        cases = g.schedule(screen=True, equipment="line")
        for a, b in zip(cases[::2], cases[1::2], strict=True):
            self.assertEqual(replace(a, label=b.label, battery_lead=0), b)
            changed = [(p, q) for p, q in zip(a.slots(), b.slots(), strict=True) if p != q]
            self.assertEqual(len(changed), 2)
            for p, q in changed:
                self.assertEqual(p[:2], (a.seat, s.TREBUCHET))
                self.assertGreater((p[2] - q[2])*a.facing, 0)
                for slot in (p, q):
                    self.assertIn(slot[2:], a.footprint)
        with self.assertRaises(ValueError):
            g.schedule(screen=True, trial=True)
        for change in (dict(battery_lag=2), dict(battery_lead=6), dict(attack=(s.PIKE,)),
                       dict(defense=(s.BOW,)), dict(start_epoch=6)):
            with self.assertRaises(ValueError):
                replace(cases[0], **change)

    def test_guard_and_target_receipts(self):
        b, lines = prepared()
        def parse(rows):
            return g.score.trace(rows, b, "match0", 305000)
        r = parse(lines)
        self.assertEqual((r["improved_cost"], r["charged"], r["guns_targeted"], r["first_charge"]), (840, 1, 1, 1))
        for old, new in (("i=9580", "i=9540"), ("b=14", "b=9"), ("attack=31", "attack=24"),
                         ("test.equipment", "missing"), ("gun=10", "gun=20"),
                         ("a=10 first", "a=20 first"), ("20:201:", "20:202:"),
                         ("304100 p2 next next.cmd", "304000 p2 next next.cmd")):
            with self.subTest(old=old), self.assertRaises(ValueError):
                parse([line.replace(old, new) for line in lines])
        with self.assertRaises(ValueError):
            parse(lines + [lines[-1]])


if __name__ == "__main__":
    unittest.main()
