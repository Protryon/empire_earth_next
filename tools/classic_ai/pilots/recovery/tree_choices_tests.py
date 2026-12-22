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
        marker = line.replace("crew.near", "crew.bypass")
        self.assertEqual(list(trees.redirects([marker, move(tree=60)], 1, 100, local=True, bypass=True)),
                         [(100, 8, 60, 61, True)])
        with self.assertRaises(ValueError):
            list(trees.redirects([marker, move()], 1, 100, local=True, bypass=True))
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

    def test_each_cutter_has_one_complete_followup(self):
        orders = [(t, worker, 60, 61, True) for t, worker in ((100, 8), (101, 9), (105, 8), (106, 10))]
        lines = [deposit(100), move(), move(101, worker=9), deposit(104), move(105), move(106, worker=10),
                 deposit(110), "EE-AI 111 p2 combat hit source=21 victim=8 owner=1 x=3 y=4 hp=4",
                 "EE-AI 115 p1 next next.death unit=citizen id=8 x=6 y=8",
                 deposit(120101, worker=9), deposit(120102, worker=9)]
        result = trees.follow_cutters(lines, 1, 120105, orders, bypass=False)
        self.assertEqual(result, dict(followed_2m=2, returned_2m=2, wood_2m=30,
                                      reassigned_2m=1, hit_2m=1, lost_2m=1))
        later = trees.follow_cutters(lines, 1, 300105, orders, bypass=False, minutes=5)
        self.assertEqual((later["followed_5m"], later["wood_5m"]), (2, 45))
        with self.assertRaisesRegex(ValueError, "unmatched"):
            trees.follow_cutters(lines, 1, 120105, orders, bypass=True)

    def test_same_worker_and_target_in_the_original_order(self):
        with self.assertRaises(ValueError):
            trees.first_loads([move()], 1, 100, {8: 60})

    def test_no_observations_on_loss_before_copper(self):
        self.assertTrue(all(v is None for v in trees.first_loads([], 2, None, {}).values()))

    def test_late_redirect_has_no_five_minute_result(self):
        self.assertTrue(all(v is None for v in trees.first_loads([move()], 1, 100, {8: 61}, cutoff=300099).values()))
        self.assertEqual(trees.first_loads([move()], 1, 100, {8: 61}, cutoff=300100)["returned"], 0)

    def test_orders_can_change_before_unit_positions_differ(self):
        old, new = [move(8), move(tree=60)], [move(8), move()]
        first = (100, 8, 60, 61, True)
        trees.check_first_command(old, new, 1, first, 2950)
        trees.check_first_command(new, new, 1, None, None)
        for earlier, tick in ((old, 99), (new, 110), ([move(8, worker=9), move(tree=60)], 110),
                              (old, None), (old[:-1], 110)):
            with self.assertRaises(ValueError):
                trees.check_first_command(earlier, new, 1, first, tick)

    def test_projection_checks_size_owner_and_expiration(self):
        alert = "EE-AI 100 p1 - next.print classic_lua militia.zone at=5,6 source=militia flee=4"
        route = "EE-AI 30100 p1 next next.print classic_lua crew.near at=1,1 dest=21,1"
        lines = [alert, alert.replace("p1", "p2").replace("flee=4", "flee=8"), route,
                 route.replace(",1", ",2"), route.replace("30100", "30101"), route.replace("30100", "30102")]
        results = list(trees.zone_checks(lines, 1, 30101))
        self.assertEqual(results, [dict(inside=False, distance=5, radius=4), dict(inside=True, distance=4, radius=4),
                                   dict(inside=False, distance=None, radius=None)])


if __name__ == "__main__":
    unittest.main()
