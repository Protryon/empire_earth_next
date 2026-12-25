"""Mixed-response checks for split targets and exact engagement time."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import mixed_response as r


def team():
    return [(100, "fight", {"soldiers":"1", "citizens":"3"}, []),
            (100, "attack", {"a":"91"}, [2, 4]), (100, "attack", {"a":"92"}, [5, 6]),
            (130, "attack", {"a":"93"}, [5, 8])]


class Mixed(unittest.TestCase):
    def test_count_workers_once_and_separate_same_target(self):
        self.assertEqual(r.mixed(team(), 100, 4), ({2, 5, 6}, {2}))
        self.assertEqual(r.mixed(team(), 100, 6), ({2, 4, 5}, {5}))
        with self.assertRaises(ValueError):
            r.mixed(team(), 100, 8)

    def test_unverified_team_and_incomplete_receipts(self):
        for data in ([], team()[1:], team()[:2], [team()[0], team()[2], team()[2]],
                     [(100, "fight", {"soldiers":"2", "citizens":"2"}, [])]+team()[1:],
                     team()[:2]+[(100, "attack", {"a":"92"}, [2, 7])],
                     team()[:2]+[(100, "attack", {"a":"92"}, [7, 7])],
                     team()[:2]+[(100, "attack", {"a":"92"}, [])],
                     team()[:2]+[(110, "attack", {"a":"92"}, [5, 6])]):
            with self.assertRaises(ValueError):
                r.mixed(data, 100, 4)

    def test_replacement_leaves_one_soldier(self):
        direct = [(100, "fight", {"citizens":"0", "soldiers":"1"}, []),
                  (100, "attack", {"a":"91"}, [4])]
        self.assertEqual(r.only_soldier(direct, 100, 4), 91)
        for events in ([], team(), direct[:1], direct+[direct[1]], direct[:1]+[team()[1]]):
            with self.assertRaises(ValueError):
                r.only_soldier(events, 100, 4)

    def test_controls_match_until_the_exact_militia_call(self):
        lines = ["same", "EE-AI 100 p2 - next.print classic_lua militia fight citizens=3 soldiers=1"]
        held = [lines[0], lines[1].replace("citizens=3", "citizens=0")]
        r.check_time(lines, held, 2, 100)
        for change in (lines, held[:1], held[1:], ["different", held[1]],
                       ["same", held[1].replace("p2", "p1")]):
            with self.assertRaises(ValueError):
                r.check_time(lines, change, 2, 100)


if __name__ == "__main__":
    unittest.main()
