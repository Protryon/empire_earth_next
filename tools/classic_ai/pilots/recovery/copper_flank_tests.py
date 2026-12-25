"""Only the first changed deployment has a same-roster counterfactual."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_flank as f


def moves(*items):
    return ["EE-AI " + s + " | f=0 w=0 s=0 g=0 i=0" for s in items]


class Orders(unittest.TestCase):
    one = "100 p2 next next.cmd move n=1 a=7 b=8 first=15 result=ok"
    two = "100 p2 next next.cmd move n=1 a=7 b=8 first=16 result=ok"
    form = "100 p2 next next.print classic_lua siege.form enemy=5 guard=26 sent=2"

    def test_match_by_time_owner_id_and_tile(self):
        lines = moves(self.one, self.two, self.form)
        self.assertEqual(list(f.launches(lines, 1)), [])
        [(ms, foe, guard, ids, first)] = list(f.launches(lines, 2))
        self.assertEqual((ms, foe, guard, set(ids)), (100, 5, 26, {"15", "16"}))
        self.assertEqual(first, self.one.partition("next.cmd ")[2])
        for bad in (self.one, self.two.replace("a=7", "a=8"), self.two.replace("100", "99"),
                    self.two.replace("ok", "busy"), self.two.replace("p2", "p1"), self.two.replace("n=1", "n=2")):
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                list(f.launches(moves(self.one, bad, self.form), 2))

    def test_gun_credit_is_distinct_from_other_kills(self):
        gun = "p1 cp unit.death unit=gun_siege04_catapult x=0 y=2 killer=2:cav:s"
        lines = moves(f"99 {gun} id=6 last=14", f"100 {gun} id=7 last=15",
                      f"220 {gun} id=8 last=20", f"240 {gun} id=9 last=15")
        self.assertEqual(f.guns(lines, 2, {"15": "rider"}, 100, 240),
                         {"guns_lost": 2, "by_riders": 1, "first_gun_ms": 0})
        with self.assertRaises(ValueError):
            f.guns(lines*2, 2, {"15": "rider"}, 100, 240)

    def test_duplicates_and_mismatched_games_rejected(self):
        a = dict(seed=1889, seat=1, offset=1, policy="a", sample_ms=1200, end_ms=1300)
        for b in (a, dict(a, policy="b", seat=2), dict(a, policy="b", end_ms=1000)):
            with self.assertRaises(ValueError):
                list(f.compare([], [a, b], [60]))


if __name__ == "__main__":
    unittest.main()
