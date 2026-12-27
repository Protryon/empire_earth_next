"""Score at the decision, including losses while waiting for the march."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import joined_fights as study


def event(ms, text):
    return f"EE-AI {ms} p1 next next.print classic_lua {text} | f=9"


class CombinedTests(unittest.TestCase):
    def setUp(self):
        self.normal = [event(10, "party.sent id=99 phase=3 n=2 members=18,19")]
        gun = "gun_siege04_catapult"
        line = "inf04_phalanx"
        self.combined = [
            event(10, f"army.handoff id=11 at=1 unit=4 name={gun}"),
            event(10, f"army.handoff id=11 at=2 unit=5 name={gun}"),
            event(10, f"army.handoff id=11 at=3 unit=18 name={line}"),
            event(10, "strategy.join id=11 enemy=2 guns=2 near=2 held=2 joined=1 cancelled=17 pool=4"),
            event(20, f"army.march id=11 n=2 at=1 ids=4:{gun},18:{line}"),
            event(20, "army.roster id=11 units=4,18"),
        ]

    def test_use_the_join_roster_even_when_a_gun_does_not_march(self):
        note, team = study.identity(self.normal, self.combined, 1, 90)
        self.assertEqual((note["march_ms"], note["marched"], set(team)), (20, 2, {"4", "5", "18"}))
        note, team = study.identity(self.normal, self.combined[:-2], 1, 90)
        self.assertEqual((note["march_ms"], note["marched"], len(team)), (None, 0, 3))

    def test_draws_need_same_values_and_exact_handoff_time(self):
        row = event(10, "decision.roll draws=0,65535")
        logs = ([row], [row])
        self.assertEqual(study.draws(logs, 1, 10, 2), (0, 65535))
        for other in ([], [row, row], [row.replace("0,65535", "1,65535")],
                      [row.replace("0,65535", "0")], [row.replace("p1", "p2")]):
            with self.subTest(other=other), self.assertRaises(ValueError):
                study.draws(([row], other), 1, 10, 2)
        with self.assertRaises(ValueError):
            study.draws(logs, 1, 11, 2)

    def test_check_both_groups(self):
        for i, old, new in [(0, "unit=4", "unit=19"), (1, "unit=5", "unit=4"),
                            (2, "unit=18", "unit=3"), (3, "joined=1", "joined=2"),
                            (3, "near=2", "near=3"), (3, "guns=2", "guns=3")]:
            lines = list(self.combined)
            lines[i] = lines[i].replace(old, new)
            with self.assertRaises(ValueError):
                study.identity(self.normal, lines, 1, 90)

    def test_different_opener_must_not_be_charged_to_a_later_join(self):
        normal = [b"CT 1 ms=5 x", b"CT 2 ms=11 y"]
        other = [normal[0], b"CT 2 ms=11 z"]
        study.verify_ticks(normal, other, 10)
        study.verify_ticks(normal, normal, None)
        for changed, start in [(other, None), (other[::-1], 10), (other, 12), ([], None)]:
            with self.assertRaises(ValueError):
                study.verify_ticks(normal, changed, start)


if __name__ == "__main__":
    unittest.main()
