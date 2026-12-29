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
