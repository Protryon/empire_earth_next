"""Enforce a single matching objective change, after identical deployment and combat."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import wall_retarget as wall


class Retarget(unittest.TestCase):
    first = "3000 p1 next next.print classic_lua fort.passage group=1"
    turn = "16000 p1 next next.print gap.turn at=6,6 from=11,6 goal=11,11"
    reuse = "16000 p1 next next.print gap.reused axis=y"

    def test_only_the_second_wall_is_optional(self):
        a = [self.first, self.turn, self.first.replace("3000", "20000")]
        b = [self.first, self.turn, self.reuse]
        self.assertEqual(wall.change(a, b), dict(turn_ms=16000, reuse_ms=16000, passages=2, new_passages=1))
        self.assertEqual(wall.change(a[:1], a[:1]),
                         dict(turn_ms=None, reuse_ms=None, passages=1, new_passages=1))

    def test_preexisting_differences_and_switches_must_fail(self):
        base = [self.first, self.turn]
        for wrong in ([self.first], [self.first, self.turn+"5"], [self.first+"2", self.turn],
                      base+[self.turn], base+[self.reuse.replace("16000", "1000")], base+[self.reuse]*2):
            with self.assertRaises(ValueError):
                wall.change(base, wrong)
        with self.assertRaises(ValueError):
            wall.change([self.first], ["another battle"])

    def test_controls_are_mirrored_and_holdout_layouts_are_new(self):
        old = list(wall.small())
        new = list(wall.forts())
        self.assertFalse({b.seed for _, b in old} & {b.seed for _, b in new})
        self.assertEqual({row["era"] for row, _ in new}, {3, 5})
        reverse = list(wall.reverse())
        self.assertFalse({b.seed for _, b in old+new} & {b.seed for _, b in reverse})
        self.assertTrue(all(b.facing == -1 for _, b in reverse))
        for panel, count in ((old, 12), (new, 96), (reverse, 48)):
            self.assertEqual(len({b.encounter() for _, b in panel}), count)
            for seat in (1, 2):
                self.assertEqual(sum(b.seat == seat for _, b in panel), count//2)
            for _, b in panel:
                self.assertEqual(b.order, "pilot")
                self.assertEqual(b.defense.count(wall.s.BARRACKS), 1)
                self.assertEqual(sum(u in wall.s.WALLS for u in b.defense), 11)

    def test_reject_a_new_controller_without_a_new_record(self):
        with self.assertRaisesRegex(ValueError, "wrong siege"):
            wall.script(b"return M\n", wall.LIVE)


if __name__ == "__main__":
    unittest.main()
