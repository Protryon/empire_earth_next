"""Measure owner changes independently of defense orders in a Classic replay."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import priest_orders as orders


def note(ms, body, seat=2):
    return f"EE-AI {ms} p{seat} next next.print classic_lua {body} | f=10000"


def swap(ms, old, new, unit="soldier", seat=2):
    return note(ms, f"temple.swap old={old} new={new} class={unit}", seat)


class Priests(unittest.TestCase):
    def test_control_observes_owner_without_issuing_a_command(self):
        lines = [swap(10, 16777218, 33554433), swap(11, 33554433, 33554434),
                 swap(12, 33554434, 16777219, "unknown"), swap(13, 41, 33554437),
                 swap(14, 16777218, 33554433, seat=1), swap(15, 16777220, 33554435)]
        r = orders.observe(lines, 2, 14, prices={"soldier": 140})
        self.assertEqual((r["swaps"], r["joined"], r["left"]), (4, 1, 1))
        self.assertEqual((r["joined_price"], r["left_price"], r["left_unknown"]), (140, 0, 1))
        self.assertEqual((r["now_ours"], r["targeted_swaps"], r["conversion_orders"]), (0, 0, 0))
        with self.assertRaisesRegex(ValueError, "duplicate swap"):
            orders.observe(lines + [lines[0]], 2, prices={})

    def test_repeated_target_orders_and_different_origins(self):
        lines = [note(8, "vigil.start kind=priest id=6 target=16777218 result=ok"),
                 note(9, "vigil.end kind=priest id=6 why=away"),
                 note(10, "temple.post id=6 tower=77 result=ok"),
                 note(12, "vigil.start kind=priest id=6 target=16777218 result=ok"),
                 swap(15, 16777218, 33554433), swap(16, 16777219, 33554434),
                 note(17, "vigil.end kind=priest class=soldier id=6 why=converted")]
        r = orders.observe(lines, 2, prices={"soldier": 140})
        self.assertEqual((r["first_order_ms"], r["conversion_orders"], r["targets"]), (8, 2, 1))
        self.assertEqual((r["joined"], r["targeted_swaps"], r["now_ours"]), (2, 1, 1))
        self.assertEqual((r["other_ends"], r["order_price"], r["joined_price"]), (1, 140, 280))
        self.assertEqual((r["posted"], r["towers"], r["after_post"]), (1, 1, 1))

    def test_a_check_a_cast_and_a_spent_spell(self):
        lines = [note(1, "vigil.start kind=priest result=watch"), note(2, "temple.post id=6 result=watch"),
                 note(3, "vigil.start kind=prophet result=ok"), note(4, "vigil.end kind=prophet why=gone"),
                 note(5, "vigil.start kind=prophet result=ok"), note(7, "vigil.end kind=prophet why=spent"),
                 note(8, "vigil.start kind=emissary result=refused")]
        r = orders.observe(lines, 2, prices={})
        self.assertEqual((r["conversion_checks"], r["conversion_orders"], r["conversion_refused"]), (1, 0, 1))
        self.assertEqual((r["post_checks"], r["posted"], r["spell_orders"], r["spell_spent"]), (1, 0, 2, 1))
        self.assertIsNone(r["first_order_ms"])


if __name__ == "__main__":
    unittest.main()
