"""Verify that an escort choice only sees observations available at the purchase."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import sighted_escorts as sc

s = sc.s


def march(**changes):
    row = dict(seed=2001, seat=2, group=1, era=3, guns=1, units=2,
               party=f"{s.GUN} {s.PIKE}", requested_ms=60000, march_ms=360000, contact_ms=420000,
               contact=f"{s.BOW}:3", now="", half="", two=f"{s.HORSE}:6", five=f"{s.HORSE}:9")
    return row | changes


class SightedEscorts(unittest.TestCase):
    def test_class_counts(self):
        self.assertEqual(sc.counts("x:4 y:5"), {"x": 4, "y": 5})
        for spec in ("x:3 x:2", "x:0", "bow", "x:-1", ":3"):
            with self.assertRaises(ValueError):
                sc.counts(spec)

    def test_fixed_cost(self):
        for era in sc.CLASSES:
            packages = dict(sc.options(era))
            self.assertEqual(tuple(packages), sc.ARMS)
            self.assertEqual({s.cost(t) for t in packages.values()}, {420})
            self.assertEqual({len(t) for t in packages.values()}, {6, 7})
            self.assertEqual(sc.pick(era, {}), "spear")

    def test_future_contact_cannot_choose_the_purchase(self):
        other = march(contact=f"{s.LANCER}:7", contact_ms=610000,
                      party=f"{s.GUN} {s.SWORD}", held=f"{s.HORSE}:3")
        a, b = [next(sc.schedule([r]))[0] for r in (march(), other)]
        self.assertNotEqual(a["contact"], b["contact"])
        for k in ("now", "half", "two", "five"):
            self.assertEqual(a[k], b[k])
        self.assertEqual(a["two"], "spear")
        self.assertNotEqual(a["two"], next(sc.schedule([march(two=f"{s.BOW}:5")]))[0]["two"])

    def test_sides_and_terrain(self):
        cases = list(sc.schedule([march()]))
        self.assertEqual(len(cases), 16)
        for i in range(0, 16, 4):
            group = cases[i:i+4]
            self.assertEqual(tuple(m["arm"] for m, _ in group), sc.ARMS)
            self.assertEqual(len({b.defense for _, b in group}), 1)
            self.assertEqual(len({b.footprint for _, b in group}), 1)
            self.assertEqual({b.attack[:2] for _, b in group}, {(s.GUN, s.PIKE)})
            self.assertEqual({m["age_ms"] for m, _ in group}, {360000})
        self.assertEqual(len({(m["layout"], m["side"]) for m, _ in cases}), 4)

    def test_ignore_outside_the_panel(self):
        for row in (march(era=6), march(guns=0, party=f"{s.PIKE} {s.BOW}"),
                    march(contact="", contact_ms=""), march(contact=f"{s.PIKE}:46"),
                    march(units=42, party=" ".join([s.GUN]+[s.PIKE]*41))):
            self.assertEqual(list(sc.schedule([row])), [])

    def test_incomplete_or_misaligned(self):
        for row in (march(seat=0), march(units=3), march(guns=0), march(contact_ms=420),
                    march(contact_ms=""), march(contact=""), march(contact=f"{s.HORSE}:2"),
                    march(requested_ms=360001)):
            with self.assertRaises(ValueError):
                list(sc.schedule([row]))
        with self.assertRaises(ValueError):
            list(sc.schedule([march(), march()]))


if __name__ == "__main__":
    unittest.main()
