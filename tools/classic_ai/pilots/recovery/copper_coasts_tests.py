"""Check the records carried forward from an unselected coast screen."""
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_coasts as coast


def pair(seed, fired=False):
    base = dict(seed=str(seed), seat=str(1+seed%4//2), offset="0", roll_ms="", order_ms="",
                result="cap", end_ms="4500021", sample_ms="4500000", food_60="7000", fish_45="220")
    if fired:
        base["berth_ms"] = "1345000"
    return (dict(base, policy="home"),
            dict(base, policy="passage", order_ms=base.get("berth_ms", ""), fish_45="400" if fired else "220"))


class Coasts(unittest.TestCase):
    def test_late_departure_has_its_own_delay(self):
        event = dict(since=10, berth_ms=181000, back_ms=195010)
        coast.check_clock("late", event)
        coast.check_clock("late", {})
        for arm, data in [("passage", event), ("late", dict(event, berth_ms=180000)),
                          ("late", dict(event, back_ms=195009)), ("late", dict(event, berth_ms=195010))]:
            with self.assertRaises(ValueError):
                coast.check_clock(arm, data)
        a, b = pair(1400, True)
        b["policy"] = "late"
        self.assertEqual(list(coast.screen([a, b], "late")), [a, b])
        with self.assertRaises(ValueError):
            list(coast.screen([a, b]))

    def test_keep_inactive_games_and_both_sides(self):
        inactive, active = pair(1289), pair(1290, True)
        self.assertEqual(list(coast.screen([*active, *inactive])), [*inactive, *active])

    def test_opposite_seats_are_required_for_both_policies(self):
        initial = [*pair(1289), *pair(1290, True)]
        other = [dict(r, seat=str(3-int(r["seat"]))) for r in initial]
        self.assertEqual(list(coast.screen(other, opposite=True)), other)
        with self.assertRaises(ValueError):
            list(coast.screen(other))
        for i in range(len(initial)):
            with self.assertRaises(ValueError):
                list(coast.screen([*other[:i], initial[i], *other[i+1:]], opposite=True))

    def test_reject_partial_and_misidentified_maps(self):
        a, b = pair(1290, True)
        for bad in ([], [a], [a, b, b], [a, dict(b, seat="1")], [a, dict(b, offset="10")],
                    [a, dict(b, order_ms="")], [a, dict(b, sample_ms="44")],
                    [dict(a, order_ms="1345000"), b]):
            with self.assertRaises(ValueError):
                list(coast.screen(bad))
        a, b = pair(1289)
        with self.assertRaises(ValueError):
            list(coast.screen([a, dict(b, fish_45="240")]))

    def test_long_game_must_match_the_same_short_run(self):
        g = SimpleNamespace(seed=1290, offset=0, seconds=9000, path=Path("long/rngpassage00/1290"))
        with patch.object(coast.audit.extension_rows, "check_prefix", return_value=({}, 22, 80)) as verify:
            self.assertEqual(coast.opening_check(g, Path("short")), {"screen_ticks": 22, "screen_events": 80})
            verify.assert_called_once_with(Path("short/rngpassage00/1290"), g.path)
            g.offset = 5
            with self.assertRaises(ValueError):
                coast.opening_check(g, Path("short"))
            g.offset, g.seconds = 0, 4500
            with self.assertRaises(ValueError):
                coast.opening_check(g, Path("short"))


if __name__ == "__main__":
    unittest.main()
