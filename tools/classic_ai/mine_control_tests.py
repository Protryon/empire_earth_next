"""An unreported mine is different from an explicitly empty one."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import mine_control as control


def phase(start, left, right, samples=4):
    for at in range(start, start + samples):
        for p, n in [(1, left), (2, right)]:
            if n is not None:
                yield at * 30000, p, n


def handovers(*parts):
    return list(control.control([row for part in parts for row in part], (1, 2)))


class ControlTests(unittest.TestCase):
    def test_retake(self):
        rows = handovers(phase(0, 3, None), phase(4, 0, 6), phase(8, 5, 1), phase(12, 4, 0))
        self.assertEqual([x["current"] for x in rows], [2, 1])
        self.assertEqual([x["start_ms"] for x in rows], [120000, 240000])
        self.assertEqual([x["confirmed_ms"] for x in rows], [210000, 330000])

    def test_absence_does_not_count(self):
        for n in [None, 2, 3]:
            self.assertFalse(handovers(phase(0, 3, 0), phase(4, n, 6)))

    def test_both_reports_must_span_the_window(self):
        for last in [(0, None), (None, 4)]:
            rows = handovers(phase(0, 3, 0), phase(4, 0, 4, 3), phase(7, *last, 1))
            self.assertFalse(rows)
        # The original miner reports five seconds later. Both sides
        # cover ninety seconds only when the new crew reports again.
        series = [(at + (5000 if p == 1 else 0), p, n) for at, p, n in phase(4, 0, 4)]
        self.assertFalse(handovers(phase(0, 3, 0), series))
        rows = handovers(phase(0, 3, 0), series, [(240000, 2, 5)])
        self.assertEqual([(r["start_ms"], r["confirmed_ms"]) for r in rows], [(125000, 240000)])
        self.assertEqual(rows[0]["workers"], 5)

    def test_shared_crew_is_not_a_handover(self):
        rows = handovers(phase(0, 3, 0), phase(4, 3, 3), phase(8, 0, 3))
        self.assertEqual([r["start_ms"] for r in rows], [240000])
        self.assertFalse(handovers(phase(0, 3, 3), phase(4, 0, 6)))

    def test_old_contact_expires_but_does_not_block_retake(self):
        rows = handovers(phase(0, 3, 0), phase(45, 0, 3), phase(49, 5, 0))
        self.assertEqual([r["current"] for r in rows], [1])

    def test_too_short_or_sparse(self):
        self.assertFalse(handovers(phase(0, 6, 0, 3), phase(4, 0, 6)))
        self.assertFalse(handovers(phase(0, 6, 0), phase(4, 0, 6, 3)))
        self.assertFalse(handovers(phase(0, 6, 0), phase(4, 0, 6, 2), phase(7, 0, 6, 2)))
        self.assertFalse(handovers(phase(0, 6, 0), phase(45, 0, 6)))

    def test_logs(self):
        def line(ms, p, n):
            return (f"EE-AI {ms} p{p} next next.print classic_lua supply.mines "
                    f"kind=iron want=6 assigned={n} limit=6 from=29,95 orders={n} "
                    f"omitted=2 sites=271:37,45:{n}:open | f=9 w=2")
        rows = [line(*r) for r in [*phase(0, 6, 0), *phase(4, 0, 6)]]
        self.assertFalse(control.switches(rows, stop=209999))
        self.assertEqual(control.switches(rows), [dict(kind="iron", patch=271, x=37, y=45,
            previous=1, current=2, previous_ms=90000, start_ms=120000, confirmed_ms=210000,
            workers=6, remaining=0)])
        with self.assertRaises(ValueError):
            control.switches(rows, players=(1, 3))


class AccessTests(unittest.TestCase):
    @staticmethod
    def report(ms, seat, sites, kind="iron", tail=""):
        return (f"EE-AI {ms} p{seat} next next.print classic_lua supply.mines "
                f"kind={kind} want=12 assigned=5 limit=6 from=29,95 {tail}sites={sites} | f=0")

    @staticmethod
    def sample(ms):
        return f"EE-GAME {ms} p1 sample epoch=4 gather=8/33/12/6/11 stock=50/7200/170/405/81"

    def test_slots_and_sites(self):
        lines = [self.sample(9000), self.report(10000, 2, "8:1,2:3:open/9:9,4:1:enemy"),
                 self.report(11000, 1, "8:1,2:2:enemy/9:9,4:0:enemy/4:2,7:1:open/"
                             "3:1,1:0:empty/5:8,3:6:full/6:10,2:1:recent", tail="omitted=1 orders=16 ")]
        row, = control.access(iter(lines))
        self.assertEqual([row[f] for f in ("stock", "wood_stock", "cutters")], [81, 7200, 33])
        self.assertEqual([row[f] for f in ("reported", "omitted", "orders")], [6, 1, 16])
        self.assertEqual([row[f] for f in ("vacancies", "open", "enemy")], [20, 5, 10])
        self.assertEqual([row[f] for f in ("enemy_sites", "rival_crew", "rival_unknown")], [2, 1, 0])

    def test_missing_stale_or_mismatched_rival(self):
        mine = self.report(60001, 1, "8:1,2:0:enemy")
        for other in [[], [self.report(15000, 2, "8:1,2:6:full")],
                      [self.report(60001, 2, "8:1,2:6:full", "gold")],
                      [self.report(60001, 2, "8:1,3:6:full")],
                      [self.report(60001, 2, "9:1,2:6:full")]]:
            row, = control.access([self.sample(0), *other, mine, self.report(61000, 2, "8:1,2:6:full")])
            self.assertEqual((row["rival_crew"], row["rival_unknown"]), (0, 1))
            self.assertIsNone(row["stock"])

    def test_inclusive_bounds_and_empty_report(self):
        lines = [self.sample(0), self.report(15000, 3, "8:1,2:6:full"),
                 self.report(60000, 1, "8:1,2:0:enemy"), self.report(60000, 1, "", "gold"),
                 self.report(60001, 1, "5:1,3:6:full")]
        a, b = control.access(lines, (1, 3), 60000)
        self.assertEqual((a["rival_crew"], a["sample_ms"]), (1, 0))
        self.assertEqual((b["reported"], b["open"], b["stock"]), (0, 0, 405))
        self.assertIsNone(b["orders"])
        with self.assertRaises(ValueError):
            control.access(lines, (2, 3))
        with self.assertRaises(ValueError):
            control.access(lines, (1, 1))


class ClaimTests(unittest.TestCase):
    @staticmethod
    def report(player, kind, patch, point, origin):
        return (f"EE-AI 200 p{player} next next.print classic_lua supply.mines kind={kind} want=6 "
                f"assigned=0 limit=6 from={origin} sites={patch}:{point}:0:inactive")

    def test_early_claim_identified_by_the_other_player(self):
        from mine_deliveries_tests import order, deposit
        rows = control.claims(iter([
            order(10, 7), deposit(20, 7), deposit(25, 9).replace("p1", "p2"),
            deposit(30, 7), deposit(31, 7),
            self.report(1, "stone", 43, "30,12", "10,14").split("sites=")[0] + "sites=",
            self.report(1, "stone", 43, "30,12", "12,14"),
            self.report(2, "gold", 42, "13,18", "13,25"),
        ]), stop=30)
        self.assertEqual(len(rows), 2)
        a, b = rows
        self.assertEqual(set(a), set(control.CLAIMS))
        self.assertEqual((a["distance"], a["rival_distance"]), (5, 7))
        self.assertEqual((a["reported_ms"], b["reported_ms"]), (None, 200))
        self.assertEqual((a["ordered_ms"], a["first_ms"], a["repeat_ms"]), (10, 20, 30))
        self.assertEqual((a["credited"], a["later_credited"]), (38, 19))
        self.assertEqual((b["first_ms"], b["loads"], b["later_credited"]), (None, 0, 0))

    def test_untraced_orders_and_conflicting_locations(self):
        from mine_deliveries_tests import order
        reports = [self.report(1, "gold", 42, "3,4", "0,0"),
                   self.report(2, "gold", 42, "3,4", "6,8")]
        row = control.claims([order(10, 7)] + reports, (2, 1))[1]
        self.assertEqual(row["ordered_ms"], 10)
        self.assertIsNone(row["credited"])
        for lines in (reports[:1], reports + [self.report(2, "gold", 42, "3,5", "6,8")]):
            with self.assertRaises(ValueError):
                control.claims(lines)
        with self.assertRaises(ValueError):
            control.claims(reports, (1, 1))


class PostTests(unittest.TestCase):
    def test_active_window_and_upgrade(self):
        from mine_deliveries_tests import order, deposit
        from tower_history_tests import event
        trace = [order(1, 7), deposit(2, 7),
                 event(3, "tower.claim id=10 mine=42 site=4,6 kind=gold patch=3,4 builder=20"),
                 deposit(4, 7), event(5, "tower.built id=10"), deposit(5, 7),
                 order(6, 9).replace("p1", "p2"), deposit(7, 9).replace("p1", "p2"),
                 event(8, "tower.swap old=10 new=15"), event(9, "combat hit source=15"),
                 event(10, "cp building.lost unit=b_guard_tower_copper id=15 built=1"),
                 deposit(10, 7), deposit(11, 9).replace("p1", "p2")]
        a, b = control.posts(iter(trace))
        self.assertEqual(set(a), set(control.POSTS))
        self.assertEqual((a["player"], a["collector"], a["hits"], a["last_id"]), (2, 1, 1, 15))
        self.assertEqual((a["first_repeat_ms"], a["last_repeat_ms"]), (5, 10))
        self.assertEqual((a["before"], a["during"], a["after"]), (19, 38, 0))
        self.assertEqual((b["before"], b["during"], b["after"]), (0, 0, 19))
        a, b = control.posts(trace, stop=5)
        self.assertEqual((a["during"], a["lost_ms"], b["during"]), (19, None, None))
        self.assertIsNone(control.posts(trace, stop=4)[0]["during"])
        self.assertFalse(control.posts(trace, stop=2))

    def test_ambiguous_or_incomplete_claim(self):
        from tower_history_tests import event
        order = "tower.claim id=10 mine=42 site=4,6 kind=gold"
        with self.assertRaisesRegex(ValueError, "incomplete"):
            control.posts([event(1, order)])
        with self.assertRaisesRegex(ValueError, "conflicting"):
            control.posts([event(1, order + " patch=3,4"),
                           event(2, order.replace("id=10", "id=11") + " patch=4,3")])


if __name__ == "__main__":
    unittest.main()
