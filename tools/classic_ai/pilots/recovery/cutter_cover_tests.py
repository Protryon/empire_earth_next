"""Require a real group move and follow only the citizens present on the first alarm."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cutter_cover as audit


def line(ms, body):
    return f"EE-AI {ms} p2 {body} | f=9 w=3456"


class Shelter(unittest.TestCase):
    def setUp(self):
        self.receipt = "next next.cmd move n=4 a=41 b=75 ids=642c29f7 first=33556124 result=ok reason=none"
        self.note = ("- next.print classic_lua cutters.evade at=41,63 home=41,75 foe=11 "
                     "crew=70 want=15 stock=4103 n=4 ids=33556124,33556144,33554537,33554437")

    def test_group_receipt(self):
        game = [line(400, self.receipt), line(400, self.note)]
        self.assertEqual(list(audit.moves(game, 1, 500)), [])
        ms, _, ids = next(audit.moves(game, 2, 400))
        self.assertEqual((ms, ids), (400, {33556124, 33556144, 33554537, 33554437}))
        for bad in (game[::-1], game + game, [line(399, self.receipt), game[1]],
                    [game[0].replace("ok", "refused"), game[1]], [game[0].replace("b=75", "b=74"), game[1]],
                    [game[0], game[1].replace("33554437", "33554438")], [game[0], game[1].replace("4103", "990")],
                    [game[0], game[1].replace("crew=70", "crew=20")]):
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                list(audit.moves(bad, 2, 500))

    def test_separate_garrison_removals_and_combat(self):
        rows = [line(12, "next next.death unit=citizen x=-10000 y=-10000 killer=1:archer:s id=1"),
                line(13, "next next.death unit=citizen x=-10000 y=-10000 killer=-1:-:- id=2"),
                line(14, "next next.death unit=citizen x=1 y=5 killer=1:archer:s id=3"),
                line(15, "next next.death unit=female_citizen x=7 y=9 killer=1:archer:s id=4")]
        out = audit.outcomes(rows, 2, 10, 15, {1, 2, 3, 4})
        self.assertEqual((out["dead"], out["combat_dead"], out["off_map"]), (2, 2, 2))
        self.assertEqual(out["first_death_ms"], 4)
        only = audit.outcomes(rows, 2, 10, 13, {1, 2})
        self.assertIsNone(only["first_death_ms"])

    def test_same_workers_on_same_clock(self):
        game = [line(2, "- deposit unit=1 res=3 amount=15"), line(10, "- deposit unit=1 res=3 amount=30"),
                line(11, "next next.cmd gather n=1 first=2 result=ok"),
                line(12, "- deposit unit=3 res=3 amount=10"), line(13, "- deposit unit=2 res=5 amount=5"),
                line(15, "next next.death unit=citizen id=1"), line(16, "- deposit unit=1 res=3 amount=1")]
        result = audit.outcomes(game, 2, 10, 15, {1, 2})
        self.assertEqual(result, dict(dead=1, combat_dead=0, off_map=0, first_death_ms=5, gather_orders=1, last_first_gather_ms=1,
                                      wood=30, other=5))
        with self.assertRaises(ValueError):
            audit.outcomes(game, 2, 10, 16, {1, 2})


if __name__ == "__main__":
    unittest.main()
