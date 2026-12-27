"""A lost miner and the next worker on the same site must be different observations."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import mine_casualties as audit


def event(t, body, seat=1):
    return f"EE-AI {t} p{seat} {body} | f=32 w=60 s=40 g=10 i=11"


def job(t, worker=8, site=132, result="ok", n=1):
    return event(t, f"next next.cmd gather n={n} a={site} first={worker} result={result}")


def death(t, worker=7, killer=2, xy="x=50 y=35"):
    return event(t, f"next next.death unit=citizen {xy} id={worker} doing=iron now=move "
                 f"killer={killer}:pike:s d=22 own=0 guard=21:swordsman:77 tower=16 hit=857 epoch=2")


def sample(t=1000):
    return f"EE-GAME {t} p1 sample epoch=2 army=18 citizens=50 boats=9"


def pay(t, worker=8, res=6):
    return event(t, f"- deposit unit={worker} cls=32 res={res} amount=15")


class SiteOrders(unittest.TestCase):
    def setUp(self):
        self.prefix = [sample(), job(1100, 7), pay(1400, 7), death(2500)]

    def follow(self, suffix):
        lines = self.prefix + suffix
        losses = list(audit.history(lines, 1))
        return list(audit.replacements(lines, 1, losses))

    def test_death_keeps_prior_sample_and_order(self):
        lines = self.prefix + [job(3000), job(4100, site=175, result="failed"), job(5100, site=25, n=3),
                               pay(5900, res=5), death(7700, worker=8)]
        a, b = audit.history(lines, 1)
        self.assertEqual((a["iron"], a["workers"], a["army"]), (15, 41, 18))
        self.assertEqual((b["site"], b["order_age_ms"], b["loss_to_order_ms"]), (132, 4700, 500))
        self.assertEqual((b["iron"], b["gold"]), (0, 15))

    def test_job_at_first_hit_precedes_later_assignments(self):
        self.prefix[-1:-1] = [job(1643, 7, 33), job(1900, 7, 44), pay(2000, 7)]
        dead, = audit.history(self.prefix, 1)
        self.assertEqual((dead["site"], dead["iron"]), (132, 15))
        back, = self.follow([job(2600, site=44), job(3000), pay(5000)])
        self.assertEqual((back["site"], back["delivered"]), (132, 15))

    def test_end_job_at_next_distinct_site(self):
        row, = self.follow([job(3000), job(4000), pay(5000), pay(5100, res=5),
                            job(7000, site=135), pay(7500), death(9000, 8)])
        self.assertEqual((row["first_ms"], row["delivered"]), (2000, 15))
        self.assertEqual((row["reason"], row["duration"]), ("other job", 4000))

    def test_new_and_renewed_orders(self):
        self.prefix.insert(2, job(1200))
        a, b = self.follow([job(4000), job(4500, 9), death(5000, 8), sample(650000)])
        self.assertEqual((a["renewal"], a["reason"]), (1, "killed"))
        self.assertEqual((b["renewal"], b["reason"]), (0, "window"))

    def test_observation_end_is_not_a_failure(self):
        row, = self.follow([job(3000), sample(3800)])
        self.assertEqual((row["reason"], row["duration"]), ("cutoff", 800))

    def test_transfer_requires_a_matching_replay_site(self):
        moves = self.follow([job(3000), job(5000, site=8)])
        deaths = list(audit.history(self.prefix, 1))
        start = "next next.print classic_lua job.start "
        stop = "next next.print classic_lua mineral.end "
        ledger = [event(1100, start + "worker=7 site=132 kind=iron"),
                  event(4500, stop + "worker=8 site=132 crew=8 target=4 doing=gather"),
                  event(5000, start + "worker=8 site=8 kind=wood")]
        row, = audit.verify_ledger(ledger, 1, deaths, moves)
        self.assertEqual((row["next_kind"], row["release_ms"], row["stored_wood"]), ("wood", 500, "60"))
        for lines in (ledger[1:], ledger[:-1], ledger + [event(6000, start + "worker=8 site=132 kind=wood")]):
            with self.assertRaises(ValueError):
                list(audit.verify_ledger(lines, 1, deaths, moves))

    def test_exclusions_and_time_limits(self):
        self.assertEqual([], list(audit.history([sample(), death(1100, killer=1),
                                                death(1200, xy="x=-10000 y=-10000")], 1)))
        self.assertEqual([], self.follow([job(602501)]))
        row, = self.follow([job(602500), pay(1202500)])
        self.assertEqual((row["reason"], row["delivered"]), ("window", 0))
        with self.assertRaises(ValueError):
            list(audit.history([sample(), death(40000)], 1))
        with self.assertRaises(ValueError):
            list(audit.replacements([], 1, list(audit.history(self.prefix, 1))))


if __name__ == "__main__":
    unittest.main()
