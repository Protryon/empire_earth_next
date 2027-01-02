"""Check attribution of mineral deliveries in Classic game logs."""
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import mine_deliveries as audit

REPORT = ("EE-AI 100 p1 next next.print classic_lua supply.mines kind=gold want=9 assigned=5 "
          "limit=6 from=12,15 orders=5 omitted=0 sites=42:30,10:2:home/43:41,50:3:home")


def order(ms, *ids, patch=42, verb="gather", result="ok"):
    key = audit.game_log.selection_hash(ids)
    return (f"EE-AI {ms} p1 next next.cmd {verb} n={len(ids)} a={patch} b=0 ids={key} "
            f"first={ids[0]} result={result} reason=none | f=25 w=12")


def deposit(ms, worker, resource=5, amount=19):
    return (f"EE-AI {ms} p1 - deposit unit={worker} cls=32 res={resource} carried=15 "
            f"amount={amount} bonus=0.250 store=31 t={ms}")


class ReturningCrews(unittest.TestCase):
    @staticmethod
    def resume(ms, worker, kind="gold"):
        return (f"EE-AI {ms} p1 next next.print classic_lua metal.resume "
                f"worker={worker} patch=42 kind={kind} tower=55")

    def test_handoff_stops_deposits_but_preserves_later_death(self):
        lines = [
            order(10, 7), self.resume(10, 7), deposit(15, 7), order(16, 7), self.resume(16, 7),
            deposit(18, 7), order(19, 7, verb="move", result="refused"), deposit(20, 7),
            order(21, 7, verb="repair"), order(23, 7), deposit(24, 7),
            "EE-AI 30 p1 next next.death unit=female_citizen id=7 x=33 y=14 doing=repair killer=2:ship:n",
            REPORT, order(300010, 8),
        ]
        rows = audit.resumptions(iter(lines), 1)
        self.assertEqual(len(rows), 1)
        row = rows[0]
        self.assertEqual((row["complete"], row["distance_sq"], row["tower"]), (1, 349, 55))
        self.assertEqual((row["change_ms"], row["change"], row["death_distance_sq"]), (21, "repair", 25))
        self.assertEqual((row["death_ms"], row["doing"], row["killer"]), (30, "repair", "2:ship:n"))
        self.assertEqual((row["first_ms"], row["credited"], row["later_credited"]), (15, 57, 38))
        self.assertFalse(audit.resumptions(lines, 1, start=11))
        self.assertFalse(audit.resumptions(lines, 2))

    def test_uncertain_location_short_trace_and_garrison(self):
        lines = [order(10, 7), self.resume(10, 7),
                 "EE-AI 25 p1 next next.death unit=citizen id=7 x=-10000 y=-10000 doing=gold", REPORT]
        row, = audit.resumptions(iter(lines), 1, stop=25)
        self.assertEqual((row["complete"], row["exit_ms"]), (0, 25))
        self.assertIsNone(row.get("death_ms"))
        self.assertIsNone(row.get("distance_sq"))
        self.assertIsNone(audit.resumptions(lines, 1)[0].get("credited"))

    def test_receipt_and_mineral_must_match(self):
        with self.assertRaisesRegex(ValueError, "matching gather"):
            audit.resumptions([order(10, 7, patch=43), self.resume(10, 7)], 1)
        with self.assertRaisesRegex(ValueError, "mineral mismatch"):
            audit.resumptions([order(10, 7), self.resume(10, 7, "iron"), REPORT], 1)


class MineReceipts(unittest.TestCase):
    def test_observe_existing_crew_and_late_site_reports(self):
        sites, traced = audit.read([
            order(1, 7), deposit(2, 7, 6), deposit(3, 7),
            order(4, 7), order(5, 7, patch=43, result="fail"),
            deposit(6, 7, amount=20), deposit(7, 7).replace("p1", "p2"), REPORT,
        ], 1)
        self.assertTrue(traced)
        full = sites[42].totals(traced=True)
        self.assertEqual((full["assignments"], full["repeats"], full["credited"]), (1, 1, 39))
        self.assertEqual((full["later_loads"], full["later_credited"]), (1, 20))
        part = sites[42].totals(6, 7, traced=True)
        self.assertEqual((part["workers_ordered"], part["workers_delivering"]), (0, 1))
        self.assertEqual((part["loads"], part["first_ms"]), (1, 6))
        self.assertEqual(sites[43].totals(traced=True)["loads"], 0)

    def test_accepted_group_move_ends_only_selected_jobs(self):
        key = audit.game_log.selection_hash([7, 9])
        sites, _ = audit.read([
            REPORT, order(101, 7), order(102, 8), order(103, 9), deposit(104, 7),
            f"EE-AI 105 p1 next next.members move ids={key} units=7,9",
            order(105, 7, 9, verb="move"), deposit(106, 7), deposit(107, 9),
            deposit(108, 8), order(109, 7, patch=43), deposit(110, 7), deposit(111, 7),
        ], 1, through_ms=110)
        self.assertEqual(sites[42].totals(traced=True)["loads"], 2)
        new = sites[43].totals(traced=True)
        self.assertEqual((new["loads"], new["later_loads"]), (1, 0))

    def test_missing_delivery_trace(self):
        sites, traced = audit.read([REPORT, order(101, 7)], 1)
        self.assertFalse(traced)
        totals = sites[42].totals(traced=traced)
        self.assertNotIn("loads", totals)
        self.assertEqual(totals["assignments"], 1)

    def test_common_patch_without_a_report_from_this_side(self):
        known = {42: ("gold", 30, 10)}
        sites, _ = audit.read([order(5, 7), deposit(6, 7)], 1, known=known)
        self.assertEqual(sites[42].totals(traced=True)["loads"], 1)
        other, _ = audit.read([order(5, 7), deposit(6, 7)], 2, known=known)
        self.assertEqual(other[42].totals(traced=True)["loads"], 0)

    def test_invalid_ids(self):
        with self.assertRaisesRegex(ValueError, "conflicting mine"):
            audit.read([REPORT, REPORT.replace("30,10", "31,10")], 1)
        with self.assertRaisesRegex(ValueError, "selection"):
            audit.read([REPORT, order(101, 7).replace("first=7", "first=8")], 1)
        with self.assertRaisesRegex(ValueError, "selection"):
            audit.read([REPORT, "EE-AI 105 p1 next next.members move ids=abcd units=7,9",
                        order(105, 7, 9, verb="move")], 1)


if __name__ == "__main__":
    unittest.main()
