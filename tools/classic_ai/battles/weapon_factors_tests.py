"""Check family coverage and fail closed on incomplete simulator runs."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import weapon_factors as survey


class WeaponFactors(unittest.TestCase):
    def test_all_active_weapons_and_families(self):
        units = survey.s.objects()
        active = {k: u for k, u in units.items() if u["mIsEnabled"] == "1"}
        rows, targets = survey.inputs()
        self.assertEqual({active[name]["mAmmoType"] for name, _, _ in rows},
                         {u["mAmmoType"] for u in active.values()})
        self.assertEqual({active[name]["mFamily"] for name, _ in targets},
                         {u["mFamily"] for u in active.values()})
        for name, index in targets:
            self.assertEqual(index, int(active[name]["row"]))
        for name, index, percents in rows:
            self.assertEqual(index, int(active[name]["row"]))
            self.assertEqual(len(percents), len(targets))

    def test_immunity_and_direction(self):
        s = survey.s
        rows, targets = survey.inputs()
        by_name = {name: dict(zip((n for n, _ in targets), values, strict=True)) for name, _, values in rows}
        self.assertEqual(by_name[s.GUN][s.TOWER], 300)
        self.assertEqual(by_name[s.TOWER][s.GUN], 12)
        self.assertEqual(by_name[s.BOW][s.TOWER], 25)
        self.assertEqual(by_name[s.COPPER[0]]["citizen"], 0)
        self.assertEqual(by_name[s.PIKE][s.HORSE], 140)
        self.assertEqual(by_name[s.PIKE]["x_flare_1"], 0)
        self.assertEqual(by_name[s.BOW]["x_flare_2"], 0)

    def test_distinct_complete_seats(self):
        a, b = [f"debugstring EE-AI 100 p{i} next next.print factors.ok seat={i} pairs=9 | f=10"
                for i in (1, 2)]
        survey.check([b, a], 9)
        for records in ([a], [a, a], [a, b, b], [a, b.replace("pairs=9", "pairs=8")]):
            with self.assertRaises(ValueError):
                survey.check(records, 9)


if __name__ == "__main__":
    unittest.main()
