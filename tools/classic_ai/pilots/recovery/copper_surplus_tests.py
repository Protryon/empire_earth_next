from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_surplus as surplus
from copper_loss_value_tests import case


def report():
    return dict(deposited="35", enemy_deposited="17", deposited_food="24",
                worker_cost="50", enemy_worker_cost="0", military_cost="0",
                enemy_military_cost=str(surplus.value.list_prices()["inf03_maceman"]),
                military_exchange=surplus.value.list_prices()["inf03_maceman"],
                deposit_net_advantage=18-50+surplus.value.list_prices()["inf03_maceman"])


def trace():
    return ["EE-AI 50 p2 - deposit t=50 res=2 amount=24 carried=19",
            "EE-AI 60 p1 next next.death unit=inf03_maceman",
            "EE-AI 60 p2 cp unit.death unit=pathpoint",
            "EE-AI 100 p2 - deposit t=100 res=4 amount=11",
            "EE-GAME 100 p2 sample epoch=3",
            "EE-AI 100 p2 - deposit t=100 res=2 amount=21",
            "EE-AI 100 p2 cp unit.death unit=citizen",
            "EE-AI 100 p1 - deposit t=100 res=2 amount=17",
            "EE-GAME 100 p1 sample epoch=3",
            "EE-AI 101 p2 cp unit.death unit=citizen"]


def scored(seed=1, lead=50, **overrides):
    r = case(seed, lead, 3, 1)
    for side in surplus.value.SIDES:
        for gate in surplus.GATES:
            for kind in ("delivered", *surplus.KINDS):
                r[f"{side}_{gate}_{kind}"] = 0
    r.update(overrides)
    return r


class SurplusTests(unittest.TestCase):
    def test_live_credit_and_list_food_component_through_the_correct_clock(self):
        events = surplus.records(trace(), report(), 2, 100)
        self.assertEqual(events["own"], [(50, "delivered", 24), (100, "worker", 50)])
        self.assertEqual(events["enemy"], [(60, "military", 30), (100, "delivered", 17)])
        self.assertEqual(surplus.food_prices()["boat"], 0)

    def test_reject_missing_sample_or_inconsistent_prices_or_credits(self):
        for k in report():
            with self.subTest(field=k), self.assertRaises(ValueError):
                surplus.records(trace(), report() | {k: -1}, 2, 100)
        with self.assertRaises(ValueError):
            surplus.records(trace()[:-2], report(), 2, 100)

    def test_require_both_towns_at_the_previous_sample(self):
        def game(rich, cash, events):
            samples = [dict(ms=i*10+10, rich=r, cash=c)
                       for i, (r, c) in enumerate(zip(rich, cash, strict=True))]
            return dict(own=(None, None, samples), events=dict(own=events))
        left = game([1, 1, 1], [1, 1, 1], [(2, "worker", 50), (10, "worker", 50),
                                           (20, "worker", 50), (30, "delivered", 100)])
        right = game([0, 1, 1], [1, 0, 1], [(31, "military", 15)])
        a, b = surplus.eligible(left, right, "own")
        self.assertEqual(a, {"flow_delivered": 100})
        self.assertEqual(b, {"flow_military": 15, "stock_military": 15})
        right["own"][2][0]["ms"] += 1
        with self.assertRaises(ValueError):
            list(surplus.eligible(left, right, "own"))

    def test_income_without_plots_still_requires_age_and_matching_rates(self):
        def game(price, deficit, cash):
            samples = [dict(ms=10, age=1, staffed=0, food_5=price*20, stock=price*10),
                       dict(ms=20, age=2, staffed=7, food_5=price*15-deficit, stock=price*5),
                       dict(ms=30, age=3, staffed=0, food_5=price*15, stock=price*cash)]
            surplus.value.food.supply(samples, price)
            return dict(own=(None, None, samples),
                        events=dict(own=[(19, "worker", 50), (21, "delivered", 20), (32, "military", 30)]))
        a, b = game(40, 0, 6), game(50, 1, 4)
        self.assertEqual(list(surplus.eligible(a, b, "own")), [{}, {}])
        self.assertEqual(list(surplus.eligible(a, b, "own", income_only=True)), [{"flow_military": 30}]*2)
        c = game(50, 0, 5)
        self.assertEqual(list(surplus.eligible(a, c, "own", income_only=True)),
                         [{"flow_delivered": 20, "stock_delivered": 20,
                           "flow_military": 30, "stock_military": 30}]*2)

    def test_both_players_deliveries_and_all_loss_types(self):
        r = scored(own_flow_worker=50, own_flow_military=20, own_flow_support=-15,
                   enemy_flow_worker=100, enemy_flow_delivered=40, own_flow_delivered=80,
                   own_stock_delivered=25)
        self.assertEqual(dict(surplus.reprice(r)), dict(normal=50, victims=150, flow_half=7.5,
                                                        flow_free=-35, stock_half=37.5, stock_free=25))

    def test_summarize_balanced_maps_and_omissions(self):
        games = [scored(i, x, own_flow_delivered=10) for i, x in enumerate((-15, 5, 100), start=1)]
        prices = {r["method"]: r for r in surplus.summaries(games)}
        self.assertEqual(prices["normal"]["median_map"], 5)
        r = prices["flow_free"]
        self.assertEqual((r["mean"], r["median_map"], r["low"], r["high"], r["above"]), (20, -5, -15, 42.5, 1))
        with self.assertRaises(ValueError):
            list(surplus.summaries([*games, games[-1]]))


if __name__ == "__main__":
    unittest.main()
