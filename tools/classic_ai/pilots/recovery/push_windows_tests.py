"""Match the retreat at the real decision tick with every chunk of the departing force."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import push_windows as report


def line(at, action):
    return f"EE-AI {at} p1 next next.print classic_lua {action} | f=0 w=3"


class Pressure(unittest.TestCase):
    def setUp(self):
        self.party = [line(20, "push.sent id=6 n=3 members=12,13"),
                      line(20, "push.sent id=6 n=3 members=14")]
        self.strength = "sent=3 alive=2 own=411 foe=18 at=3,1"
        self.back = "army.push back why=bled ms=80 " + self.strength
        self.press = "push.press id=6 " + self.strength

    def notes(self, *lines):
        return list(report.events(lines, 1, 501))

    def test_matches_a_single_attack(self):
        left = self.notes(*self.party, line(100, self.back))
        right = self.notes(*self.party, line(100, self.press),
                           line(200, self.back), line(300, self.back.replace("ms=80", "ms=280")))
        at, press = report.first(right)
        departed, team = report.match([left, right], at, press)
        self.assertEqual((departed, at, set(team)), (20, 100, {"12", "13", "14"}))
        self.assertEqual(report.withdrawal(right, at, departed)[0], 300)

    def test_reject_other_causes_and_missing_members(self):
        right = self.notes(*self.party, line(100, self.press))
        cases = [self.notes(*self.party, line(100, self.back.replace("bled", "peace"))),
                 self.notes(*self.party, line(100, self.back.replace("411", "414"))),
                 self.notes(*self.party, line(101, self.back)),
                 self.notes(self.party[0], line(100, self.back)),
                 self.notes(self.party[0], self.party[1].replace("14", "12"), line(100, self.back)),
                 self.notes(self.party[0], self.party[1].replace("14", "15"), line(100, self.back))]
        for data in cases:
            with self.subTest(data=data), self.assertRaises(ValueError):
                report.match([data, right], *report.first(right))

    def test_paired_boundary(self):
        data = list(report.events([line(501, self.press)], 1, 501))
        self.assertIsNone(report.first(data)[0])


if __name__ == "__main__":
    unittest.main()
