"""Separate purchases, Priest observations and opportunities for a direct order."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_priests as priests


def line(ms, body):
    return f"EE-AI {ms} p2 {body} | f=0 w=0 s=0 g=0 i=0"


def reading(ms, **changes):
    d = dict(id=8, kind="priest", x=0, y=3, owner="engine", order="idle", inside=0, power=50,
             range=450, next=16)
    d.update(changes)
    return line(ms, "next next.print classic_lua temple.unit "+" ".join(f"{k}={v}" for k,v in d.items()))


class Availability(unittest.TestCase):
    def test_available_in_range_is_a_subset_of_powered(self):
        samples = [reading(10), reading(20, next=-1), reading(30, inside=1), reading(40, owner="lua"),
                   reading(50, order="move"), reading(60, power=49), reading(70, next=17), reading(80)]
        counts = priests.summarize(list(priests.availability(samples, 2, 80)))
        self.assertEqual((counts["samples"], counts["powered"], counts["eligible"], counts["close"],
                          counts["opportunities"], counts["distinct"]), (7, 6, 3, 5, 1, 1))

    def test_wrong_seat_and_duplicate_sample(self):
        for seat, samples in [(1, [reading(50)]), (2, [reading(10), reading(10)])]:
            with self.assertRaises(ValueError):
                list(priests.availability(samples, seat, 100))

    def test_ordered_and_lost_are_separate(self):
        good = "next next.cmd train n=1 a=1076 b=1 result=ok"
        lines = [line(12, good), line(13, good.replace("ok", "busy")), line(15, good),
                 line(17, "cp unit.death unit=priest goal=move"), line(20, good)]
        result = priests.spending(lines, 2, 20, {"1076": "priest"})
        self.assertEqual((result["priest"], result["lost"], result["died_move"]), (2, 1, 1))


if __name__ == "__main__":
    unittest.main()
