"""Tests for the Copper training log reader."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from copper_orders import count, window
from copper_outcomes import needed

INVENTORY = "EE-AI 100 p1 next next.print classic_lua rng.copper time=100 count=0 draws= | f=90 w=82 s=20 g=60 i=11"
SPEAR = "EE-AI 103 p1 next next.cmd train n=1 a=2024 b=1 ids=aa first=4 result=ok reason=none | f=60"
MACE = "EE-AI 103 p1 next next.cmd train n=0 a=3011 b=1 ids=ff first=1 result=refused reason=cannot_afford | f=60"
SCOUT = "EE-AI 110 p1 next next.print classic_lua scout.short kind=iron assigned=12 delay=80000"
CLAIM = "EE-AI 140 p1 next next.print classic_lua scout.claim id=5 delay=30"


class Orders(unittest.TestCase):
    def test_both_bowman_variants_count(self):
        rows = [INVENTORY, SPEAR.replace("2024", "3018"), SPEAR.replace("2024", "3019"),
                MACE.replace("3011", "3019")]
        self.assertEqual(count(rows, 1, 100, 300)["bow"], 2)

    def test_charges_only_in_order_in_the_same_pass(self):
        orders = [MACE, SPEAR, MACE, MACE.replace("103", "104"), SPEAR.replace("p1", "p2")]
        row = count([INVENTORY, *orders, SCOUT, CLAIM], 1, 100, 500)
        self.assertEqual((1, 0, 3, 1), (row["spear"], row["mace"], row["mace_unaffordable"], row["mace_after_spear"]))
        self.assertEqual((60, 11), (row["copper_gold"], row["copper_iron"]))
        self.assertEqual((110, 140), (row["scout_paid_ms"], row["scout_claim_ms"]))

    def test_clock_and_age_limit(self):
        pair = SPEAR.replace("n=1", "n=2").replace("b=1", "b=2")
        self.assertEqual(2, count([INVENTORY, pair], 1, 100, 300)["spear"])
        rows = [INVENTORY, SPEAR, SPEAR.replace("103", "600100"), SPEAR.replace("103", "600101")]
        self.assertEqual(1, count(rows, 1, 100, 700000)["spear"])
        self.assertEqual(0, count(rows, 1, 100, 700000, 103)["spear"])
        self.assertEqual(0, count(rows, 1, 100, 102)["spear"])
        self.assertEqual(1, count(rows, 1, 100, 103)["spear"])

    def test_rejects_wrong_window_receipts_or_scout(self):
        partial = SPEAR.replace("b=1", "b=4")
        self.assertEqual(1, count([INVENTORY, partial], 1, 100, 300)["spear"])
        for rows in ([], [INVENTORY], [SCOUT, SCOUT], [CLAIM], [SPEAR.replace("b=1", "b=6")],
                     [SPEAR.replace("n=1", "bad")]):
            with self.assertRaises(ValueError):
                count([INVENTORY] + rows if rows else [], 1, 100, 300)


class Matched(unittest.TestCase):
    def test_sites_distinguish_a_vacant_known_patch_from_a_new_full_crew(self):
        prefix = ("EE-AI {} p1 next next.print classic_lua supply.mines kind=iron "
                  "want=18 assigned=6 limit=6 from=10,12 omitted=0 sites=")
        old = "12:13,12:6:full/13:30,11:1:open"
        seen = "13:30,11:6:full/14:19,21:2:open"
        reports = [prefix.format(100)+old, prefix.format(102)+seen,
                   prefix.format(105)+seen.replace("2:open", "6:full"),
                   prefix.format(1999999)+"/".join((seen, "16:18,11:6:full"))]
        row = window(reports, [], 1, 100, 2_000_000, None)
        self.assertEqual((2, 1, 1, 1), tuple(row["iron_"+k] for k in
                         ("initial", "initial_full", "new_30", "new_full_30")))
        self.assertEqual((102, 105), (row["iron_new_ms"], row["iron_new_full_ms"]))
        self.assertIsNone(row["gold_initial"])
        reports[0] = reports[0].replace("omitted=0", "omitted=2")
        self.assertIsNone(window(reports, [], 1, 100, 1_000_000, None)["iron_new_30"])

    def test_first_two_minutes_and_raid_launches(self):
        death = "EE-AI 120100 p1 next next.death unit=citizen x=6 y=3 d=2 killer=2:type:s "
        raid = "EE-AI 200000 p2 next next.print classic_lua army.raid sent=23"
        rows = [death.replace("120100", "120099"), death, raid, raid.replace("p2", "p1")]
        row = window(rows, [raid], 1, 100, 700000, 100)
        self.assertEqual((1, 2), (row["after_dead_2"], row["after_dead"]))
        self.assertEqual((0, 1, 1), (row["before_raids"], row["after_raids"], row["before_enemy_raids"]))

    def test_first_order_window(self):
        metal = "EE-AI 150 p1 - deposit unit=23 cls=32 res=6 carried=15 amount=15 bonus=0.000"
        death = "EE-AI 155 p1 next next.death unit=citizen x=45 y=61 d=12 killer=2:type:s "
        held = "EE-AI 140 p1 next next.print classic_lua repair.wall wait=1 |"
        control = [metal, death, death.replace("155", "156"), death.replace("155", "210")]
        candidate = [held, held.replace("wait=1", "wait=0"), metal.replace("res=6", "res=5"), death,
                     death.replace("45 y=61", "-10000 y=-10000"), death.replace("killer=2", "killer=1"),
                     death.replace("p1", "p2").replace("killer=2", "killer=1")]
        row = window(candidate, control, 1, 100, 210, 150)
        self.assertEqual((0, 15, 1), (row["iron_30"], row["gold_30"], row["holds"]))
        self.assertEqual((2, 1), (row["before_dead"], row["after_dead"]))
        self.assertEqual((0, 1), (row["before_kills"], row["after_kills"]))
        self.assertEqual((60, 15), (row["effect_ms"], row["after_deposits"]))
        self.assertIsNone(window(candidate, control, 1, 100, 210, None)["before_dead"])
        self.assertIsNone(window(candidate, control, 1, 100, 210, 210)["after_dead"])
        with self.assertRaises(ValueError):
            window(candidate, control, 1, 100, 210, 90)

    def test_follow_only_caps_with_a_decision_in_the_other_arm(self):
        a = dict(seed=41, seat=1, offset=0, policy="a", result="cap", sample_ms=200, roll_ms=50, draws="")
        b = dict(a, policy="b", result="loss")
        self.assertEqual([a], list(needed([a,b], "a", "b")))
        self.assertEqual([], list(needed([a,dict(b, result="cap")], "a", "b")))
        for bad in ([a], [a,b,b], [a,dict(b, sample_ms=5)], [a,dict(b, result="unknown")]):
            with self.assertRaises(ValueError):
                list(needed(bad, "a", "b"))


if __name__ == "__main__":
    unittest.main()
