"""Check the replay boundaries for the settlement attack."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from copper_frontier_tests import line
import copper_breach_case as case


class BreachTests(unittest.TestCase):
    def test_only_hook_the_intended_group_before_its_update(self):
        src = b"-- prior\n" + case.ENTRY + b"    act(g)\nend\n"
        changed = case.inject(src, 4)
        self.assertTrue(changed.startswith(b"-- prior\n" + case.ENTRY))
        self.assertTrue(changed.endswith(b"    act(g)\nend\n"))
        self.assertIn(b"g.id == 16 and view.time == 3950094", changed)
        self.assertIn(b"for i = 1, 4 do", changed)
        for value, n in ((b"", 1), (src+src, 1), (src, 0), (src, 11)):
            with self.assertRaises(ValueError):
                case.inject(value, n)

    def test_one_matching_draw_record_per_replay(self):
        event = "rng.breach n=2 draws=65535,0"
        good = line(event, case.AT, case.SEAT)
        self.assertEqual(case.draws([], 0), [])
        self.assertEqual(case.draws([good], 2), [65535, 0])
        for rows in ([], [good, good], [line(event, case.AT+1, case.SEAT)],
                     [line(event, case.AT, 1)], [good.replace("65535", "65536")],
                     [good.replace(",0", "")], [good.replace("n=2", "n=1")]):
            with self.assertRaises(ValueError):
                case.draws(rows, 2)

    def test_reject_unrelated_first_attacks(self):
        good = [line(f"raid.breach unit={unit} class=inf02_sampson target=16777320 site=b_settlement x=5 y=9",
                     case.AT, case.SEAT) for unit in case.UNITS]
        self.assertEqual([r["unit"] for r in case.attack(good)], list(case.UNITS))
        for rows in (good[:1], good[::-1], good*2,
                     [good[0].replace("16777320", "16777321"), good[1]],
                     [good[0], good[1].replace("3950094", "3950093")]):
            with self.assertRaises(ValueError):
                case.attack(rows)

    def test_distinguish_store_deliveries_from_barracks_damage(self):
        log = [
            "EE-AI 3950093 p1 - deposit amount=15 res=3 store=16777320 t=3950093",
            "EE-AI 3950094 p1 - deposit amount=18 res=5 store=16777320 t=3950094",
            "EE-AI 3950095 p2 combat hit source=33555342 victim=16777232 owner=1 x=7 y=8 hp=75",
            "EE-AI 3950096 p2 combat hit source=33555343 victim=16777320 owner=1 x=7 y=8 hp=75",
            "EE-AI 3950097 p1 next next.cmd repair n=1 a=16777320 result=ok",
            "EE-AI 3950098 p1 cp building.lost unit=b_settlement id=16777320",
        ]
        r = case.sites(log, 3950098)
        self.assertEqual((r["prior_wood"], r["wood"], r["metal"]), (15, 0, 18))
        self.assertEqual((r["barracks_damage"], r["settlement_damage"], r["settlement_repairs"]), (75, 0, 1))
        self.assertIsNone(r["settlement_lost"])
        self.assertEqual(case.sites(log, 3950099)["settlement_lost"], 3950098)

    def test_require_the_original_and_ordered_unique_offsets(self):
        self.assertEqual(case.tag("weapons", 0), "weapons")
        self.assertEqual(case.tag("breach", 10), "breachcase10")
        for counts in ([], [3], [0, 1, 1], [0, 2, 1]):
            with self.assertRaises(ValueError):
                next(case.score(None, counts))


if __name__ == "__main__":
    unittest.main()
