"""Check the bow comparisons before committing simulator time."""
from dataclasses import replace
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bow_conversion as b


class BowTests(unittest.TestCase):
    def test_each_choice_has_both_seats_and_the_same_site_request(self):
        for middle, size in [(False, 54), (True, 60)]:
            cases = list(b.cases([2261], "classic", middle))
            self.assertEqual(len({v.encounter() for v in cases}), size)
            for trial in cases:
                self.assertEqual(trial, b.s.Battle.read(trial.record()))
                self.assertEqual((trial.order, trial.response), ("classic", "classic"))
                self.assertIn(replace(trial, seat=3-trial.seat), cases)
                self.assertTrue(all((x, y) in trial.footprint for _, _, x, y in trial.slots()))

    def test_switches_only_the_selected_line(self):
        keep, upgrade, recruit = list(b.formations(2273, 4, "long"))[:3]
        self.assertEqual(keep.attack, upgrade.attack)
        self.assertEqual(keep.footprint, recruit.footprint)
        self.assertEqual(upgrade.defense, (b.s.PIKE,) * 4 + (b.s.COMPOSITE,) * 4)
        self.assertEqual(recruit.defense, keep.defense + (b.s.BOW,) * 2)
        choices = b.rosters(4, True)
        self.assertEqual(choices["keep"], upgrade.defense)
        self.assertEqual(choices["pike"], (b.s.PIKEMAN,) * 4 + (b.s.COMPOSITE,) * 4)
        self.assertEqual(choices["both"], keep.attack)

    def test_two_line_cost_comparison_repeats_both_controls(self):
        cases = list(b.cases([2273], middle=True, reinforce=True))
        self.assertEqual(len(cases), 36)
        keep, both, four = cases[:3]
        self.assertEqual(four.defense, keep.defense + (b.s.COMPOSITE,) * 4)
        self.assertEqual(both.footprint, four.footprint)
        self.assertEqual(keep.footprint, four.footprint)
        self.assertEqual(keep.attack, both.defense)
        with self.assertRaisesRegex(ValueError, "Middle Ages"):
            b.rosters(4, False, True)

    def test_defender_perspective_and_incomplete_pairs(self):
        pair = list(b.formations(2261, 2, "charge"))[:2]
        row = dict(site="0,10", attacking="a", defending="b", defense=260, guards_lost=1,
                   guards_cost=60, own_cost=100, military_net=-40, outcome="lost")
        records = [(battle, row) for battle in pair]
        a, c = b.measured(pair, records)
        self.assertEqual((a["win"], a["loss"], a["exchange"], a["lost_value"]), (1, 0, 40, 60))
        self.assertEqual(c["choice"], "upgrade")
        with self.assertRaisesRegex(ValueError, "incomplete"):
            list(b.measured(pair, records[:1]))
        with self.assertRaisesRegex(ValueError, "unexpected"):
            list(b.measured(pair, records + records[:1]))
        with self.assertRaisesRegex(ValueError, "terrain"):
            list(b.measured(pair, records[:1] + [(pair[1], dict(row, site="0,30"))]))


if __name__ == "__main__":
    unittest.main()
