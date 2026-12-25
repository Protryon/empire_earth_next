from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_raid_sides as survey
from copper_exit_cohorts import common_end, match


class WithdrawalOrders(unittest.TestCase):
    def test_an_early_finish_elsewhere_does_not_truncate_a_matched_follow_up(self):
        a = dict(sample_ms="80", end_ms="180", roll_ms="3", draws="1")
        b = dict(a, end_ms="900")
        self.assertEqual(common_end(a, b, False), 80)
        self.assertEqual(common_end(a, b, True), 180)
        self.assertEqual(common_end(b, a, True), 180)
        for bad in (dict(a, end_ms="79"), dict(a, draws="2"), dict(a, sample_ms="90")):
            with self.assertRaises(ValueError):
                common_end(bad, b, True)

    def test_only_workers_sent_back_toward_the_attack(self):
        workers = {1: (1, 1, "move"), 2: (3, 1, "idle"), 3: (2, 1, "move")}
        foes = [(2, 0, 2), (2, 2, 2)]
        self.assertEqual(survey.opposite(workers, foes, (4, 1), (2, 1), [(4, 1), (0, 1), (-3, 1)]),
                         ([1], (0, 1), [1]))
        self.assertEqual(survey.opposite(workers, foes, (4, 1), (2, 1), [(1, 7), (7, 7)]),
                         ([1], None, []))

    def test_options_stay_with_the_correct_decision_and_player(self):
        lines = ["EE-AI 54 p1 - next.print classic_lua militia.sites from=1,3 home=1,1 kind=town",
                 "EE-AI 54 p2 - next.print classic_lua militia.option pos=5,1",
                 "EE-AI 54 p1 - next.print classic_lua militia.option pos=3,4"]
        self.assertEqual(survey.options(lines, 1), {54: ("town", (1, 3), [(3, 4)])})
        for bad in (lines[1:], lines+[lines[0]], lines+[lines[-1].replace("54", "55")]):
            with self.assertRaises(ValueError):
                survey.options(bad, 1)

    def test_both_moves_must_account_for_every_worker_once(self):
        a = dict(ms=5, x=4, y=1, result="ok", identified=True, workers=list(range(12)), pulled=12)
        b = dict(a, x=1, y=4, workers=list(range(12, 20)), pulled=8)
        def check(rows):
            return match(rows, 5, (4, 1), (1, 4), 20, 8)
        self.assertEqual(check([a, b]), (set(b["workers"]), set(a["workers"])))
        for bad in (dict(b, result="denied"), dict(b, identified=False), dict(b, ms=4), dict(b, x=4, y=1),
                    dict(b, workers=list(range(11, 19))), dict(b, workers=[12]*8), dict(b, pulled=9)):
            with self.assertRaises(ValueError):
                check([a, bad])
        all_workers = dict(b, workers=list(range(20)), pulled=20)
        self.assertEqual(match([all_workers], 5, (4, 1), (1, 4), 20, 20), (set(range(20)), set()))


if __name__ == "__main__":
    unittest.main()
