"""Cover checks must join the correct victims and distinguish early losses from later collapses."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_casualties as victims


def death(ms, worker=7, killer=2, x=3, y=2, own=0):
    return (f"EE-AI {ms} p1 next next.death unit=citizen x={x} y={y} d=4 epoch=2 "
            f"killer={killer}:spear:s kd=1 doing=iron now=move hit=100 own={own} tower=5 id={worker} | f=0")


def losses(*times):
    return list(victims.deaths([death(t) for t in times], 1, 2_000_000))


def move(ms, x):
    return dict(ms=ms, a=x, b=10, withdrawal="militia", action="move")


def recalls(*orders):
    data = dict(ms=50_000, worker=2, now="move", before_contact=orders[0], before_death=orders[-1])
    return dict(evacuations=[], casualties=[data], histories={2: dict(orders=list(orders))})


class Casualties(unittest.TestCase):
    def test_no_victims_still_produces_all_order_windows(self):
        counts = victims.retreat_counts({"evacuations": []}, 0, 100)
        self.assertEqual(counts["lost"], 0)
        self.assertFalse(any(counts.values()))
        with self.assertRaisesRegex(ValueError, "missing evacuation roster"):
            victims.retreat_counts({"evacuations": [dict(ms=50, result="ok")]}, 0, 100)

    def test_two_minute_peak_counts_ties_only_once(self):
        lines = [death(0, killer=0), death(1, x=-10000, y=-10000), death(5).replace("p1", "p2"),
                 death(10), death(10, 6, own=1), death(120009), death(120010), death(120011), death(130000)]
        events = list(victims.deaths(lines, 1, 120011))
        data = victims.count(events)
        self.assertEqual((data["dead"], data["peak_dead"], data["peak_ms"], data["peak_uncovered"]), (5, 3, 10, 2))
        self.assertEqual(data["mining"], 5)
        self.assertIsNone(victims.count([])["peak_ms"])
        with self.assertRaises(ValueError):
            losses(100, 99)

    def test_windows_start_at_decision(self):
        a, b = victims.compare(losses(1, 9, 10, 120010, 600009, 600010), losses(1, 9, 600011), 10)
        self.assertEqual((a["prior"], a["first_two"], a["early_dead"], a["later_dead"]), (2, 1, 3, 1))
        self.assertEqual((b["early_dead"], b["later_dead"]), (0, 1))
        with self.assertRaises(ValueError):
            list(victims.compare(losses(9), losses(8), 10))
        a, _ = victims.compare(losses(60), [], 10, 60)
        self.assertEqual((a["early_dead"], a["later_dead"]), (0, 1))

    def test_compare_requested_tiles_and_require_successive_withdrawals(self):
        a, b, c = move(2000, 3), move(14000, 24), move(26000, 3)
        def trace(*orders):
            return victims.retreat_counts(recalls(*orders), 10000, 50001)
        data = trace(a, b, c)
        self.assertEqual((data["militia_contact"], data["redirect"], data["long_change"], data["turnback"]), (1, 1, 1, 1))
        self.assertEqual(trace(a, dict(b, a=3))["repeat"], 1)
        self.assertEqual(trace(a, dict(b, ms=14001))["redirect"], 0)
        self.assertEqual(trace(a, dict(ms=20000, action="gather"), c)["repeat"], 0)
        self.assertEqual(trace(a, dict(b, a=15))["long_change"], 0)

    def test_unknown_militia_group_or_unmatched_final_order_invalidates_counts(self):
        data = recalls(move(60, 1))
        data["evacuations"] = [dict(ms=50, result="ok", identified=False)]
        with self.assertRaises(ValueError):
            victims.retreat_counts(data, 0, 50001)
        data["evacuations"] = []
        data["histories"][2]["orders"] = []
        with self.assertRaises(ValueError):
            victims.retreat_counts(data, 0, 50001)


if __name__ == "__main__":
    unittest.main()
