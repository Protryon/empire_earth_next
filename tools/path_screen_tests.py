"""Offline checks for fleet events, order denominators and search profiling."""
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import path_orders
import path_screen as screen


def pair(a, b, domain="sea", goal="1"):
    return {i: [*pos, goal, "15", "12", domain, "1", "119", "2"]
            for i, pos in enumerate([a, b], 1)}


class ScreeningTests(unittest.TestCase):
    def test_reversal_toward_neighbor_requires_same_goal(self):
        for domain in ("sea", "space"):
            frames = [(0, pair((2, 0), (3, 0), domain)), (875, pair((0, 0), (3, 0), domain))]
            for goal, expected in [("1", 1), ("2", 0)]:
                counts, _ = screen.fleets(frames + [(1750, pair((1, 0), (3, 0), domain, goal))])
                for key in ("reverse", "inward", "converge"):
                    self.assertEqual(counts[domain][key], expected)

    def test_large_fleet_sweep_keeps_crossings_and_boundary_pairs_in_order(self):
        start = {i: (i*10, 0) for i in range(30)}
        end = dict(start)
        end[0] = (21, 0)
        end[3] = (22, 0)
        previous = {i: (None, p) for i, p in start.items()}
        self.assertEqual(list(screen.candidates(list(start), previous, end)),
                         [(0, 1), (0, 2), (0, 3), (2, 3)])

    def test_split_requires_prior_contact_and_five_seconds(self):
        frame = pair((1, 0), (9, 0))
        rows = [(1000, frame), (5999, frame), (6000, frame), (7000, frame)]
        self.assertFalse(screen.fleets(rows)[1])
        start = pair((1, 0), (4, 0))
        stats, events = screen.fleets([(0, start)] + rows)
        self.assertEqual(stats["sea"]["split_close_goals"], 1)
        start[2][3] = frame[2][3] = "24"
        wide, _ = screen.fleets([(0, start)] + rows)
        self.assertEqual(wide["sea"]["split"], 1)
        self.assertEqual(wide["sea"]["split_close_goals"], 0)
        self.assertEqual([(r["ms"], r["event"]) for r in events], [(6000, "split")])

    def test_crossing_excludes_parallel_and_endpoint_contact(self):
        self.assertTrue(screen.crosses((0, 0), (2, 2), (2, 0), (0, 2)))
        self.assertFalse(screen.crosses((0, 0), (1, 1), (0, 1), (1, 1)))
        self.assertFalse(screen.crosses((0, 0), (1, 0), (0, 1), (1, 1)))

    def test_synchronized_crossing_is_distinct_from_passing_later(self):
        end = (2, 0)
        for start, close in [((1, -1), 1), ((1, -3), 0)]:
            frames = [(0, pair((0, 0), start)), (875, pair(end, (1, 1)))]
            stats, events = screen.fleets(frames)
            self.assertEqual(stats["sea"]["cross"], 1)
            self.assertEqual(stats["sea"]["close_cross"], close)
            self.assertEqual(events[0]["estimated_gap"] < .25, bool(close))
        self.assertEqual(screen.closest_gap((1, 2), (2, 2), (1, 4), (2, 4)), 2)

    def test_close_traffic_counts_moving_pairs_once_and_excludes_stationary_units(self):
        frames = [(0, pair((-2, 0), (0, -2))), (875, pair((2, 0), (0, 2))),
                  (1750, pair((1, 0), (0, 1))), (2625, pair((1, 0), (0, 0)))]
        stats = screen.fleets(frames)[0]["sea"]
        self.assertEqual(stats["near_pairs"], 2)
        self.assertEqual(screen.steering_rates(stats)["close_cross_per_1000_pairs"], 500)

    def test_idle_hotspots_keep_games_separate(self):
        row = dict(map="Continental", seed=1, domain="land", unit=3, kind=20, start_ms=50,
                   status="ended", next_activity="Idle", passable=0, remaining=4)
        result = screen.hotspots([row, dict(row, seed=2), dict(row, remaining=8, start_ms=55),
                                  dict(row, next_activity="Attack")])
        self.assertEqual([r["idle"] for r in result], [2, 1])
        self.assertEqual(result[0]["start_ms"], 55)

    def test_replans_exclude_continuations_and_new_targets(self):
        with tempfile.TemporaryDirectory() as folder:
            trace = Path(folder) / "run.search"
            trace.write_text("""0,3,1,1,2,3,4,5,9,5000,0
500,3,1,0,2,3,4,5,7,2000,0
800,3,1,1,2,3,4,5,6,3000,0
1200,3,1,1,2,3,4,6,5,9000,0
""")
            stats = screen.profile(trace, 1000)
            self.assertEqual(stats["resumed_steps"], 7)
            self.assertEqual(stats["late_resumed_steps"], 0)
            self.assertEqual(stats["busiest_late_route"], (3, 2, 3, 4, 6))
            self.assertEqual(stats["busiest_late_route_steps"], 5)
            self.assertEqual(stats["repeat_2s"], 1)
            self.assertEqual(stats["steps"], 27)
            self.assertEqual(stats["late_steps"], 5)
            self.assertEqual(stats["p95_us"], 9)

    def test_stress_cutoff_uses_game_time_and_completion_uses_dispatch_time(self):
        with tempfile.TemporaryDirectory() as folder:
            trace = Path(folder) / "sea252.csv"
            trace.with_suffix(".units").write_text("0,1,2,3,5000\n0,2,2,4,5000\norder,15000\n")
            trace.with_suffix(".search").touch()
            trace.write_text("@,410000\n1,4,3,5,10,3,sea,1,119,1\n2,4,4,6,10,4,sea,1,119,1\n")
            short = path_orders.measure(trace, 2, (10, 3))
            self.assertIsNone(short["arrived_by_420s"])
            self.assertIsNone(short["completion_s"])
            with trace.open("a") as stream:
                stream.write("@,420000\n1,10,3,5,10,3,sea,1,119,1\n2,7,4,6,10,4,sea,1,119,1\n")
                stream.write("@,421000\n2,10,4,6,10,4,sea,1,119,1\n")
            result = path_orders.measure(trace, 2, (10, 3))
            self.assertEqual((result["arrived_by_420s"], result["arrived"], result["completion_s"]), (1, 2, 406))

    def test_large_orders_flag_off_map_and_duplicate_assignments(self):
        with tempfile.TemporaryDirectory() as folder:
            trace = Path(folder) / "sea252.csv"
            trace.with_suffix(".units").write_text("0,1,2,3,5000\n0,2,2,4,5000\norder,0\n")
            (trace.parent / "grid-119.units").write_text("0,0,1,0\n")
            trace.write_text("@,100\n1,2,3,5,-0.5,0,sea,1,119,1\n2,2,4,6,-0.1,0,sea,1,119,1\n")
            trace.with_suffix(".search").touch()
            row = path_orders.measure(trace, 2, (0, 0))
            self.assertEqual((row["off_map"], row["duplicate_tiles"]), (2, 1))

    def test_unassigned_unit_still_counts_against_order(self):
        with tempfile.TemporaryDirectory() as folder:
            trace = Path(folder) / "orders.csv"
            trace.with_suffix(".units").write_text("""0,1,2,3,5000
0,2,2,4,5000
order,0
""")
            trace.write_text("""@,100
1,2,3,5,7,8,land,1,20,1
@,900
1,7,8,ended,0,0,5000,0,0
""")
            trace.with_suffix(".search").touch()
            result = path_orders.measure(trace, 2, (7, 8))
            self.assertEqual(result["assigned"], 1)
            self.assertEqual(result["completion_pct"], 50)


if __name__ == "__main__":
    unittest.main()
