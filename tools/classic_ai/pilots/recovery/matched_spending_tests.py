from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import matched_spending as ms


def payment(t, *, player=1, amount=50):
    costs = {kind: "0/0/0/0/0" for kind in ms.KINDS}
    costs.update(citizens=f"{amount}/0/0/0/0", soldiers="25/10/0/0/15")
    items = " ".join(f"{k}={v}" for k, v in costs.items())
    return f"EE-AI {t} p{player} cp spend {items} | f=500 w=100 s=20 g=0 i=0"


class Spending(unittest.TestCase):
    plans = ["EE-AI 1 p1 next next.print classic_lua labor.jobs patches=0 fields=0 hunt=0 wood=15 "
             "boats=0 spare=12 ceiling=243 land_target=27",
             "EE-AI 1 p1 next next.print classic_lua t=1 cit=14/27 gat=0/10/12 want=6/12 stock=5/60"]

    def test_deltas_by_class_and_resource(self):
        orders = ["EE-AI 36000 p1 next next.cmd train n=1 a=1074 b=1 first=1 result=ok | f=20"]
        t, r = ms.spending([*self.plans, payment(56), payment(60, player=2), payment(30836, amount=100),
                            *orders, payment(61616)], 1, 60000)
        self.assertEqual(t, [56, 30836])
        self.assertEqual((r["citizens"], r["soldiers"], r["total"]), (150, 100, 250))
        self.assertEqual([r[k] for k in ms.RESOURCES], [200, 20, 0, 0, 30])
        self.assertEqual((r["orders"], r["low_food"], r["spending_ms"], r["until_ms"]), (1, 1, 30836, 60000))

    def test_breakdown_preserves_all_the_margins(self):
        events = [*self.plans, payment(56), payment(60, player=2), payment(30836), payment(61616)]
        _, totals = ms.spending(events, 1, 60000)
        _, detail = ms.spending(events, 1, 60000, breakdown=True)
        self.assertEqual(totals, {k: detail[k] for k in totals})
        for k in ms.KINDS:
            self.assertEqual(sum(detail[k+"_"+r] for r in ms.RESOURCES), totals[k])
        for r in ms.RESOURCES:
            self.assertEqual(sum(detail[k+"_"+r] for k in ms.KINDS), totals[r])
        self.assertEqual((detail["soldiers_iron"], detail["techs_iron"]), (30, 0))

    def test_missing_or_corrupt_periods(self):
        for events in ([], [payment(30100)], [payment(56)], [payment(56), payment(56)],
                       [payment(56), payment(50000)], [payment(56), payment(31000).replace("boats=", "x=")]):
            with self.assertRaises(ValueError):
                ms.spending([*self.plans, *events], 1, 60000)

    def test_legacy_workforce_requires_targets_and_rejects_job_records(self):
        old = [self.plans[1], payment(56), payment(30836)]
        with self.assertRaisesRegex(ValueError, "worker target"):
            ms.spending(old, 1, 60000)
        with self.assertRaisesRegex(ValueError, "job reports"):
            ms.spending([self.plans[0], *old], 1, 60000, pre_jobs=True)
        with self.assertRaisesRegex(ValueError, "workforce trace"):
            ms.spending(old[1:], 1, 60000, pre_jobs=True)
        with self.assertRaisesRegex(ValueError, "spending trace"):
            ms.spending(old[:-1], 1, 60000, pre_jobs=True)
        other = self.plans[0].replace("p1 ", "p2 ")
        t, r = ms.spending([other, *old], 1, 60000, pre_jobs=True)
        self.assertEqual((t, r["total"]), ([56, 30836], 200))

    def test_legacy_status_applies_only_to_the_selected_side(self):
        pair = [(dict(seed=5, seat=1, policy=p, last_sample_ms=60000), []) for p in ("control", "other")]
        old = [self.plans[1], payment(56), payment(30836)]
        new = [self.plans[0], *old]
        for side, logs in (("control", [old, new]), ("trial", [new, old])):
            with patch.object(ms.granary_pairs, "compare", return_value=pair), \
                    patch.object(ms.game_log, "path_lines", side_effect=logs):
                rows = list(ms.compare(Path("a"), Path("b"), {}, "other", ["econ.lua"], pre_jobs=side))
                self.assertEqual([r["total"] for r in rows], [200, 200])
            with patch.object(ms.granary_pairs, "compare", return_value=pair), \
                    patch.object(ms.game_log, "path_lines", side_effect=logs[::-1]), self.assertRaises(ValueError):
                list(ms.compare(Path("a"), Path("b"), {}, "other", ["econ.lua"], pre_jobs=side))

    def test_same_number_of_reports_on_different_clocks(self):
        pair = [(dict(seed=5, seat=1, policy=p, last_sample_ms=60000), []) for p in ("control", "other")]
        logs = [[*self.plans, payment(56), payment(t)] for t in (30736, 30836)]
        with patch.object(ms.granary_pairs, "compare", return_value=pair), \
                patch.object(ms.game_log, "path_lines", side_effect=logs), \
                self.assertRaisesRegex(ValueError, "spending periods"):
            list(ms.compare(Path("old"), Path("new"), {}, "other", ["econ.lua"]))


if __name__ == "__main__":
    unittest.main()
