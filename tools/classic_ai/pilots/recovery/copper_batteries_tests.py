"""Replay checks and player-specific dispatches in a multiplayer log."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_batteries as b


def note(t, s):
    return f"EE-AI {t} p3 next next.print classic_lua army.{s} | f=2 w=3 s=4 g=5 i=6"


class Rosters(unittest.TestCase):
    first = note(10, "march id=7 n=2 at=1 ids=90:gun_siege04_catapult")
    rest = note(10, "march id=7 n=2 at=2 ids=91:inf04_phalanx")
    issued = note(10, "roster id=7 lost=0 at=7,8 units=90,91")
    marked = [first, rest, issued]

    def test_all_operating_ids_match(self):
        self.assertEqual(b.teams(self.marked, 3), {(10, 7): {"90": "gun_siege04_catapult", "91": "inf04_phalanx"}})
        self.assertEqual(b.teams(self.marked, 2), {})
        for old, new in [("91:", "90:"), ("91:", "92:"), ("at=2", "at=1"), ("n=2", "n=3"),
                         ("inf04_phalanx", "-"), ("p3", "p1")]:
            with self.assertRaises(ValueError):
                b.teams([self.first, self.rest.replace(old,new), self.issued], 3)
        for lines in ([self.first], [self.issued], [self.first, self.issued]):
            with self.assertRaises(ValueError):
                b.teams(lines, 3)

    def test_observer_cannot_change_other_events(self):
        self.assertEqual(b.observe([self.issued], self.marked, 3), 1)
        with self.assertRaises(ValueError):
            b.observe([self.issued], self.marked, 1)
        with self.assertRaises(ValueError):
            b.observe([self.issued], self.marked+[note(11, "launch")], 3)

    def test_two_on_one_ignores_ally_and_clips_at_end_of_log(self):
        lines = self.marked + [
            "EE-AI 11 p3 combat hit source=90 victim=22 owner=2 hp=9",
            "EE-AI 12 p3 combat hit source=90 victim=23 owner=1 hp=40",
            "EE-AI 14 p2 cp unit.death unit=horse id=22 last=90",
            "EE-AI 15 p1 cp unit.death unit=horse id=23 last=90",
            "EE-AI 16 p3 cp unit.death unit=inf04_phalanx id=91 killer=1:b_guard_tower_bronze:s last=65",
            "EE-AI 17 p3 cp unit.death unit=gun_siege04_catapult id=90 killer=1:horse:s last=66",
        ]
        prices = {"horse": 120, "inf04_phalanx": 60}
        [r] = b.assess(lines, 3, {1}, 60, 16, prices)
        self.assertEqual((r["size"], r["guns"], r["phalanxes"], r["observed_ms"]), (2,1,1,7))
        self.assertEqual((r["gun_damage"], r["killed"], r["dead"], r["by_tower"], r["exchange"]), (40,120,1,1,60))
        with self.assertRaises(ValueError):
            list(b.assess(lines, 3, {1,3}, 60, 16, prices))


if __name__ == "__main__":
    unittest.main()
