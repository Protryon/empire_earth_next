"""Protect the matched town push and distinguish a gap from a tower on the near side."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import breach_retarget as retarget
import breach_follow_tests as fixtures

note = fixtures.note


class Crossing(unittest.TestCase):
    change = dict(group="2", axis="y", origin="7,10", at="4,8", goal="1,5", **{"from": "2,7"})
    order = dict(task="push", group="2", at="4,8", goal="2,7")
    call = note(45, "fort.reuse group=2 at=4,8 from=2,7 goal=1,5 axis=y origin=7,10")
    army = [fixtures.Breaches.raid.replace("party", "push"),
            fixtures.Breaches.volley.replace("raid", "push")+" origin=7,10 goal=2,7",
            fixtures.Breaches.lost, fixtures.Breaches.opened.replace("raid", "push")]

    def test_straight_wall_on_both_axes_and_directions(self):
        retarget.geometry(self.change, self.order)
        right = dict(self.change, axis="x", origin="7,5", goal="1,12", **{"from": "8,11"})
        retarget.geometry(right, dict(self.order, goal="8,11"))
        for bad in (dict(origin="2,7"), dict(origin="4,6"), dict(goal="2,7"),
                    dict(axis="x", goal="1,12"), dict(goal="6,7"), dict(group="13")):
            with self.assertRaises(ValueError):
                retarget.geometry(self.change | bad, self.order)

    def test_only_members_of_the_original_push(self):
        death = "EE-AI 60 p1 cp unit.death unit=horse id=14 killer=2:sword:s"
        swap = note(50, "push.swap id=2 old=12 new=14")
        other = death.replace("id=14", "id=15")
        rows = list(retarget.follow([self.army+[other], self.army+[self.call, swap, death]], 1, 45,
                                    120045, {"horse": 110}))
        self.assertEqual([(i, r["members"], r["dead"], r["lost"]) for i, r in rows],
                         [(0, 2, 0, 0), (1, 2, 1, 110)])

    def test_wrong_wall_or_firing_position(self):
        for bad in (dict(origin="7,12"), dict(at="4,9"), dict(group="1")):
            with self.assertRaises(ValueError):
                retarget.reference(self.army, 1, 45, self.change | bad)
        with self.assertRaises(ValueError):
            retarget.reference(self.army, 1, 180035, self.change)
        with self.assertRaises(ValueError):
            retarget.reference(self.army + [self.army[-1]], 1, 45, self.change)


if __name__ == "__main__":
    unittest.main()
