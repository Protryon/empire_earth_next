"""Retrospective farm risk must be tied to a known unfinished job."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_plot_risk as risk


def death(sent=100, at=200, site=18, x=51, y=80):
    return dict(ms=at, contact_ms=at-1, worker=at, killer="knight", before_recall=None,
                before_contact=dict(action="repair", ms=sent, a=site), site_before_recall=None,
                site=dict(id=site, unit="b_farm", x=x, y=y, lost_ms=at+60000, built_at_loss=0))


class RiskTests(unittest.TestCase):
    def test_unknown_completed_and_late_targets(self):
        lost = death()
        for site in (None, {}, dict(id=18), lost["site"] | {"unit": "b_tower"},
                     lost["site"] | {"built_at_loss": 1}, lost["site"] | {"lost_ms": 150}):
            self.assertEqual(list(risk.losses([lost | {"site": site}], 10)), [])
        self.assertEqual(list(risk.losses([lost], 101)), [])
        self.assertEqual(list(risk.losses([lost | {"killer": None}], 0)), [])
        self.assertEqual(list(risk.losses([death(at=120101)], 0)), [])

    def test_uses_job_before_recall_and_requires_new_order_after_loss(self):
        a = death()
        a.update(before_recall=a["before_contact"], site_before_recall=a["site"],
                 before_contact={"action": "move"}, site=None)
        rows = list(risk.losses([a, death(150, 300), death(301, 500, 19, 55, 84), death(600, 800)], 100))
        self.assertEqual([(r["repeat"], r["same"]) for r in rows], [(0, 0), (0, 0), (1, 0), (1, 1)])
        with self.assertRaises(ValueError):
            list(risk.losses([a | {"site_before_recall": a["site_before_recall"] | {"id": 99}}], 100))

    def test_bounds_on_new_assignments(self):
        for sent, x, y, expected in ((200, 51, 80, 0), (201, 55, 84, 1), (201, 56, 83, 0),
                                     (120200, 51, 80, 1), (120201, 51, 80, 0)):
            rows = list(risk.losses([death(), death(sent, sent+200, 19, x, y)], 0))
            self.assertEqual(rows[1]["repeat"], expected)

    def test_rank_by_repeats_then_losses_then_map_number(self):
        rows = [dict(seed=s, repeats=r, linked=n) for s, r, n in
                [(4, 0, 1), (3, 0, 1), (2, 0, 5), (1, 1, 2), (4, 0, 1)]]
        self.assertEqual(risk.rank(rows), [1, 2, 4, 3])


if __name__ == "__main__":
    unittest.main()
