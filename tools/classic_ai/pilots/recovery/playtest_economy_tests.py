"""Regress playtest clocks and distinguish raid orders from area alarms."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import playtest_economy as e


def sample(t, money="0/0/0/0/0", lost="0/0/0", citizens=12):
    return t, dict(got=money, gather="6/0/0/0/2", lost=lost, citizens=citizens, boats=2, army=4, towers=3)


def notice(ms, text):
    return f"EE-AI {ms} p2 - next.print classic_lua {text}"


def move(ms):
    return [f"EE-AI {ms} p2 next next.members move ids=648ce0c5 units=11,13",
            f"EE-AI {ms} p2 next next.cmd move n=2 a=10 b=10 ids=648ce0c5 first=11 result=ok"]


class Economy(unittest.TestCase):
    def test_no_divergence_preserves_window_columns(self):
        totals = e.economy([sample(56), sample(30000)], 56, 30000)
        first = dict(seed=1, seat=2, offset=0, policy="defend")
        row = first | totals | dict(deposited=1, selected=0)
        wanted = first | dict(order_ms=10, minutes=5) | totals
        self.assertEqual(e.window_header(row), list(wanted))

    def test_sample_boundaries_and_boats(self):
        series = [sample(56, "45/0/0/0/0", "1/0/0"), sample(30000,"0/15/0/0/0"),
                  sample(60028, "0/0/0/0/30", "1/2/3")]
        self.assertEqual(list(e.intervals(series, [0,1])), [(56,60028)])
        row = e.economy(series,56,60028)
        self.assertEqual((row["total"], row["food"], row["mean_iron"], row["workers"], row["boats"]),
                         (45,0,2.0,10,2))
        self.assertEqual((row["citizens_lost"], row["army_lost"], row["buildings_lost"]), (1,2,3))

    def test_missing_samples_and_bad_roles_fail(self):
        series = [sample(56), sample(60028)]
        with self.assertRaises(ValueError):
            e.economy(series,56,60028)
        with self.assertRaises(ValueError):
            e.economy([sample(56),sample(30000,citizens=1)],56,30000)
        for edges in ([0,2], [1,0], [0,0], [10]):
            with self.assertRaises(ValueError):
                list(e.intervals(series,edges))

    def test_repeats_do_not_increase_the_number_of_distinct_workers(self):
        lines = [notice(100,"militia run citizens=2 soldiers=0 raiders=6"), *move(100),
                 notice(100,"militia.evacuate at=5,6 workers=2 soldiers=0 raiders=6"),
                 notice(5100,"militia run citizens=2 soldiers=0 raiders=6"), *move(5100),
                 notice(6100,"militia.hold at=5,6 workers=9 soldiers=1 raiders=8 alarm=1")]
        row = e.moves(lines,2)
        self.assertEqual((row["selected"],row["retreats"],row["distinct"],row["repeated"],row["same"]),
                         (4,2,2,2,2))
        self.assertEqual(e.moves(lines,1)["selected"],0)

    def test_movement_after_a_zone_is_separate_from_the_initial_hit(self):
        lines = [notice(100,"militia run citizens=0 soldiers=0 raiders=6"), *move(200),
                 notice(200,"flee n=2 zones=1"), *move(300),
                 notice(300,"tower.recall gather=2 build=0 other=0")]
        row = e.moves(lines,2)
        self.assertEqual((row["retreats"],row["zone"],row["tower"]), (0,2,2))

    def test_unidentified_groups_and_unpaired_games_are_rejected(self):
        lines = [notice(100,"militia run citizens=2 soldiers=0 raiders=6"), move(100)[1]]
        with self.assertRaises(ValueError):
            e.moves(lines,2)
        with self.assertRaises(ValueError):
            e.matched([], [{}])


if __name__ == "__main__":
    unittest.main()
