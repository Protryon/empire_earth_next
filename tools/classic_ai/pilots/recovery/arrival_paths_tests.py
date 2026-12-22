import sys
from pathlib import Path
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arrival_paths as ap
import arrival_routes as routes


def birth(worker=3, *, source="created", at=100):
    return (f"EE-AI 500 p1 next next.print classic_lua arrival.entry id={worker} source={source} t={at} "
            "at=3,4 home=8,4 near=64 close=1 soldiers=0 recent=0")


def death(ms, worker, xy="x=6 y=8"):
    return f"EE-AI {ms} p1 next next.death unit=citizen id={worker} {xy}"


def get(lines, end=60100):
    return list(ap.paths(iter(lines), 1, 0, end))


def sample(ms, *, foes=0, towers=0, army=0, action="idle", target="-", at="3,4"):
    return (f"EE-AI {ms} p1 next next.print classic_lua arrival.path id=3 at={at} army={army} "
            f"foes={foes} towers={towers} doing={action} job={target} inside=0")


class ArrivalRoutes(unittest.TestCase):
    queue = "EE-AI 10 p1 next next.print classic_lua arrival.queue id=16 at=3,5 mid=4,6 queue=0 foes=0 army=4"

    def test_gather_before_foe_tracks_orders_and_actions_separately(self):
        lines = [birth(), sample(500), "EE-AI 510 p1 next next.cmd gather first=3 a=100 b=0 n=1 result=ok",
                 sample(5500, action="gather", target="tree_03_oak:16,4"),
                 "EE-AI 10500 p1 next next.cmd move first=3 a=1 b=1 n=1 result=ok", sample(10500, foes=1)]
        (_, r), = routes.locations(lines, 1, 0, 12000)
        self.assertTrue(r["clear_then_foe_before_hit"] and r["gather_before_foe"])
        self.assertTrue(r["tree_prior_sample"] and r["far_tree_prior_sample"])
        lines.insert(-2, "EE-AI 7000 p1 next next.cmd move first=3 a=1 b=1 n=1 result=ok")
        (_, r), = routes.locations(lines, 1, 0, 12000)
        self.assertTrue(r["gathering_prior_sample"])
        self.assertFalse(r["gather_before_foe"])

    def test_exclude_exposed_starts_and_damage_on_the_first_sighting(self):
        for lines in ([birth(), sample(500, foes=1), sample(5500), sample(10500, foes=1)],
                      [birth(), sample(500), sample(5500, foes=1),
                       "EE-AI 5500 p2 combat hit source=21 victim=3 owner=1 x=3 y=4 hp=4"]):
            (_, r), = routes.locations(lines, 1, 0, 12000)
            self.assertFalse(r["clear_then_foe_before_hit"])

    def test_coverage_and_first_job_only_until_delivery(self):
        lines = [self.queue, birth(), sample(500), sample(5500, foes=2, army=1),
                 sample(10500, foes=1, action="gather", target="tree_03_oak:13,18"),
                 "EE-AI 10600 p2 combat hit source=21 victim=3 owner=1 x=3 y=4 hp=4",
                 "EE-AI 13500 p1 - deposit unit=3 amount=7", sample(15500, foes=1)]
        (outcome, r), = routes.locations(iter(lines), 1, 0, 60100)
        self.assertEqual((outcome, r["samples"], r["quiet_queue"]), ("delivered", 3, True))
        self.assertTrue(r["clear_then_uncovered_before_hit"])
        self.assertTrue(r["first_tree"] and r["far_job"])

    def test_only_credit_a_unique_purchase_and_a_live_threat(self):
        for queues in ([self.queue], [self.queue, self.queue], [self.queue.replace("queue=0", "queue=1")]):
            events = [*queues, birth(), sample(500, foes=1, towers=1), sample(5500, foes=0)]
            (_, r), = routes.locations(events, 1, 0, 60100)
            self.assertEqual(r["quiet_to_exposed"], queues == [self.queue])
            self.assertFalse(r["ever_uncovered"])

    def test_new_risk_observed_after_first_hit(self):
        lines = [birth(), sample(500), "EE-AI 600 p2 combat hit source=21 victim=3 owner=1 x=3 y=4 hp=4",
                 sample(5500, foes=1), death(5600, 3)]
        (outcome, r), = routes.locations(lines, 1, 0, 60100)
        self.assertEqual(outcome, "lost")
        self.assertTrue(r["clear_then_uncovered"])
        self.assertFalse(r["clear_then_uncovered_before_hit"])

    def test_mismatched_observation(self):
        with self.assertRaisesRegex(ValueError, "initial position"):
            list(routes.locations([birth(), sample(500, at="3,5")], 1, 0, 60100))


