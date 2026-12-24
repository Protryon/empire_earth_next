"""Idle production and local staffing need independent observations."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_depletion as study

BASE = dict(epoch=3, size=0, queued=0, ms=15, stock=(100, 50, 30, 0, 100),
            rate=(10, 20, 30, 0, 15), goal=(100, 0, 0, 300, 200), share=1000, threat=40, strength=0)
TROOP = dict(free=1, production=1, cash=1, requests=3, cost=(55, 0, 0, 0, 55), budget=0)


def mine(ms):
    return (f"EE-AI {ms} p1 next next.print classic_lua supply.mines kind=iron want=12 assigned=7 "
            "limit=6 from=20,20 omitted=0 sites=20:20,40:0:recent/41:20,41:6:full/49:40,41:1:open | f=3")


class Depletion(unittest.TestCase):
    def test_queues_and_spending_during_the_step(self):
        line = ("EE-AI 15 p1 next next.print classic_lua forces.jobs land=0 waiting=2 other=1 later=0 "
                "heads=55:4027:other | f=45 w=50 s=30 g=0 i=100")
        choices = [TROOP | {"requests": 0, "budget": 1}]
        samples = [(BASE | {"queued": 3}, choices)]
        data = study.fronts(samples, study.jobs([line], 1, 15))
        row, = study.survey(data, [])
        self.assertEqual((row["state"], row["land_state"], row["land_alt"]), ("training", "no_request", 1))
        self.assertEqual(row["after"], "45/50/30/0/100")
        no_cash = [(BASE, [TROOP | {"cash": 0}])]
        empty = line.replace("waiting=2 other=1", "waiting=0 other=0").replace("55:4027:other", "-")
        row, = study.survey(study.fronts(no_cash, study.jobs([empty], 1, 15)), [])
        self.assertEqual(row["short"], "food")
        for bad in (line.replace("other=1", "other=0"), line.replace("15 p1", "16 p1"),
                    line.replace("later=0", "later=1"), line.replace(":other", ":land")):
            with self.assertRaises(ValueError):
                list(study.fronts(samples, study.jobs([bad], 1, 16)))

    def test_buckets(self):
        for state, change, values in (("no_producer", dict(free=0), {}), ("no_stock", dict(cash=0), {}),
                                      ("no_request", dict(requests=0), {}), ("permitted", dict(budget=1), {}),
                                      ("reserve", {}, {}), ("held", {}, dict(share=700)),
                                      ("training", {}, dict(queued=1))):
            self.assertEqual(state, study.classify(BASE | values, [TROOP | change]))
        choices = [TROOP | dict(free=0), TROOP | dict(requests=0, budget=1)]
        self.assertEqual(study.classify(BASE, choices), "other_class")
        a, = study.survey([(BASE, choices)], [])
        self.assertEqual((a["alternative"], a["alt_threat"], a["workers"]), (1, 1, None))

    def test_match_only_recent_observations(self):
        jobs = list(study.iron_jobs([mine(10), mine(50_000)], 1))
        self.assertEqual(len(jobs), 2)
        self.assertEqual((jobs[0]["sites"], jobs[0]["workers"], jobs[0]["danger_mines"]), (1, 0, 1))
        observations = [(BASE | dict(ms=t), [TROOP]) for t in (9, 10, 45_010, 45_011, 300_000)]
        rows = list(study.survey(observations, jobs))
        self.assertEqual([s["site_ms"] for s in rows], [None, 10, 10, None, None])
        first, second = study.summaries(rows)
        self.assertEqual((first["samples"], first["known"], first["reserve"], first["unsafe"]), (4, 2, 4, 2))
        self.assertEqual((first["vacant"], first["vacant_all"]), (2, 0))
        self.assertEqual((second["begin"], second["known"], second["bare"]), (5, 0, 1))

    def test_shortfall_and_bad_order(self):
        u = TROOP | dict(cost=(70, 0, 0, 130, 115), cash=0)
        r, = study.survey([(BASE, [u])], [])
        self.assertEqual(r["short"], "gold/iron")
        with self.assertRaises(ValueError):
            list(study.survey([(BASE, [u])]*2, []))
        with self.assertRaises(ValueError):
            list(study.iron_jobs([mine(20), mine(10)], 1))


if __name__ == "__main__":
    unittest.main()
