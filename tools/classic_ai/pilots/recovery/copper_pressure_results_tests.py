from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_pressure_results as result


def game(policy, offset=0):
    return dict(seed=1, seat=1, policy=policy, offset=offset, draws="", roll_ms=100,
                first_ms=150, order_ms=150 if policy != "home" else "", end_ms=250, sample_ms=240)


def window_rows(cols):
    row = {key:0 for key in cols.split()}
    for side in ("", "enemy_"):
        row.update({side+k:0 for k in ("first_sample", "last_sample", "last_ms", "samples", "covered_ms")})
    row.update(minutes=2, start_ms=150, stop_ms=250, span_ms=100, target="", request_ms="",
               paid_ms="", wait_ms="", censored="")
    return [game(policy) | row for policy in ("home", "rearm")]


class Reports(unittest.TestCase):
    def test_average_over_maps_even_if_one_has_more_interventions(self):
        r = result.brief({(1, 1, 0):30, (1, 1, 5):70, (2, 2, 0):-10})
        self.assertEqual((r["maps"], r["mean"], r["map_low"]), (2, 20, -10))
        self.assertEqual((r["median_pair"], r["median_map"]), (30, 20))
        self.assertIsNone(result.brief({(1, 1, 5):20})["map_low"])

    def test_opening_can_move_only_after_the_first_repair(self):
        control = game("home")
        trial = game("foreman") | dict(roll_ms=99, first_ms=50, order_ms=60)
        self.assertEqual(len(result.pairs_from([control, trial], "home", "foreman")), 1)
        for change in ({"draws":"4"}, {"order_ms":100}, {"first_ms":61}, {"offset":1}):
            with self.assertRaises(ValueError):
                result.pairs_from([control, trial | change], "home", "foreman")

    def test_match_both_army_clocks_and_all_rows(self):
        cases = result.pairs_from([game("home"), game("rearm")], "home", "rearm")
        a, b = window_rows(result.AFTER), window_rows(result.FORCES)
        self.assertEqual(len(list(result.windows(cases, a, b, [2]))), 2)
        for broken in (b[:1], b+b, [b[0], b[1] | dict(enemy_last_ms=212)],
                       [b[0], b[1] | dict(start_ms=151)]):
            with self.assertRaises(ValueError):
                list(result.windows(cases, a, broken, [2]))


if __name__ == "__main__":
    unittest.main()
