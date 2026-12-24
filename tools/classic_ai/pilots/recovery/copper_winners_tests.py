"""Checks for score snapshots and changes of winner, including censored games."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_winners as model


def game(n, seat, offset, policy, outcome, stamp):
    return dict(seed=n, seat=seat, offset=offset, policy=policy, outcome=outcome,
                result=outcome, stamp=stamp, end_ms=9_000_017, double=int(outcome == "cap"))


def sample(r, value, minute=90):
    return dict(seed=r["seed"], seat=r["seat"], offset=r["offset"], policy=r["policy"],
                minute=minute, at=minute*60_000+17, **dict.fromkeys(model.SIGNALS, value))


class Metrics(unittest.TestCase):
    def test_spending_starting_food_does_not_erase_idle_wood(self):
        first = {"stock_"+r:100 for r in model.RESOURCES}
        self.assertEqual(model.unused(first, dict(first, stock_food=0, stock_wood=175)), 75)

    def test_recent_flow_can_disagree_with_lifetime_lead(self):
        now = dict(deposited=400, enemy_deposited=200, deposit_net_advantage=160, military_exchange=-40,
                   deposited_gold=50, deposited_iron=30, enemy_deposited_gold=60, enemy_deposited_iron=10)
        past = dict(now, deposited=350, enemy_deposited=100, deposited_iron=15)
        a, b = (dict.fromkeys(model.SAMPLE_FIELDS, i) for i in (2, 5))
        values = model.indicators(a, b, 100, 10, now, past)
        self.assertEqual(values, dict(deliveries=200, net=160, net_used=70, metal=10,
                                     recent=-50, recent_metal=15, exchange=-40, epoch=-3,
                                     workers=-3, army=-3, strength=-3))

    def test_ties_and_map_weights(self):
        group = ([dict(seed=1, outcome="loss", army=10)]*4
                 + [dict(seed=2, outcome="win", army=10), dict(seed=3, outcome="win", army=0),
                    dict(seed=3, outcome="draw", army=1), dict(seed=3, outcome="cap", army=-1)])
        x = model.evaluate(group, "army")
        self.assertEqual((x["maps"], x["resolved"], x["unknown"], x["ties"]), (3, 6, 2, 1))
        self.assertEqual((x["game_pct"], x["map_pct"], x["low"], x["high"]), (25, 50, 25, 75))
        self.assertIsNone(model.evaluate([], "army")["map_pct"])

    def test_mirrored_controls_and_unreached_draws_count_once(self):
        a = game(21, 1, 0, "home", "win", "same")
        b = game(21, 2, 0, "home", "loss", "same")
        c = game(21, 2, 5, "home", "loss", "same")
        games = model.indexed([a, b, c])
        points = {(k, 90): sample(r, 4 if r["seat"] == 1 else -4) for k,r in games.items()}
        self.assertEqual(len(list(model.signals(games, points, 90))), 1)
        points[model.key(c), 90]["net"] = 1
        with self.assertRaises(ValueError):
            list(model.signals(games, points, 90))

    def test_changed_result_requires_two_known_winners_and_live_checkpoint(self):
        games = model.indexed([game(42, 1, 0, "home", "loss", "a"),
                               game(42, 1, 0, "paymine", "win", "b"),
                               game(42, 1, 1, "home", "cap", "c"),
                               game(42, 1, 1, "paymine", "win", "d")])
        points = {(k,90):sample(r, -8 if r["policy"]=="home" else -2) for k,r in games.items()}
        result, = model.reversals(games, points, 90)
        self.assertEqual((result["army"], result["outcome"]), (6, "win"))
        self.assertEqual(list(model.reversals(games, points, 120)), [])
        points[(42,1,0,"home"),90]["at"] -= 1
        with self.assertRaises(ValueError):
            list(model.reversals(games, points, 90))

    def test_later_runs_cover_all_double_timeouts(self):
        rows = [game(10, s, i, arm, "cap", f"{s}{i}{arm}")
                for s in model.PLAYERS for i in model.confirm.OFFSETS for arm in model.POLICIES]
        points = [sample(r, 3, m) for r in rows for m in model.MINUTES]
        later = [dict(seed=r["seed"], seat=r["seat"], offset=r["offset"], policy=r["policy"],
                      final_result="loss", final_ms=12_000_000, verified_events=10, verified_ticks=15)
                 for r in rows]
        for tails in (later[:-1], later+[later[0]], [dict(later[0], verified_ticks=0)]+later[1:]):
            with self.assertRaises(ValueError):
                model.combine([r.copy() for r in rows], points, tails, [10])
        with self.assertRaises(ValueError):
            model.combine([r.copy() for r in rows], points[:-1], later, [10])
        done, _ = model.combine(rows, points, later, [10])
        self.assertTrue(all(item["outcome"] == "loss" for item in done.values()))


if __name__ == "__main__":
    unittest.main()
