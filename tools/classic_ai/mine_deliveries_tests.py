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
