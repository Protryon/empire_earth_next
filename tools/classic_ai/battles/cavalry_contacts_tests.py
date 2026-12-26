"""Check the shared ground and the distance experiment before running the simulator."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cavalry_contacts as c


class Contacts(unittest.TestCase):
    def test_pilot_panels_are_distinct_mirrored_orders(self):
        for make, count in [(c.close, 120), (c.trailing, 72), (c.paired, 144), (c.light, 72)]:
            cases = list(make())
            self.assertEqual(len({b.encounter() for _, b in cases}), count)
            for trial, (meta, b) in zip(c.orders.schedule(cases, True), cases, strict=True):
                self.assertEqual((b.order, trial.order), ("classic", "groups"))
                self.assertEqual(list(b.deployment()), list(trial.deployment()))
                self.assertEqual(b.response, "hunt")
                self.assertEqual(b.defense.count(c.s.BARRACKS), 1)
                self.assertEqual(sum(u in c.s.TOWERS for u in b.defense), meta["cover"])

    def test_compare_two_guns_to_four_on_the_same_ground(self):
        both = [(m, b) for m, b in c.paired() if m["enemy"] >= 2]
        for (m, army), (n, light) in zip(both, c.light(), strict=True):
            self.assertEqual(m, n)
            self.assertEqual(army.footprint, light.footprint)
            self.assertEqual(army.defense, light.defense)
            self.assertEqual(army.attack[:-2], light.attack)
            self.assertEqual(sum(x in c.s.GUNS for x in light.attack), 2)

    def test_check_same_site_and_shift_only_the_guns(self):
        cases = list(c.paired())
        for triple in zip(cases[::3], cases[1::3], cases[2::3], strict=True):
            rows = [dict(m, side=b.seat, site="10,20") for m, b in triple]
            c.check_sites(rows)
            rows[2]["site"] = "10,23"
            with self.assertRaisesRegex(ValueError, "different site"):
                c.check_sites(rows)
            first = triple[0][1]
            self.assertEqual([m["lag"] for m,b in triple], [0, 10, 24])
            for m, b in triple:
                self.assertEqual(first.footprint, b.footprint)
                shifts = [(p, u, x-xx) for (p,u,x,y),(pp,uu,xx,yy) in zip(first.slots(), b.slots(), strict=True)
                          if x != xx]
                self.assertEqual(len(shifts), 4 if m["lag"] else 0)
                for p, u, amount in shifts:
                    self.assertEqual(p, b.seat)
                    self.assertIn(u, c.s.GUNS)
                    self.assertEqual(amount, m["lag"])


if __name__ == "__main__":
    unittest.main()
