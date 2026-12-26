"""Test how the same fighters are followed when their group stays at home."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import deadline_group as groups


class Deadlines(unittest.TestCase):
    base = "EE-AI 800 p1 next next.print classic_lua "
    first = base + "army.march id=10 n=2 at=1 ids=17:arch03_simple_bowman"
    last = base + "army.march id=10 n=2 at=2 ids=22:inf02_spearman"
    record = base + "army.reserve id=10 first=1 ready=2 units=17,22"
    task = base + "army.task id=10 mission=1 reserve at=4,9 units=2 ready=2"

    def test_separate_credited_kills_from_total_losses(self):
        lines = [
            f"EE-AI {ms} p{seat} next next.death unit=citizen id={uid} killer={killer}:inf02_spearman:s"
            for uid, (ms, seat, killer) in enumerate((
                (7, 1, 2), (8, 1, 2), (9, 1, -1), (10, 2, 1), (11, 2, 1), (12, 2, 1)
            ), 1)
        ]
        self.assertEqual(groups.hostile_losses(lines, 1, 8, 12), dict(killed_by_enemy=1, killed_by_us=2))
        self.assertEqual(groups.hostile_losses(lines, 2, 8, 12), dict(killed_by_enemy=2, killed_by_us=1))

    def test_both_ways_to_keep_the_same_soldiers(self):
        control = [self.first, self.last]
        group, members = groups.dispatch(control, 1, 800)
        self.assertEqual((group, list(members)), ("10", ["17", "22"]))
        self.assertEqual(groups.match(control, 1, 800, group, members), "march")
        for role in ("reserve", "pool"):
            variant = [self.record, self.task.replace("reserve", role)]
            self.assertEqual(groups.match(variant, 1, 800, group, members), role)

    def test_incomplete_ambiguous_or_unmatched_parties(self):
        for parts in ([self.first], [self.last], [self.first, self.last.replace("id=10", "id=11")],
                      [self.first, self.last.replace("22:", "17:")]):
            with self.assertRaises(ValueError):
                groups.dispatch(parts, 1, 800)
        group, members = groups.dispatch([self.first, self.last], 1, 800)
        for variant in ([self.record], [self.record, self.task, self.task],
                        [self.record, self.task, self.first, self.last],
                        [self.task, self.first, self.last],
                        [self.record, self.task.replace("mission=1", "mission=2")],
                        [self.record, self.task.replace("ready=2", "ready=1")],
                        [self.record, self.task.replace("units=2", "units=3")],
                        [self.last.replace("at=2", "at=1"), self.first.replace("at=1", "at=2")],
                        [self.record.replace("17,22", "17,32"), self.task],
                        [self.record.replace("first=1", "first=2"), self.task],
                        [self.record.replace("ready=2", "ready=0"), self.task],
                        [self.record, self.task.replace("800", "900")]):
            with self.assertRaises(ValueError):
                groups.match(variant, 1, 800, group, members)


if __name__ == "__main__":
    unittest.main()
