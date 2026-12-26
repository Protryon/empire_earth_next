"""Guard army composition, case selection and private siege scripts in the first-hit study."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gun_contacts as g

s = g.s


def example(**kw):
    row = dict(seed="9", seat="1", group="5", count="0", seconds="300", policy="sightNow",
               members=f"{s.GUN} {s.PIKE}", units="2", guns="1", attacker=s.HORSE)
    return row | kw


class Protection(unittest.TestCase):
    def test_rebuild_exactly_one_starting_column_across_outcomes_and_draws(self):
        rows = [example(), example(policy="stayReady"), example(seconds="120"), example(count="1")]
        cases = list(g.observed(rows))
        self.assertEqual(len(cases), 8)
        self.assertEqual(len({b.encounter() for _, b in cases}), 8)
        for m, b in cases:
            self.assertEqual((m["seed"], m["seat"], m["group"]), (9, 1, 5))
            self.assertEqual(b.attack, (s.GUN, s.PIKE))
            self.assertIn(len(b.defense)-1, (2, 6))
            self.assertEqual(set(b.defense), {s.HORSE, s.BARRACKS})
            self.assertEqual(b.battery_lag, m["lag"])

    def test_unknown_or_ambiguous_groups_fail(self):
        bad = [[], [example()]*2, [example(units="3")], [example(guns="0")], [example(seat="0")],
               [example(attacker="missing")], [example(members=s.GUN+" bad")], [example(policy="stayReady")]]
        for rows in bad:
            with self.subTest(rows=rows), self.assertRaises(ValueError):
                list(g.observed(rows))

    def test_panels_hold_deployment_and_controller_constant(self):
        for name, size in (("small", 16), ("light", 72), ("paired", 144), ("large", 32)):
            entries = g.entries(name, None)
            self.assertEqual(len(entries), size)
            self.assertEqual(len({b.encounter() for _, b in entries}), size)
            pilots = g.contacts.orders.schedule(entries, True, order="pilot")
            for (_, live), test in zip(entries, pilots, strict=True):
                self.assertEqual((live.order, test.order), ("classic", "pilot"))
                self.assertEqual(list(live.deployment()), list(test.deployment()))
                if name == "large":
                    guns = sum(u in s.GUNS for u in live.attack)
                    self.assertIn((len(live.attack)-guns, guns), ((30, 4), (40, 6)))

    def test_require_known_controller(self):
        with self.assertRaisesRegex(ValueError, "expected siege.lua"):
            g.scripts(b"return M\n")


if __name__ == "__main__":
    unittest.main()
