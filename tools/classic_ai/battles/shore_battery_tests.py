"""Checks for the two-seat offshore bombardment fixture."""
from dataclasses import replace
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import shore_battery as shore


class Battery(unittest.TestCase):
    case = shore.Case(3534, "bronze", 2, 1, False, "interrupt")
    trace = """EE-AI 1000 p1 next next.print salvo.row p=1 ms=1000 hp=4720 count=4 crew=0
EE-AI 2000 p2 next next.print salvo.row p=2 ms=2000 hp=1750 count=1 crew=1
EE-AI 150000 p1 next next.print salvo.start tower=11 stale=0
EE-AI 150000 p1 next next.print salvo.stats seat=1 range=600 hp=4720
EE-AI 151000 p2 next next.print salvo.stats seat=2 range=500 hp=1750
EE-AI 200000 p2 next next.print salvo.row p=2 ms=200000 hp=1020 count=1 crew=1
EE-AI 201000 p1 next next.print salvo.watch ids=31
EE-AI 201000 p1 next next.cmd attack n=1 a=31 first=21 result=ok
EE-AI 201000 p1 next next.print classic_lua coast.crew id=1 gun=11 ship=21 citizen=31
EE-AI 202000 p2 next next.print salvo.row p=2 ms=202000 hp=1050 count=1 crew=1
EE-AI 220000 p2 next next.print salvo.row p=2 ms=220000 hp=0 count=0 crew=0
EE-AI 487000 p1 next next.print salvo.row p=1 ms=487000 hp=3370 count=3 crew=0
EE-AI 487000 p2 next next.print salvo.row p=2 ms=487000 hp=0 count=0 crew=0
"""

    def test_panel_varies_one_order_on_identical_positions(self):
        cases = list(shore.panel([3534,3535,3537,3538]))
        self.assertEqual(len(cases), 192)
        self.assertEqual(len(set(cases)), 192)
        for a, b in zip(cases[::2], cases[1::2], strict=True):
            self.assertEqual(a.settings() | {"policy": "interrupt"}, b.settings())
        scripts = shore.controllers()
        self.assertEqual(scripts["focus.lua"], scripts["interrupt.lua"].replace(
            b"local tasked = interrupt(wing, gun, away)", b"local tasked = nil"))
        self.assertEqual(scripts["stay.lua"], scripts["interrupt.lua"].replace(
            b"local away = withdraw(wing, gun, ai.time())", b"local away = {}"))

    def test_only_visible_repairs_with_accepted_orders_count(self):
        row = shore.score(self.case, self.trace)
        self.assertEqual((row["watched"], row["picked"], row["kept"]), (1, 1, 0))
        self.assertEqual((row["ms"], row["cleared"], row["healed"]), (70000, 1, 30))
        self.assertEqual((row["lost"], row["crew_lost"]), (1, 1))
        for original, changed in (("ids=31", "ids="), ("gun=11", "gun=9"), ("first=21", "first=25"),
                                  ("a=31", "a=32"), ("n=1 a=", "n=2 a="), ("result=ok", "result=refused"),
                                  ("201000 p1 next next.cmd", "200000 p1 next next.cmd"),
                                  ("487000", "482000"), ("range=600 hp=4720", "range=600 hp=4719")):
            with self.subTest(original=original), self.assertRaises(ValueError):
                shore.score(self.case, self.trace.replace(original, changed))

    def test_keep_an_existing_target_separately(self):
        event = self.trace.replace("coast.crew", "coast.keep").replace("next.cmd attack", "next.cmd stop")
        row = shore.score(self.case, event)
        self.assertEqual((row["picked"], row["kept"]), (0, 1))
        with self.assertRaisesRegex(ValueError, "visible repair"):
            shore.score(self.case, event.replace("ids=31", "ids="))
        with self.assertRaisesRegex(ValueError, "visible repair"):
            shore.score(replace(self.case, policy="focus"), event)

    def test_individual_withdrawal_requires_an_accepted_move(self):
        withdrawal = ("EE-AI 215000 p1 next next.cmd move n=1 a=9 b=2 first=8 result=ok\n"
                      "EE-AI 215000 p1 next next.print classic_lua coast.pull id=1 ship=8 at=9,2\n")
        event = self.trace.replace("EE-AI 220000", withdrawal + "EE-AI 220000")
        trial = shore.score(self.case, event)
        stay = replace(self.case, policy="stay")
        self.assertEqual(trial["pulled"], 1)
        shore.check_pair(shore.score(stay, self.trace), trial)
        with self.assertRaisesRegex(ValueError, "unconfirmed withdrawal"):
            shore.score(stay, event)
        with self.assertRaisesRegex(ValueError, "unconfirmed withdrawal"):
            shore.score(self.case, event.replace("b=2", "b=3"))

    def test_no_intervention_must_repeat(self):
        trial = shore.score(self.case, self.trace.replace("coast.crew", "coast.volley"))
        control = trial | {"policy": "focus"}
        shore.check_pair(control, trial)
        with self.assertRaisesRegex(ValueError, "unequal ship_range"):
            shore.check_pair(control, trial | {"ship_range": 800})
        with self.assertRaisesRegex(ValueError, "without an intervention"):
            shore.check_pair(control, trial | {"tower_hp": 5})


if __name__ == "__main__":
    unittest.main()
