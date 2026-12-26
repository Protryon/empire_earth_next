"""Test payment, rebuilding and clock rules for the farm tower comparison."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import field_budget as audit


class TowerBudget(unittest.TestCase):
    def records(self, ms=40, ident=200, cost=175, site="4,9"):
        prefix = f"EE-AI {ms} p2 next next."
        return [
            prefix + f"print classic_lua tower.fields granary=9 at=4,6 workers=6 covered=4 site={site} | s=300",
            prefix + f"cmd build n=1 a=462 b={ident} result=ok | s={300-cost}",
            prefix + f"print classic_lua build.start b_guard_tower_bronze | s={300-cost}"
        ]

    def test_count_only_successful_orders_and_charge_the_recorded_price(self):
        first = self.records()
        ordinary = self.records(50, 201)[1:]
        rebuilt = self.records(60, 202, cost=150)
        other = self.records(70, 203, site="30,18")
        missed = self.records(80, 204)
        missed[1] = missed[1].replace("ok", "refused")
        lines = first + ordinary + rebuilt + other + missed[:2] + self.records(90, 205)
        self.assertEqual(audit.starts(lines, 2, 40, 90),
                         dict(tower_orders=4, field_orders=3, field_stone=500, field_repeats=1,
                              field_hits=0, towers_with_hits=0))
        self.assertEqual(audit.starts(lines, 2, 50, 60)["field_orders"], 0)
        self.assertEqual(audit.starts(lines, 1, 40, 90)["tower_orders"], 0)

    def test_three_builders_still_pay_for_one_tower(self):
        lines = [line.replace("n=1 ", "n=3 ") for line in self.records()]
        self.assertEqual(audit.starts(lines, 2, 40, 90), audit.starts(self.records(), 2, 40, 90))

    def test_require_matching_tower_and_charge(self):
        first = self.records()
        for lines in (first + first, self.records(cost=0), first[:1]+first[2:],
                      self.records(ident=0), first[:2]+self.records(41)[2:]):
            with self.subTest(lines=lines), self.assertRaises(ValueError):
                audit.starts(lines, 2, 40, 90)

    def test_credit_hits_only_to_the_paid_farm_towers(self):
        hit = "EE-AI 72 p2 combat hit source=200 victim=1 owner=1"
        orders = self.records() + self.records(60, 201)[1:] + self.records(65, 202)
        data = audit.starts([hit.replace("72", "40")] + orders + [
            hit, hit.replace("72", "73"), hit.replace("200", "202"), hit.replace("200", "201"),
            hit.replace("p2", "p1"), hit.replace("owner=1", "owner=2"), hit.replace("72", "90")
        ], 2, 40, 90)
        self.assertEqual((data["field_hits"], data["towers_with_hits"]), (3, 2))

    def test_require_every_paid_tower_to_cover_the_full_crew(self):
        first = [s.replace("covered=4", "covered=6") for s in self.records()]
        later = self.records(60, 202)
        with self.assertRaisesRegex(ValueError, "uncovered"):
            audit.starts(first + later, 2, 40, 90, full_crew=True)
        later[1] = later[1].replace("ok", "refused")
        result = audit.starts(first + later[:2], 2, 40, 90, full_crew=True)
        self.assertEqual(result["field_orders"], 1)

    def test_recent_damage_required_for_every_paid_alarm_tower(self):
        def trace(ms, since):
            lines = self.records(ms, ms + 250)
            if since is not None:
                lines[0] = lines[0].replace(" | ", f" since={since} | ")
            return lines

        first = trace(910000, 899999)
        self.assertEqual(audit.starts(first + trace(940000, 0), 2, 900000, 950000, alarm=True)["field_orders"], 2)
        for invalid in (None, -1, 900000):
            with self.subTest(invalid=invalid), self.assertRaisesRegex(ValueError, "alarm"):
                audit.starts(first + trace(940000, invalid), 2, 900000, 950000, alarm=True)
        with self.assertRaisesRegex(ValueError, "coverage"):
            audit.starts([s.replace("covered=4", "covered=3") for s in first], 2, 900000, 950000)

    def test_expiry_excludes_a_hit_in_the_future_or_an_expired_alarm(self):
        def trace(expiry):
            lines = self.records(1000000)
            lines[0] = lines[0].replace(" | ", f" until={expiry} | ")
            return audit.starts(lines, 2, 1000000, 1001000, alarm=True)

        for expiry in (1000001, 1900000):
            self.assertEqual(trace(expiry)["field_orders"], 1)
        for expiry in (1000000, 1900001):
            with self.subTest(expiry=expiry), self.assertRaisesRegex(ValueError, "alarm"):
                trace(expiry)

    def test_only_closed_spending_intervals(self):
        def bill(ms, stone):
            return (f"EE-AI {ms} p1 cp spend citizens=0/0/0/0/0 soldiers=15/30/0/20/0 "
                    f"buildings=0/80/{stone}/0/0 techs=0/0/0/0/0 epochs=0/0/0/0/0")

        totals = audit.budget([bill(20, 100), bill(40, 175), bill(60, 50), bill(80, 200)], 1, 40, 80)
        self.assertEqual((totals["from_ms"], totals["through_ms"]), (20, 60))
        self.assertEqual((totals["building_stone"], totals["spent_buildings"]), (225, 385))
        with self.assertRaisesRegex(ValueError, "missing spending sample"):
            audit.budget([bill(20, 100), bill(50000, 10)], 1, 40, 51000)


if __name__ == "__main__":
    unittest.main()
