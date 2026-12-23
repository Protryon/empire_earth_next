"""Tests for Classic duel extensions and losses attributed to the opponent."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from rematch_breakdown import continuation, records, result


def loss(unit, owner=2, built=1, seat=1, ms=20):
    return (f"EE-AI {ms} p{seat} cp building.lost unit={unit} id=98 built={built} last_owner={owner}"
            " | f=0 w=0 s=0 g=0 i=0")


class Attribution(unittest.TestCase):
    def test_last_hit_and_interval(self):
        rows = [loss("b_wall_a"), loss("b_gate_b", owner=-1), loss("b_hospital", built=0),
                loss("b_hospital"), loss("b_hospital", seat=2, owner=1), loss("b_hospital", ms=21)]
        self.assertEqual(records(rows, 1, 20),
                         {("wall_or_gate", 1, True): 1, ("wall_or_gate", 1, False): 1,
                          ("b_hospital", 1, True): 1, ("b_hospital", 0, True): 1})
        self.assertEqual(records(rows, 2, 20), {("b_hospital", 1, True): 1})

    def test_unknown_state(self):
        with self.assertRaises(ValueError):
            records([loss("b_temple", built=2)], 1, 100)

    def test_outcomes(self):
        report = dict(players=[{}, {}], outcome="game-end", winners=[2], exit_code=0, no_human_defeat_hits=0)
        self.assertEqual(result(report, 1), "loss")
        self.assertEqual(result(report, 2), "win")
        self.assertEqual(result(dict(report, outcome="time-cap", winners=[]), 1), "cap")
        for change in (dict(exit_code=1), dict(no_human_defeat_hits=1), dict(outcome="time-cap"),
                       dict(players=[{}]), dict(winners=[]), dict(winners=[1, 2])):
            with self.assertRaises(ValueError):
                result(dict(report, **change), 2)


class Extension(unittest.TestCase):
    def test_requires_unchanged_duel_and_prefix(self):
        first = dict(seconds=90, candidate_seat=2, common={"army.lua": "a"}, seeds=[10])
        more = dict(first, seconds=150)
        self.assertEqual(continuation(first, [1, 2], more, [1, 2, 3], 150), 1)
        for changes in (dict(candidate_seat=1), dict(seeds=[11]), dict(common={"army.lua": "b"}),
                        dict(seconds=151), dict(seconds=90), dict(civ="different")):
            with self.assertRaises(ValueError):
                continuation(first, [1, 2], dict(more, **changes), [1, 2, 3], 150)
        for ticks in ([1, 3, 4], [1, 2], []):
            with self.assertRaises(ValueError):
                continuation(first, [1, 2], more, ticks, 150)


if __name__ == "__main__":
    unittest.main()
