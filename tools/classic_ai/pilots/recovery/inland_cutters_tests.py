"""Trace real tree orders separately from movement back to town."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import inland_cutters as inland
from cutter_cover_tests import line


def command(worker, tree=345):
    fingerprint = inland.cover.retreat_audit.fingerprint([worker])
    return f"next next.cmd gather n=1 a={tree} b=0 ids={fingerprint} first={worker} result=ok reason=none"


def note(worker, tree=345):
    return f"- next.print classic_lua cutters.inland worker={worker} tree={tree} foe=20 from=8,8 dest=25,25"


class Inland(unittest.TestCase):
    def test_match_clock_worker_and_tree(self):
        game = [line(20, command(9)), line(20, note(9))]
        self.assertEqual(list(inland.crews(game, 2, 20)), [(20, set(), {9: 345})])
        self.assertEqual(list(inland.crews(game, 1, 20)), [])
        for bad in ([game[0], line(20, note(9, 346))], [game[0], line(20, note(7))],
                    [game[0].replace("ok", "failed"), game[1]], game + game, game[::-1],
                    [game[0], line(21, note(9))], [game[0], game[1], game[1]]):
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                list(inland.crews(bad, 2, 40))

    def test_leftover_workers_can_go_home(self):
        group = []
        for i in (8, 12):
            group.extend([line(20, command(i)), line(20, note(i))])
        fp = inland.cover.retreat_audit.fingerprint([9])
        group += [line(20, f"next next.cmd move n=1 a=1 b=1 ids={fp} first=9 result=ok"),
                  line(20, "next next.print classic_lua cutters.evade home=1,1 ids=9 stock=2000 crew=20 want=10 n=1")]
        self.assertEqual(list(inland.crews(group, 2, 30)), [(20, {9}, {8: 345, 12: 345})])
        with self.assertRaises(ValueError):
            list(inland.crews(group + [line(20, command(9)), line(20, note(9))], 2, 30))

    def test_protected_trip_home_precedes_the_first_inland_order(self):
        home = line(100, "next next.print classic_lua cutters.evade ids=8,9")
        stop = command(8).replace("gather ", "stop ")
        early = line(100, stop)
        late = line(30100, stop)
        crew = (100, {8, 9}, {})
        orders = [[crew], [crew, (45000, set(), {1: 234})]]
        trial = [early, home, late]
        original = [early, home, line(200, stop), late]
        self.assertEqual(list(inland.home_stops(original, 2, 50000)), [(200, 8, 100)])
        self.assertEqual(inland.first_effect([original, trial], 2, 50000, orders), (100, 200))
        self.assertEqual(inland.first_effect([original, original], 2, 50000, orders), (45000, 45000))
        self.assertEqual(inland.first_effect([trial, trial], 2, 50000, [[crew], [crew]]), (None, None))
        with self.assertRaises(ValueError):
            inland.first_effect([original, trial], 2, 50000, [[crew], []])

    def test_land_deaths_use_the_whole_town(self):
        death = "next next.death unit=citizen d={} doing={} killer=1:archer:s id={}"
        rows = [line(10, death.format(16, "wood", 5)), line(11, death.format(17, "farm", 6).replace("citizen", "female_citizen")),
                line(12, death.format(-1, "gold", 7)), line(13, death.format(25, "iron", 8)),
                line(13, death.format(100, "wood", 9) + " x=-10000 y=-10000"),
                line(13, death.format(11, "wood", 10).replace("killer=1:", "killer=2:")),
                line(14, death.format(3, "wood", 11))]
        result = inland.casualties(rows, 2, 10, 14)
        self.assertEqual([result["town_lost_" + k] for k in
                          ("home", "away", "unknown", "wood", "farm", "gold", "iron", "other")],
                         [1, 2, 1, 1, 1, 1, 1, 0])

    def test_first_alarm_per_person_and_short_job_changes(self):
        moves = [(100, {7}, {10: 333, 20: 334}), (12100, set(), {10: 777}),
                 (100100, {22}, {}), (170000, {7}, {})]
        logs = [line(20, command(10, 123)), line(100, command(10, 333)), line(110, command(10, 333)),
                line(12100, command(10, 777)), line(20000, "- deposit unit=10 res=5 amount=5"),
                line(30100, command(20, 543)), line(31000, "- deposit unit=10 res=6 amount=15"),
                line(33000, "- deposit unit=7 res=3 amount=10"),
                line(150000, "next next.death unit=female_citizen id=20 killer=1:s07_renaissance_galleon:x"),
                line(160000, "next next.death unit=citizen id=7 x=-10000 y=-10000 killer=1:warship:n"),
                line(180100, "- deposit unit=10 res=3 amount=15")]
        result = inland.follow_crews(logs, 2, moves, 215000)
        self.assertEqual([result[f"observed_{k}_180"] for k in
                          ("people", "direct", "changed_30", "moved_again", "dead", "off_map", "naval",
                           "delivered", "repeated", "wood", "gold", "iron", "other")],
                         [3, 2, 1, 2, 1, 1, 1, 2, 1, 10, 5, 15, 0])

    def test_cutter_stopped_without_receiving_another_tree(self):
        def stop(uid):
            return command(uid, 0).replace("gather ", "stop ")

        moves = [(10, {6}, {1: 100, 2: 200, 3: 300, 4: 400, 5: 500})]
        logs = [line(10, stop(5)), line(10, command(5, 200))]
        logs.extend(line(10, command(i, i * 100)) for i in range(1, 6))
        logs += [line(10, stop(1)), line(20, stop(1)), line(21, stop(2)), line(21, command(2, 300)),
                 line(22, command(3, 700)), line(25, stop(4).replace("ok", "failed")),
                 line(26, stop(4).replace("n=1", "n=2")), line(27, stop(4).replace("ids=", "ids=bad")),
                 line(28, stop(6)), line(30010, stop(4))]
        result = inland.follow_crews(logs, 2, moves, 215000)
        self.assertEqual([result[f"observed_{k}_180"] for k in ("stopped_30", "changed_30", "interrupted_30")],
                         [2, 2, 3])

    def test_naval_loss_requires_an_enemy_ship(self):
        moves = [(11, {2, 3}, {})]
        logs = [line(14, "next next.death unit=citizen id=2 killer=1:inf08_musketeer:n"),
                line(15, "next next.death unit=citizen id=3 killer=2:s07_renaissance_galleon:n")]
        result = inland.follow_crews(logs, 2, moves, 190000)
        self.assertEqual(result["observed_dead_180"], 2)
        self.assertEqual(result["observed_naval_180"], 0)

    def test_carried_wood_is_only_a_first_delivery(self):
        logs = [line(t, f"- deposit unit={w} res={r} amount=15")
                for t, w, r in [(5, 1, 3), (7, 1, 3), (8, 1, 2), (9, 2, 3), (10, 3, 3), (11, 2, 3), (12, 1, 3)]]
        self.assertEqual(inland.deliveries(logs, 2, 7, 11, {1, 2}),
                         dict(delivered=2, repeated=1, second_ms=4))


if __name__ == "__main__":
    unittest.main()
