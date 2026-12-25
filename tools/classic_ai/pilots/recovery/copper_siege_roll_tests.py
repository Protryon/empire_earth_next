"""Perturb only the first emergency payment and verify the original observation."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_siege_roll as rolls
import copper_siege_scout as scout


class Perturbation(unittest.TestCase):
    def test_draws_require_the_exact_pilot_and_leave_the_order_in_place(self):
        text = "if not line then return end\n"+rolls.MARKER+"\n"
        for n in rolls.OFFSETS:
            a, b = (rolls.inject(text, n, buy) for buy in (False, True))
            self.assertEqual(a.replace("if true then", "if false then"), b)
            self.assertIn(f"for i = 1, {n} do ai", b.replace("values[i] = ",""))
            self.assertEqual(b.count(rolls.MARKER), 1)
        for bad in ("", text+text):
            with self.assertRaises(ValueError):
                rolls.inject(bad, 0, False)

    def test_draws_are_bound_to_player_clock_target_and_count(self):
        line = "EE-AI 123 p2 next next.print classic_lua siege.roll target=9 age=4 type=cav place=42 draw=1 values=3 | f=20"
        order = rolls.relief.Order(123,9,4,2,240)
        self.assertEqual(rolls.receipt([line], 2, 1, order), (3,))
        for bad in ("123", "p2", "target=9", "age=4", "draw=1", "values=3"):
            with self.subTest(key=bad), self.assertRaises(ValueError):
                rolls.receipt([line.replace(bad,bad+"11111")], 2, 1, order)
        with self.assertRaises(ValueError):
            rolls.receipt([line,line], 2, 1, order)

    def test_reject_a_shift_before_the_draw_or_an_unequal_horizon(self):
        a, b = [(0,dict(ms=10, oos=k)) for k in (0,1)]
        self.assertEqual(rolls.drift([a],[b],5,"oos"), 5)
        for base, trial in (([a],[b]), ([a],[]), ([a],[(0,dict(ms=11,oos=0))])):
            with self.assertRaises(ValueError):
                rolls.drift(base, trial, 12, "oos")


class Observers(unittest.TestCase):
    def test_first_rider_to_a_gun(self):
        before = "EE-AI 20 p2 next next.print classic_lua siege.respond target=44 type=gun_foo sent=2 cavalry=1"
        lines = [before.replace("p2","p1"),before.replace("gun_foo","ram"),before.replace("cavalry=1","cavalry=0")]
        self.assertIsNone(scout.first(lines,2))
        self.assertEqual(scout.first(lines+[before],2), (20,"44"))

    def test_only_available_local_producers_count(self):
        prefix = "EE-AI 99 p1 next next.print classic_lua siege."
        eyes = [prefix+"eyes enemy=7 guns=1 guard=4 riders=2 home=1 free=1 melee=1 idle=0"]
        budget = prefix+"budget target=42 type=gun_test count=3 troops=2 share=1000 retry=0"
        choices = prefix+"offers units=horse:1:2:1:1:1:60,bow:2:2:0:0:0:400,foot:2:1:1:1:1:60"
        r = scout.snapshot(eyes,[budget,choices],99,"42")
        self.assertEqual((r["blocked"],r["allowed"],r["enemy"]), (1,1,7))
        for args in (([budget],"42"), ([budget,choices],"43"), ([budget,choices.replace("2:0:0","2:0:1")],"42")):
            with self.assertRaises(ValueError):
                scout.snapshot(eyes,args[0],99,args[1])


if __name__ == "__main__":
    unittest.main()
