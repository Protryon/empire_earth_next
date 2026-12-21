"""Compare the recorded plan with worker activity without carrying stale field counts forward."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import supply


def sample(ms):
    return (f"EE-GAME {ms} p2 sample epoch=3 citizens=96 boats=2 army=3 gather=6/77/0/6/5 "
            "stock=8/2384/84/9/12 got=35/139/0/3/0")


def decision(ms, body):
    return f"EE-AI {ms} p2 next next.print classic_lua {body} | f=8 w=2384"


class SupplyTests(unittest.TestCase):
    def test_vacancy_decision_is_separate_from_the_end_of_step_census(self):
        line = "supply.plots vacant=2 partial=1 omitted=3 sites=27:56,29:enemy/29:57,31:recent/31:50,27:free"
        lines = [decision(49000, line), sample(60000), decision(62000, line),
                 decision(62000, line).replace("p2 ", "p1 "), decision(62001, line)]
        events = list(supply.records(lines, 2, 60000, 62000))
        rows = list(supply.plots(events))
        self.assertEqual([r["status"] for r in rows], ["enemy", "recent", "free"])
        self.assertEqual(rows[0], dict(ms=62000, plot=27, x=56, y=29, status="enemy", vacant=2,
                                       partial=1, omitted=3))
        self.assertEqual(list(supply.timeline(events)), list(supply.timeline(events[:1])))

    def test_old_log(self):
        rows = list(supply.timeline(supply.records([
            sample(4800004), "EE-GAME 4800004 p2 fields granaries=4 built=9 staffed=4 unfinished=5",
            decision(4802329, "demand wanted=6/15/0/6/0 of=97 vacant=0"), sample(4830004)
        ], 2)))
        self.assertEqual(len(rows), 2)
        first, second = rows
        self.assertEqual([first[k] for k in ("sample_ms", "demand_ms", "gather_wood", "want_wood",
                                             "unallocated", "vacant", "unfinished")],
                         [4800004, 4802329, 77, 15, 70, 0, 5])
        self.assertNotIn("check_free", first)
        self.assertNotIn("vacant", second)
        self.assertNotIn("built", second)

    def test_cutoff_and_player_apply_to_observations_inside_the_same_period(self):
        obs = decision(60100, "supply.fields staffed=4 free=1 recent=2 enemy=3 unfinished=5 open=1 hit=0 unsafe=4 spare=70")
        lines = [sample(60001), obs, obs.replace("p2", "p1").replace("free=1", "free=2"),
                 decision(60101, "demand wanted=6/15/0/6/0 of=97 vacant=1")]
        row, = supply.timeline(supply.records(lines, 2, 60001, 60100))
        self.assertEqual((row["check_ms"], row["check_free"], row["check_unsafe"]), (60100, 1, 4))
        self.assertNotIn("vacant", row)
        self.assertFalse(set(row) - set(supply.TIMELINE))

    def test_pressure_uses_live_land_workforce_and_keeps_observation_counts(self):
        first, = supply.timeline(supply.records([sample(30000)], 2))
        short = dict(first, stock_food=49, stock_wood=300, gather_wood=20, gather_food=10,
                     gather_gold=0, gather_iron=0, stock_gold=200, stock_iron=199)
        observed = dict(short, built=9, staffed=4, unfinished=5, unallocated=70, gather_food=5)
        rows = [short, observed, dict(short, epoch=1), dict(short, epoch=14), dict(short, citizens=2),
                dict(short, stock_food=150), dict(short, gather_food=11), dict(short, stock_wood=299)]
        self.assertEqual(supply.pressure(rows), dict(
            supply_samples=5, food_under_50=4, no_food_jobs=0, gold_gap=0, iron_gap=5, wood_heavy=2,
            four_to_one=1, wood_heavy_fields=1, empty_fields=1, waiting_fields=1, wood_heavy_plans=1, spare_ten=1))
        for key in ("empty_fields", "waiting_fields", "spare_ten"):
            self.assertIsNone(supply.pressure([short])[key])

    def test_warning_may_coexist_with_current_miners(self):
        header = "supply.mines kind=gold want=12 assigned=4 limit=6 from=79,69 sites="
        lines = [decision(60000, header), decision(90000, header + "222:76,64:1:warning/223:59,46:6:full")]
        first, second = supply.mines(supply.records(lines, 2))
        self.assertEqual(first, dict(ms=90000, kind="gold", patch=222, x=76, y=64, workers=1,
                                     limit=6, status="warning", origin="79,69", wanted=12, assigned=4, omitted=0))
        self.assertEqual((second["patch"], second["status"]), (223, "full"))

    def test_truncated_site_list_and_granary_gate(self):
        lines = [sample(60000), decision(60010, "demand wanted=6/15/0/6/0 of=97 vacant=0 granary=unfinished"),
                 decision(60100, "supply.mines kind=iron want=0 assigned=6 limit=6 from=52,27 omitted=3 sites=301:61,28:5:open")]
        row, = supply.timeline(supply.records(lines, 2))
        self.assertEqual(row["granary"], "unfinished")
        patch, = supply.mines(supply.records(lines, 2))
        self.assertEqual((patch["patch"], patch["omitted"], patch["wanted"], patch["assigned"]), (301, 3, 0, 6))


if __name__ == "__main__":
    unittest.main()
