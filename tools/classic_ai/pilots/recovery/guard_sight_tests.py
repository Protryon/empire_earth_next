"""Only visible or remembered units can enter a choice at order time."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import guard_sight as sight


def note(t, what):
    return f"EE-AI {t} p2 next next.print classic_lua {what} | f=1 w=1 s=2 g=1 i=5"


def sighting(kind, spec="-", n=0, t=60, part=1):
    return note(t, f"fort.intel player=1 era=3 src={kind} n={n} part={part} types={spec}")


class Sightings(unittest.TestCase):
    def setUp(self):
        self.order = [sighting(k) for k in sight.PLANNING if k != "two"]
        self.order.append(sighting("two", "cav03_horseman:3,inf04_phalanx:2", 5))
        self.lines = self.order + [
            note(60, "army.attack id=3 kind=0 mission=2 target=1 size=14"),
            note(90, "army.march id=3 n=1 at=1 ids=43:gun_siege04_catapult"),
            note(90, "army.roster id=3 lost=4 at=7,8 units=43")]

    def test_keep_an_unopposed_march(self):
        row, = sight.attacks(self.lines, 2)
        self.assertEqual(row["two"], "cav03_horseman:3 inf04_phalanx:2")
        self.assertEqual(row["now"], "")
        self.assertEqual(row["march_ms"], 90)
        self.assertIsNone(row["contact_ms"])
        self.assertFalse(row["contact"])

    def test_chunks_and_group_identity(self):
        rows = self.lines + [sighting("contact id=3", "horse:2", 3, t=100),
                             sighting("contact id=3", "bow:1", 3, t=100, part=2),
                             sighting("contact id=4", "other:5", 5, t=100)]
        row, = sight.attacks(rows, 2)
        self.assertEqual(row["contact"], "bow:1 horse:2")
        self.assertEqual(row["contact_ms"], 100)
        self.assertFalse(list(sight.attacks(rows, 1)))

    def test_invalid_contact(self):
        first = sighting("contact id=3", "horse:3", 3, t=100)
        for more in ([sighting("contact id=3", "horse:3", 3, t=80)],
                     [first, first], [first, first.replace("100 ", "101 ")],
                     [first.replace("horse:3", "horse:2")],
                     [first.replace("horse:3", "horse:2,horse:1")],
                     [first.replace("player=1", "player=2")],
                     [first.replace("part=1", "part=2")]):
            with self.assertRaises(ValueError):
                list(sight.attacks(self.lines+more, 2))

    def test_require_an_explicit_empty_sighting(self):
        for lines in (self.lines[1:], self.lines + self.order[:1]):
            with self.assertRaises(ValueError):
                list(sight.attacks(lines, 2))


if __name__ == "__main__":
    unittest.main()
