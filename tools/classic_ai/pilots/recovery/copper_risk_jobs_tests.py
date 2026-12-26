"""Exercise the clock boundaries in the worker dispatch audit."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_risk_jobs as jobs


def victim(action="gather", **values):
    command = dict(ms=120000, action=action, a=91, b=92)
    return dict(worker=1, d=25, x=20, y=30, ms=330000, own=0, tower=-1, contact_ms=300000,
                before_contact=command, before_recall=None) | values


def read(v, *entries):
    return jobs.classify(v, list(entries), {91: ("gold", 10, 30)})


class ExposedJobs(unittest.TestCase):
    def test_known_resource_damage_and_distant_death_can_differ(self):
        row = read(victim(), (90000, 2, 10, 24))
        self.assertEqual((row["band"], row["mine"], row["at_mine"], row["near_mine"], row["near_loss"]),
                         ("far", 1, 0, 1, 0))
        self.assertEqual(read(victim(), (90000, 2, 20, 36))["near_loss"], 1)

    def test_ignore_own_worker_simultaneous_future_and_expired_hits(self):
        row = read(victim("repair", d=24), (89999, 91, 20, 30), (90000, 1, 20, 30),
                   (120000, 91, 20, 30), (121000, 91, 20, 30))
        self.assertEqual((row["band"], row["attacked"], row["near_loss"]), ("edge", 0, 0))

    def test_match_original_worksite_behind_recalls(self):
        first = dict(ms=120000, action="build", a=91, b=92)
        recall = dict(ms=200000, action="move", a=5, b=7, withdrawal="militia")
        v = victim(d=12, before_contact=recall, before_recall=first)
        row = read(v, (119999, 92, 30, 50))
        self.assertEqual((row["band"], row["action"], row["attacked"]), ("town", "build", 1))
        self.assertEqual(read(v, (119999, 91, 30, 50))["attacked"], 0)
        self.assertEqual(read(victim("repair"), (119999, 91, 30, 50))["attacked"], 1)
        self.assertEqual(read(victim("repair", contact_ms=300001), (119999, 91, 30, 50))["recent"], 0)

    def test_skip_other_players_and_preserve_denominator(self):
        hits = [f"EE-AI {t} p{p} combat hit source=40 victim=91 owner={o} x=20 y=30"
                for t, p, o in [(1,2,1),(2,0,1),(3,1,2),(4,2,2),(5,2,1)]]
        self.assertEqual(jobs.attacks(hits, 1, 4), [(1,91,20,30)])
        rows = [read(victim(before_contact=None)), read(victim("attack")), read(victim("repair"))]
        s = jobs.summarize(rows)
        self.assertEqual((s["lost"], s["other"], s["fight"], s["repair"], s["uncovered"]), (3,2,1,1,3))
        with self.assertRaises(ValueError):
            jobs.attacks(hits[::-1], 1, 5)
        with self.assertRaises(ValueError):
            read(victim(contact_ms=120000))


if __name__ == "__main__":
    unittest.main()