class BeforeDelivery(unittest.TestCase):
    def test_full_match_through_the_common_sample(self):
        lines = ["EE-AI 90 p1 - deposit unit=1 amount=15",
                 "EE-AI 100 p1 - deposit unit=2 amount=0",
                 "EE-AI 120 p2 - deposit unit=2 amount=15",
                 death(125, 1) + " killer=2:spear:s", death(130, 2) + " killer=2:spear:s",
                 death(150, 3, "x=-10000 y=-10000") + " killer=2:spear:s",
                 "EE-AI 165 p1 next next.death unit=boat id=4", death(180, 5), death(190, 6)]
        totals = dict(lost_land=4, land_off_map=1, land_combat_deaths=2, deposited=15)
        score = dict(seat="1", last_sample_ms="180", **totals)
        self.assertEqual(ap.before_delivery(lines, score),
                         dict(**totals, without_delivery=2, combat_without_delivery=1))
        for key in totals:
            with self.assertRaisesRegex(ValueError, key):
                ap.before_delivery(lines, score | {key: -1})

    def test_saved_workers_use_only_prior_loads_and_do_not_share_future_income(self):
        source = ["EE-AI 90 p1 - deposit unit=1 amount=15",
                  "EE-AI 95 p1 - deposit unit=2 amount=0",
                  "EE-AI 96 p2 - deposit unit=2 amount=15",
                  "EE-AI 100 p1 - deposit unit=3 amount=15",
                  "EE-AI 101 p1 - deposit unit=2 amount=15"]
        prior = ap.delivered_by(source, 1, 100)
        self.assertEqual(prior, {1, 3})
        deaths = [death(120, 1), death(125, 2) + " killer=2:spear:s", death(130, 3)]
        score = dict(seat=1, last_sample_ms=130, deposited=0, lost_land=3, land_off_map=0, land_combat_deaths=1)
        paid = ["EE-AI 110 p1 - deposit unit=2 amount=10", *deaths]
        self.assertEqual(ap.before_delivery(paid, score | {"deposited": 10}, prior=prior)["without_delivery"], 0)
        result = ap.before_delivery(deaths, score, prior=prior)
        self.assertEqual((result["without_delivery"], result["combat_without_delivery"]), (1, 1))

    def test_repeated_worker_id(self):
        for event in (death(10, 1), "EE-AI 15 p1 - deposit unit=1 amount=15"):
            with self.assertRaisesRegex(ValueError, "death"):
                ap.before_delivery([death(5, 1), event], dict(seat=1, last_sample_ms=20))


class ArrivalPaths(unittest.TestCase):
    def test_group_moves_before_observation_and_recalls_after_gather(self):
        r, = get([
            "EE-AI 12 p1 next next.cmd gather first=3 a=100 b=0 n=1 result=ok",
            "EE-AI 120 p2 combat hit source=21 victim=3 owner=1 x=3 y=4 hp=4",
            "EE-AI 130 p1 next next.print classic_lua militia run citizens=3",
            "EE-AI 130 p1 next next.members move ids=78d1abc8 units=1,3,5",
            "EE-AI 130 p1 next next.cmd move n=3 first=1 a=7 b=8 ids=78d1abc8 result=ok",
            birth(), birth(5, source="free"),
            "EE-AI 530 p1 next next.cmd gather first=3 a=400 b=0 n=1 result=ok",
            "EE-AI 1530 p1 next next.cmd move first=3 a=7 b=8 n=1 result=ok",
            "EE-AI 1530 p1 next next.print classic_lua flee n=1",
            "EE-AI 2000 p1 - deposit unit=3 amount=0",
            "EE-AI 2010 p2 - deposit unit=3 amount=12",
            death(60100, 3),
        ])
        self.assertEqual((r["withdrawals"], r["outcome"], r["free"]), (2, "lost", False))
        for k in ("hit_before_order", "hit_5s", "withdrew_first", "quick_recall", "minute_death",
                  "exposed", "close", "unguarded", "near_death"):
            self.assertTrue(r[k], k)

    def test_survival_censoring_and_garrisons(self):
        rows = get([
            birth(), birth(source="free"), birth(4), birth(5, at=200), birth(6),
            "EE-AI 600 p1 - deposit unit=3 amount=9",
            "EE-AI 601 p1 - deposit unit=3 amount=14",
            "EE-AI 604 p2 combat hit source=21 victim=3 owner=1 x=3 y=4 hp=4",
            death(720, 3), death(727, 4, "x=-10000 y=-10000"), death(901, 5),
            "EE-AI 60101 p1 - deposit unit=6 amount=14", death(60102, 6),
        ])
        self.assertFalse(rows[0]["hit_20s"])
        r = ap.summarize(rows)
        self.assertEqual([r[k] for k in ("created", "free", "delivered", "off_map", "lost", "pending")], [4, 1, 1, 1, 1, 1])
        self.assertEqual((r["full_minute"], r["minute_deaths"], r["median_first_ms"]), (3, 1, 500))

    def test_died_before_observation(self):
        r, = get([death(110, 3), "EE-AI 500 p1 next next.print classic_lua arrival.gone id=3 source=created t=100"])
        self.assertEqual((r["no_order"], r["at"], r["outcome"]), (True, None, "lost"))
        self.assertFalse(r["near_death"])

    def test_reject_unidentified_recalls(self):
        with self.assertRaisesRegex(ValueError, "roster"):
            get([birth(), "EE-AI 520 p1 next next.cmd move n=2 first=3 a=7 b=8 result=ok",
                 "EE-AI 520 p1 next next.print classic_lua flee n=2"])

    def test_invalid_events(self):
        for case in ([birth(), birth()], [birth(source="free")], [birth(at=501)],
                     [birth(), death(601, 3), "EE-AI 602 p1 - deposit unit=3 amount=9"]):
            with self.assertRaises(ValueError):
                get(case)


if __name__ == "__main__":
    unittest.main()
