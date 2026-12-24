from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_loss_value as value


def case(seed, lead, more, enemy, offset=0):
    row = dict(seed=seed, seat=1, offset=offset, list_price=50, deposit_net_advantage=lead,
               own_price=40, enemy_price=48)
    for kind in (*value.SUPPLY, "both"):
        row["own_"+kind], row["enemy_"+kind] = more, enemy
    return row


class ValuationTests(unittest.TestCase):
    def test_symmetric_credit_matches_the_list_charge(self):
        self.assertEqual(value.corrected(case(2, 10, 5, 5))["rich"], 10)
        r = case(3, -90, 3, 1)
        r.update(own_both=1, own_later_rich=0)
        results = value.corrected(r)
        self.assertEqual((results["normal"], results["half"], results["rich"]), (-90, -40, 10))
        self.assertEqual((results["both"], results["later_rich"]), (-90, -140))
        self.assertEqual(value.corrected(case(1, 90, 1, 3))["rich"], -10)

    def test_aggregate_after_matching_draws(self):
        games = [case(1, -20, 3, 0), case(1, -80, 1, 0, 1),
                 case(2, 400, 1, 3), case(2, -200, 2, 3, 1),
                 case(3, 0, 4, 4), case(3, -30, 1, 1, 1)]
        rows = {r["method"]: r for r in value.summarize(games)}
        self.assertEqual(rows["normal"]["median_map"], -15)
        self.assertEqual((rows["rich"]["median_map"], rows["rich"]["map_flips"]), (25, 1))
        self.assertEqual((rows["rich"]["low"], rows["rich"]["high"]), (5, 37.5))
        for bad in (games[:-1], games+[games[1]], []):
            with self.assertRaises(ValueError):
                list(value.summarize(bad))

    def test_credit_is_charged_to_the_correct_player(self):
        def entry(own, enemy):
            def observations(deaths):
                stats = dict.fromkeys(value.SUPPLY, deaths)
                stats.update(deaths=deaths, price=50, seed=17, seat=2, offset=0, policy="trial", sample_ms=100)
                return stats, None, [dict(ms=1, rich=True)], [2]*deaths
            return dict(own=observations(own), enemy=observations(enemy), row=dict.fromkeys(value.food.SCORE, 0))
        a, b = entry(2, 4), entry(3, 6)
        data = value.contrast("check", (17, 2, 0, 100), {"base": a, "trial": b}, "base", "trial")
        self.assertEqual((data["own_rich"], data["enemy_rich"], value.corrected(data)["both"]), (1, 2, -50))


if __name__ == "__main__":
    unittest.main()
