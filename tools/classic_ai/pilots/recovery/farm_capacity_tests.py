"""Check granary capacity at the initial decision and the actual payment and deliveries later."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import farm_capacity as farm


class FarmCapacity(unittest.TestCase):
    request = "EE-AI 20 p1 next next.print classic_lua granary.more spare=10 | w=150"
    planned = "EE-AI 25 p1 next next.print classic_lua granary.site x=3 y=4 plots=7 | w=150"
    ordered = "EE-AI 25 p1 next next.cmd build n=1 a=52 b=42 result=ok | w=44"
    start = "EE-AI 25 p1 next next.print classic_lua build.start b_granary | w=44"
    planted = "EE-GAME 28 p1 granary x=3 y=4 planted=6"
    load = "EE-AI 120 p1 - deposit unit=55 store=42 res=2 amount=15"
    game = [request, planned, ordered, start, planted, load]

    def test_wait_comparison_keeps_unchanged_games_at_the_original_request(self):
        def check(reports, order=None):
            # Stop before the first window so only the decision is checked.
            return list(farm.windows_for_pair(reports, 9, 1, 20, 10, 300, order,
                                              ("safePlots", "spacedPlots"), 0, ""))
        self.assertEqual(check([self.game, self.game]), [])
        self.assertEqual(check([self.game, []], 25), [])
        early = self.request.replace("20", "10")
        for reports, at in (([[], self.game], None), ([self.game, [early]], None),
                            ([self.game, self.game], 19)):
            with self.assertRaisesRegex(ValueError, "original demand"):
                check(reports, at)

    def test_anchor_is_first_extra_request_even_when_payment_is_delayed(self):
        later = self.request.replace("20", "120")
        self.assertEqual(farm.proposal([[later], self.game], 1), (20, 10))
        self.assertIsNone(farm.proposal([self.game, self.game], 1))
        self.assertIsNone(farm.proposal([[], self.game], 2))
        for pair in ((self.game, [later]), (self.game, []), ([], [self.request.replace("10", "9")])):
            with self.assertRaises(ValueError):
                farm.proposal(pair, 1)

    def test_count_only_positive_food_at_the_paid_id_and_record_actual_plots(self):
        unrelated = [self.load.replace("42", "41"), self.load.replace("res=2", "res=3"),
                     self.load.replace("p1", "p2"), self.load.replace("120", "200")]
        result = farm.summary(self.game + unrelated, 1, 20, 200)
        self.assertEqual((result["spent"], result["orders"], result["planted"]), (106, 1, 6))
        self.assertEqual((result["new_food"], result["food"], result["delivered"]), (15, 30, 45))
        self.assertEqual((result["used"], result["mature"], result["used_5m"]), (1, 0, 0))
        after = farm.summary(self.game, 1, 26, 200)
        self.assertEqual((after["orders"], after["first_paid_ms"], after["first_deposit_ms"]), (0, None, None))

    def test_first_load_can_reach_a_different_granary(self):
        second = [s.replace("25 ", "35 ").replace("28 ", "38 ").replace("x=3", "x=9").replace("b=42", "b=43")
                  for s in self.game[1:-1]]
        early = self.load.replace("120", "90").replace("42", "43")
        lines = self.game[:-1] + second + [early, self.load]
        result = farm.summary(lines, 1, 20, 200)
        self.assertEqual((result["first_paid_ms"], result["first_deposit_ms"]), (25, 90))
        self.assertEqual((result["orders"], result["used"], result["new_food"]), (2, 2, 30))
        self.assertIsNone(farm.summary(lines, 1, 20, 90)["first_deposit_ms"])

    def test_keep_paid_foundations_even_if_no_plots_or_short_followup(self):
        row, = farm.sites(self.game[:4], 1, 20, 28)
        self.assertIsNone(row["planted"])
        self.assertEqual(row["wood"], 106)
        full = farm.summary(self.game, 1, 20, 300025)
        self.assertEqual((full["mature"], full["used_5m"]), (1, 1))
        self.assertEqual(farm.summary(self.game, 1, 20, 300024)["mature"], 0)
        later = self.game[:-1] + [self.load.replace("120", "300025")]
        self.assertEqual(farm.summary(later, 1, 20, 300026)["used_5m"], 0)

    def test_a_refused_build_is_not_a_charge(self):
        refused = self.ordered.replace("result=ok", "result=refused").replace("n=1", "n=0")
        self.assertEqual(list(farm.sites([self.planned, refused], 1, 20, 200)), [])
        for body in ([self.planned, self.ordered], [self.ordered, self.start], self.game*2,
                     [self.planned, self.ordered.replace("w=44", "w=155"), self.start]):
            with self.assertRaises(ValueError):
                list(farm.sites(body, 1, 20, 200))

    def test_jobs_at_contact_and_local_numbers_at_death(self):
        hit = ("EE-AI 100 p1 next next.death unit=citizen x=10 y=10 killer=2:bow:s doing=wood now=move "
               "foes=10/1000 own=0 id=2 | f=30")
        lines = [hit.replace("id=2", "id=1").replace("100 p", "99 p"), hit,
                 hit.replace("x=10 y=10", "x=-10000 y=-10000"),
                 hit.replace("killer=2", "killer=0"), hit.replace("p1", "p2"),
                 hit.replace("100 p", "1800100 p").replace("id=2", "id=3").replace("wood", "farm")
                 .replace("own=0", "own=3").replace("10/", "9/"),
                 hit.replace("100 p", "1800101 p")]
        row = farm.deaths(lines, 1, 100, 1800100, 3)
        for key in ("prior", "wood", "farm", "raiders10", "late", "unguarded"):
            self.assertEqual(row["dead_" + key], 1, key)
        for invalid in (lines + [hit], lines[:2]):
            with self.assertRaises(ValueError):
                farm.deaths(invalid, 1, 100, 1800100, 3)

    def test_spending_requires_matching_complete_intervals(self):
        fields = "citizens=50/0/0/0/0 soldiers=0/45/0/0/25 buildings=0/100/0/0/0 techs=0/0/0/0/0 epochs=0/0/0/0/0"
        lines = [f"EE-AI {t} p1 cp spend {fields} | w=5" for t in (10, 30010, 60010)]
        result = farm.military_budget(lines, 1, 20, 60010)
        self.assertEqual((result["from_ms"], result["through_ms"]), (10, 30010))
        self.assertEqual((result["spent_soldiers"], result["army_wood"], result["spent_citizens"]), (70, 45, 50))
        for short in (lines[1:], lines[::2], lines[:1]):
            with self.assertRaises(ValueError):
                farm.military_budget(short, 1, 20, 60011)


if __name__ == "__main__":
    unittest.main()
