from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import town_economy as town


def census(step):
    return (f"EE-GAME {step * 30000} p1 sample epoch=2 citizens=25 boats=4 army=17 towers=2 "
            f"stock=100/0/0/0/0 got={step}/0/0/0/2 gather=0/0/0/0/{step} lost=1/2/3 strength=64")


def trace(step, msg):
    return f"EE-AI {step * 30000} p1 {msg} | f=100"


def load(step, resource=2, worker=35, bonus="0.000", cls="cls=800", store=3):
    return trace(step, f"- deposit unit={worker} {cls} res={resource} carried=12 "
                       f"amount=15 bonus={bonus} store={store}")


class TownEconomy(unittest.TestCase):
    def test_spent_credits_and_hostile_kills_in_a_three_player_game(self):
        lines = [census(i) for i in range(31)]
        lines[-1] = lines[-1].replace("stock=100/0/", "stock=20/20/")
        lines[1:1] = [trace(0, "next next.death unit=citizen x=10 y=2 killer=2:spear doing=iron"),
                      trace(0, "next next.death unit=female_citizen x=9 y=3 killer=3:bow doing=farm"),
                      trace(0, "next next.death unit=citizen x=-10000 y=-10000 killer=3:bow doing=iron"),
                      trace(0, "next next.death unit=citizen x=1 y=2 killer=0:wolf doing=stone"),
                      trace(0, "next next.death unit=boat killer=2:boat")]
        row, = town.observations(lines, 1, 15, set(), [2, 3])
        self.assertEqual((row["workers_killed"], row["mine_deaths"]), (2, 1))
        self.assertEqual(row["total_credits"], 465 + 31 * 2)
        self.assertEqual(row["credits_less_growth"], row["total_credits"] - 20)
        self.assertIsNone(row["used"])
        self.assertIsNone(row["iron_collected"])
        self.assertIsNone(row["total_collected"])
        row, = town.observations(lines, 1, 15, set(), [3])
        self.assertEqual((row["workers_killed"], row["mine_deaths"]), (1, 0))
        with self.assertRaisesRegex(ValueError, "opponents"):
            list(town.observations(lines, 1, 15, set(), [1, 3]))

    def test_refunds_do_not_increase_collection_or_its_spent_share(self):
        lines = [census(i) + f" collected_total={i}/0/0/0/{i * 2}" for i in range(61)]
        lines[30] = lines[30].replace("stock=100/0/", "stock=20/20/")
        a, b = town.observations(lines, 1, 30, set(), [2])
        self.assertEqual((a["food_credits"], a["food_collected"]), (465, 30))
        self.assertEqual((a["total_credits"], a["total_collected"]), (527, 90))
        self.assertEqual((a["credits_less_growth"], a["used"]), (507, 70))
        self.assertEqual((b["total_collected"], b["used"]), (180, 180))
        self.assertIsNone(b["iron"])
        self.assertEqual(b["iron_collected"], 120)

    def test_deposit_trace_and_collection_have_distinct_coverage(self):
        lines = [*map(census, range(30)), load(29, 6), census(30) + " collected_total=50/0/0/0/19"]
        row, = town.observations(lines, 1, 15, set())
        self.assertEqual((row["iron"], row["iron_collected"], row["iron_credits"]), (15, 19, 62))
        self.assertEqual(row["total_collected"], 69)
        self.assertNotIn("used", row)

    def test_legacy_logs_with_worker_traces_leave_statistics_missing(self):
        lines = [*map(census, range(30)), load(29, 6), census(30)]
        row, = town.observations(lines, 1, 15, set(), [2])
        self.assertEqual(row["iron"], 15)
        self.assertIsNone(row["iron_collected"])
        self.assertIsNone(row["used"])

    def test_incomplete_collection_series_is_an_error(self):
        lines = [*map(census, range(30)), census(30) + " collected_total=20/30/40/50"]
        with self.assertRaises(ValueError):
            list(town.observations(lines, 1, 15, set()))

    def test_no_order_trace_keeps_combat_losses_unknown(self):
        row, = town.observations(map(census, range(31)), 1, 15, set(), [2])
        self.assertIsNone(row["workers_killed"])
        self.assertIsNone(row["mine_deaths"])

    def opening(self):
        return ["EE-GAME 0 p0 start map=Continental size=2 difficulty=1 players=3 seed=42 local=1",
                "EE-GAME 0 p1 player kind=human upgrades=-", census(0),
                "EE-GAME 0 p2 player kind=computer upgrades=foo",
                census(0).replace("p1 ", "p2 "), "EE-AI 500 p2 cp stats cap=540 limit=600",
                "EE-GAME 30000 p1 civ name=Custom_Civilization upgrades=bar,qux"]

    def test_rematch_accepts_sorted_traits_and_extra_local_stats(self):
        replay = self.opening()[:-1]
        replay[1] = "EE-GAME 0 p1 player kind=computer upgrades=qux,bar"
        replay.extend([trace(0, "cp stats cap=540 limit=600"), "EE-AI 30000 p2 cp stats cap=544 limit=605"])
        town.check_rematch(self.opening(), replay)

    def test_rematch_compares_initial_limits_even_when_starting_resources_match(self):
        for stats in ("cap=360 limit=400", "cap=360 limit=600", "cap=540 limit=605"):
            replay = self.opening()
            replay[-2] = f"EE-AI 500 p2 cp stats {stats}"
            with self.assertRaisesRegex(ValueError, "population mismatch"):
                town.check_rematch(self.opening(), replay)

    def test_rematch_needs_the_real_opponent_and_player_setup(self):
        for i, field in ((-1, "upgrades"), (-2, "limits"), (2, "stock")):
            replay = self.opening()
            del replay[i]
            with self.assertRaisesRegex(ValueError, field):
                town.check_rematch(replay, replay)
        for i, old, new, field in ((0, "42", "41", "seed"), (-1, "bar", "food", "upgrades"),
                                   (2, "100/", "110/", "towns")):
            replay = self.opening()
            replay[i] = replay[i].replace(old, new)
            with self.assertRaisesRegex(ValueError, field):
                town.check_rematch(self.opening(), replay)

    def test_human_has_no_ai_counts_and_crew_uses_start_of_interval(self):
        rows = list(town.observations(map(census, range(61)), 1, 30, {"800"}))
        self.assertEqual([r["minute"] for r in rows], [15, 30])
        self.assertEqual([r["iron_crew"] for r in rows], [14.5, 44.5])
        self.assertEqual([r["food_credits"] for r in rows], [465, 1830])
        self.assertEqual(rows[1]["land"], 21)
        self.assertEqual(rows[1]["worker_losses"], 61)
        for key in ("fish", "boats_paid_5", "plots", "granaries", "iron_boosted"):
            self.assertIsNone(rows[1][key])

    def test_credits_are_cumulative_but_active_stores_and_boats_expire(self):
        events = {20: [load(20, worker=95), load(20, 6, bonus="0.5", store=4)],
                  23: [load(23), load(23, 6, bonus="0.25"), load(23, 6, bonus="0.125")],
                  24: [load(24), load(24, 6, bonus="0.5"), load(24, 6).replace("p1", "p2")],
                  30: [load(30, worker=49), load(30, worker=50, cls="cls=32")]}
        lines = (line for i in range(31) for line in [*events.get(i, ()), census(i)])
        row = next(town.observations(lines, 1, 15, {"800"}))
        self.assertEqual((row["boats_paid_5"], row["fish"]), (2, 60))
        self.assertEqual((row["iron_stores_5"], row["iron_boosted"]), (1, 45))
        self.assertEqual((row["iron"], row["iron_carried"]), (60, 48))
        self.assertEqual(row["gold_stores_5"], 0)

    def test_unidentified_source_and_matching_field_census(self):
        fields = "EE-GAME 900000 p1 fields granaries=2 built=12 unfinished=4 staffed=7"
        lines = [*map(census, range(30)), load(29, cls=""), census(30), fields,
                 *map(census, range(31, 61)), fields]
        a, b = town.observations(lines, 1, 30, {"800"})
        self.assertIsNone(a["fish"])
        self.assertEqual((a["plots"], a["staffed"], a["unfinished"]), (12, 7, 4))
        self.assertEqual(a["granaries"], 2)
        self.assertIsNone(b["plots"])

    def test_census_gap_is_not_a_zero(self):
        with self.assertRaisesRegex(ValueError, "expected census"):
            list(town.observations([census(0), census(2)], 1, 15, set()))

    def test_pair_uses_each_seat_and_stops_at_the_common_boundary(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            for name, count in (("1-mirror", 121), ("1-prior", 91), ("2-prior", 121)):
                path = root / "24" / name
                path.mkdir(parents=True)
                lines = [census(i).replace("p1 ", f"p{seat} ") for i in range(count) for seat in (1, 2)]
                (path / "game.log").write_text("\n".join(lines))
            rows = list(town.paired_rows(root, 60))
        self.assertEqual([r["policy"] for r in rows], ["previous", "current"] * 3)
        self.assertEqual([(r["seat"], r["minute"]) for r in rows[::2]], [(1, 45), (2, 45), (2, 60)])
