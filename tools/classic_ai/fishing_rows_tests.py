"""Check fishing orders and the link between surplus commands and citizen deaths."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from fishing_rows import orders


class FishingTests(unittest.TestCase):
    def test_counts_only_accepted_units_in_the_window_in_seat_two(self):
        lines = [
            "EE-AI 9 p2 next next.cmd train n=1 a=4005 b=1 result=ok",
            "EE-AI 10 p2 next next.cmd train n=2 a=8090 b=4 result=ok",
            "EE-AI 10 p2 next next.cmd train n=1 a=8090 b=1 result=refused",
            "EE-AI 11 p1 next next.cmd train n=1 a=8090 b=1 result=ok",
            "EE-AI 11 p2 next next.cmd train n=1 a=1074 b=3 result=ok",
            "EE-AI 12 p2 next next.cmd train n=1 a=11090 b=1 result=ok",
            "EE-AI 13 p2 next next.cmd train n=3 a=13098 b=3 result=ok",
        ]
        audit = orders(lines, 10, 12)
        self.assertEqual((audit["tech"], audit["ordered"], audit["citizens_ordered"]), (8090, 3, 1))

    def test_stale_attacker_and_off_map_removal(self):
        lines = [
            "EE-AI 10 p2 next next.print classic_lua army.kill citizens=1 surplus=1",
            "EE-AI 10 p2 next next.cmd delete n=1 a=0 b=0 result=ok",
            "EE-AI 10 p2 next next.death unit=citizen x=3 y=4 killer=1:9:2 now=wood",
            "EE-AI 10 p2 next next.death unit=citizen x=-10000 y=-10000 killer=1:7:8 now=idle",
        ]
        audit = orders(lines, 10, 10)
        for key in ("batches", "deleted", "on_map_loss", "on_wood", "off_map", "enemy_credit"):
            self.assertEqual(audit[key], 1, key)
        for missing in (1, 2):
            with self.assertRaisesRegex(ValueError, "surplus deaths"):
                orders(lines[:missing] + lines[missing + 1:], 10, 10)

    def test_an_unrelated_delete_cannot_confirm_a_batch(self):
        with self.assertRaisesRegex(ValueError, "surplus deaths"):
            orders([
                "EE-AI 10 p2 next next.print classic_lua army.kill citizens=1 surplus=1",
                "EE-AI 10 p2 next next.cmd delete n=1 a=0 b=0 result=refused",
                "EE-AI 10 p2 next next.death unit=citizen x=3 y=4 killer=-1:-:- now=gold",
                "EE-AI 11 p2 next next.cmd delete n=1 a=0 b=0 result=ok",
            ], 10, 11)


if __name__ == "__main__":
    unittest.main()
