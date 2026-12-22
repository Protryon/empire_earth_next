import sys
from pathlib import Path
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import tree_choices as trees


def move(ms=100, worker=8, tree=61, result="ok"):
    return (f"EE-AI {ms} p1 next next.cmd gather n=1 a={tree} b=0 ids=abc first={worker} "
            f"result={result} reason=none | f=0")


def deposit(ms, worker=8, res=3):
    return f"EE-AI {ms} p1 - deposit unit={worker} cls=32 res={res} amount=15 | f=0"


class TreeTests(unittest.TestCase):
    choice = "EE-AI 100 p1 next next.print classic_lua arrival.split id=8 from=60 to=61 before=6 after=5 | f=0"

    def test_accepted_and_refused(self):
        for result in ("ok", "failed"):
            events = [self.choice, move(result=result), self.choice.replace("AI 100", "AI 101")]
            self.assertEqual(list(trees.redirects(events, 1, 100)), [(100, 8, 60, 61, result == "ok")])
            self.assertEqual(list(trees.redirects(events, 2, 100)), [])

    def test_rejects_wrong_receipts(self):
        for extra in ([], [move(101)], [move(tree=60)], [move(worker=7)], [self.choice, move()]):
            with self.assertRaises(ValueError):
                list(trees.redirects([self.choice, *extra], 1, 200))

    def test_requires_room(self):
        for old, new in (("to=61", "to=60"), ("before=6", "before=5"), ("after=5", "after=6")):
            with self.assertRaises(ValueError):
                list(trees.redirects([self.choice.replace(old, new), move()], 1, 200))

    def test_local_tree_requires_a_long_trip_and_a_nearby_alternative(self):
        line = ("EE-AI 100 p1 next next.print classic_lua crew.near worker=8 at=1,3 tree=60 "
                "dest=1,16 to=61 localpos=7,11 store=20")
        self.assertEqual(list(trees.redirects([line, move()], 1, 100, local=True)), [(100, 8, 60, 61, True)])
        for old, new in (("7,11", "8,11"), ("1,16", "1,15"), ("to=61", "to=60"), ("worker=8", "worker=6")):
            with self.assertRaises(ValueError):
                list(trees.redirects([line.replace(old, new), move()], 1, 200, local=True))

    def test_wood_after_order_until_next_known_assignment(self):
        lines = [move(), move(worker=9), deposit(100), deposit(101, res=4), deposit(102, worker=7),
                 move(103, result="failed"), deposit(110), move(120, tree=72), deposit(120),
                 deposit(125), deposit(120100, worker=9), deposit(120101, worker=9), deposit(300101, worker=9)]
        self.assertEqual(trees.first_loads(lines, 1, 100, {8: 61, 9: 61}),
                         dict(returned=2, wood_before_reassignment=45, new_order_2m=1,
                              wood_in_two_minutes=60, wood_in_five_minutes=75))

    def test_same_worker_and_target_in_the_original_order(self):
        with self.assertRaises(ValueError):
            trees.first_loads([move()], 1, 100, {8: 60})

    def test_no_observations_on_loss_before_copper(self):
        self.assertTrue(all(v is None for v in trees.first_loads([], 2, None, {}).values()))


if __name__ == "__main__":
    unittest.main()
