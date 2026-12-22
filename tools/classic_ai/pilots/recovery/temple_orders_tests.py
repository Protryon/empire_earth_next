"""Separate paid temple orders, group requests, observations and effects."""
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import temple_orders as temple


def note(ms, body, seat=2):
    return f"EE-AI {ms} p{seat} next next.print classic_lua support.{body} | f=10000"


def buy(ms, tech=1077, producer=18, seat=2, result="ok", n=1):
    return f"EE-AI {ms} p{seat} next next.cmd train n={n} a={tech} b=1 first={producer} result={result} | g=15"


class Temple(unittest.TestCase):
    def test_paid_orders_at_one_producer_in_one_update(self):
        lines = [buy(10, 1076), buy(10), buy(10), buy(10, producer=19), buy(10, result="refused", n=0),
                 buy(11), buy(11, seat=1), buy(11, 1000), buy(12)]
        r = temple.observe(lines, 2, 11)
        self.assertEqual((r["priest"], r["prophet"], r["refused"]), (1, 4, 1))
        self.assertEqual((r["prophet_first_ms"], r["prophet_batch"], r["priest_batch"]), (10, 2, 1))
        with self.assertRaisesRegex(ValueError, "unexpected temple receipt"):
            temple.observe([buy(12, n=2)], 2)

    def test_unpaid_slots_and_conversion_belong_to_the_logged_seat(self):
        lines = [note(10, "limit kind=prophet"), note(10, "counter kind=prophet"),
                 note(11, "request kind=priest"), note(11, "turn id=7 class=citizen"),
                 note(11, "turn id=5 class=priest", 1), note(12, "counter kind=prophet")]
        r = temple.observe(lines, 2, 11)
        self.assertEqual((r["prophet_checks"], r["prophet_counter"], r["priest_requested"]), (1, 1, 1))
        self.assertEqual((r["converted_away"], r["priest"], r["prophet"]), (1, 0, 0))
        self.assertIsNone(r["priest_first_ms"])

    def test_orders_and_casting_observations_have_different_denominators(self):
        lines = [note(10, "seen kind=prophet id=1 held=engine action=idle"),
                 note(20, "seen kind=prophet id=1 held=engine action=move"),
                 note(20, "seen kind=prophet id=3 held=lua action=cast"),
                 note(25, "seen kind=priest id=8 held=engine action=attack"),
                 "EE-AI 20 p2 next next.cmd cast n=1 a=1018 result=ok",
                 "EE-AI 21 p2 next next.cmd cast n=0 a=1018 result=refused"]
        r = temple.observe(lines, 2)
        self.assertEqual((r["prophet_distinct"], r["prophet_seen"], r["prophet_engine"]), (2, 3, 2))
        self.assertEqual((r["prophet_idle"], r["prophet_busy"], r["prophet_casting"]), (1, 1, 1))
        self.assertEqual((r["priest_busy"], r["cast_attempts"], r["cast_accepted"]), (1, 2, 1))

    def test_last_goal_at_death(self):
        lines = [f"EE-AI 20 p2 cp unit.death unit=prophet goal={goal}" for goal in ("attack", "none", "move", "cast")]
        lines += ["EE-AI 20 p1 cp unit.death unit=prophet goal=none",
                  "EE-AI 20 p2 cp unit.death unit=priest goal=attack"]
        r = temple.observe(lines, 2)
        self.assertEqual(r["prophet_lost"], 4)
        for k in ("prophet_attack", "prophet_move", "prophet_none", "prophet_other", "priest_attack"):
            self.assertEqual(r[k], 1)

    def test_both_seats_include_zeros_and_duplicate_controls_fail(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "17").mkdir()
            (root / "17/game.log").write_text(buy(90))
            self.assertEqual([(r["seed"], r["seat"], r["prophet"]) for r in temple.controls([root])],
                             [(17, 1, 0), (17, 2, 1)])
            with self.assertRaisesRegex(ValueError, "duplicate control"):
                list(temple.controls([root, root]))


if __name__ == "__main__":
    unittest.main()
