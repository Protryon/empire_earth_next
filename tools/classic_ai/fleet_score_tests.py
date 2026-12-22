"""Regression checks for seat-swapped naval comparisons."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import fleet_score


def game(engine, end, repeat=0, epoch=10):
    return dict(map="Small Islands", size="Small", seed=17, engine=engine, repeat=repeat,
                report=dict(setup=dict(epoch=epoch), game_ms=end))


class FleetScoreTests(unittest.TestCase):
    def test_pair_by_engine_order_and_use_earlier_end(self):
        a, b = "classic_lua,classic_alt", "classic_alt,classic_lua"
        controls = [game(a, 250), game(b, 220), game(a, 250, 1), game(b, 220, 1)]
        trials = [game(b, 280), game(a, 230)]
        pairs = list(fleet_score.matched(controls, trials))
        self.assertEqual([(c["repeat"], seat, end) for c, _, seat, end in pairs],
                         [(0, 2, 220), (0, 3, 230)])

    def test_require_same_positions_and_lobby(self):
        engine = "classic_lua,classic_alt"
        with self.assertRaises(ValueError):
            list(fleet_score.matched([game(engine, 250)], []))
        with self.assertRaises(ValueError):
            list(fleet_score.matched([game(engine, 250)], [game(engine, 250, epoch=9)]))


if __name__ == "__main__":
    unittest.main()
