"""Late relief formations use real equipment on both sides."""
from dataclasses import replace
from pathlib import Path
from types import SimpleNamespace
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import relief
import scenarios as s
import score


class Relief(unittest.TestCase):
    def test_matched_orders(self):
        for name, n in (("ages", 9), ("air", 39), ("explosives", 15)):
            cases = list(relief.panel(4814, times=(16, 40), name=name))
            self.assertEqual(len(cases), n*8)
            self.assertEqual(len({case.encounter() for case in cases}), len(cases))
            for old, new in zip(cases[::2], cases[1::2]):
                self.assertEqual(replace(old, order="pilot"), new)
                self.assertEqual(s.Battle.read(new.record()), new)
                self.assertEqual(list(old.deployment()), list(new.deployment()))
                self.assertEqual(old.response, "classic")
                for player, unit, _, _, due in new.deployment():
                    if unit == s.BARRACKS or player == new.seat:
                        self.assertEqual(due, 0)
                    else:
                        self.assertIn(due, (16, 40))
                times = [row[-1] for row in new.settings()["units"] if row[-1]]
                self.assertEqual(times, [1000*t for t in new.arrivals])

    def test_barracks_arrivals_need_one_site_and_a_column(self):
        b = next(relief.panel(4814))
        for bad in (dict(defense=(s.BARRACKS,)+b.defense),
                    dict(defense=b.defense[1:]), dict(defense=(s.TOWER,)+b.defense),
                    dict(arrivals=(0,)+b.arrivals[1:]), dict(response="defend")):
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                replace(b, **bad)

    def test_air_screen_budget(self):
        full = s.cost(relief.LANDING)
        for label, units in relief.screens():
            self.assertLessEqual(s.cost(units), full, label)
            self.assertLess(full-s.cost(units), s.cost([relief.MARINE]), label)
        self.assertEqual(s.matchup(relief.LEOPARD, relief.SPECTRE)["family_pct"], 0)
        self.assertGreater(s.matchup(relief.SAM, relief.SPECTRE)["family_pct"], 100)

    def test_premades_and_barracks_health(self):
        self.assertEqual(s.premade(SimpleNamespace(epoch=12)), "Germany")
        for battle in relief.panel(4814):
            self.assertEqual(s.premade(battle), "Carthage" if battle.epoch >= 9 else "Germany")
        self.assertEqual([score.max_hp(s.BARRACKS, e) for e in (3, 4, 8, 11, 12)],
                         [1500, 2250, 3000, 3000, 3750])


if __name__ == "__main__":
    unittest.main()
