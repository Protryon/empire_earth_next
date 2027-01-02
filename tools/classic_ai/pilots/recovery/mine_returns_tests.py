"""A withdrawal needs a real order, a known crew and an uncensored interval."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import mine_returns as report


class Withdrawals(unittest.TestCase):
    def test_only_enemy_kills_count_against_the_crew_in_combat(self):
        def death(ms, unit, killer, pos="x=12 y=13"):
            return ms, f"next next.death unit=citizen {pos} id={unit} killer={killer}"

        events = [death(5, 7, "2:archer:s"), death(10, 1, "2:trebuchet:s"),
                  death(11, 2, "0:res_hippopotamus:a"), death(12, 3, "-1:-:-"),
                  death(13, 4, "2:archer:s", "x=-10000 y=-10000"),
                  death(14, 8, "2:archer:s"), death(15, 5, "2:archer:s")]
        crew = {1, 2, 3, 4, 5, 7}
        report_row = report.follow(events, crew, "iron", 10, 15, opponent=2)
        self.assertEqual((report_row["dead"], report_row["killed_by_opponent"]), (4, 1))
        self.assertNotIn("killed_by_opponent", report.follow(events, crew, "iron", 10, 15))

    def test_escape_after_bombardment(self):
        events = self.moves()[:2] + [
            (12, "- next.print classic_lua mine.pull site=9 kind=stone at=6,1 gun=7 tower=10 to=6,8 ids=3,1"),
            (20, "- deposit unit=3 res=4 amount=17"),
            (21, "- deposit unit=1 res=2 amount=14"),
            (22, "- deposit unit=8 res=4 amount=30"),
            (25, "- deposit unit=1 res=4 amount=11"),
        ]
        start, data, crew = report.withdrawal(events)
        self.assertEqual((start, crew), (12, (3, 1)))
        result = report.follow(events, crew, data["kind"], start, 25)
        self.assertEqual((result["ore_payers"], result["same_ore"], result["kept_nonwood"]), (1, 17, 31))
        with self.assertRaises(ValueError):
            report.withdrawal(events[1:])

    def moves(self, ids="3,1", at=12):
        digest = report.retreat_audit.fingerprint(tuple(map(int, ids.split(","))))
        count = len(ids.split(","))
        return [(at, f"next next.members move ids={digest} units={ids}"),
                (at, f"next next.cmd move n={count} a=6 b=8 ids={digest} first=3 result=ok"),
                (at, f"next next.print classic_lua mine.leave site=12 at=25,24 to=6,8 ids={ids}")]

    def test_first_accepted_and_unaffected(self):
        a, b = self.moves(), self.moves("3", 40)[1:]
        self.assertEqual(report.withdrawal(a + b)[::2], (12, (3, 1)))
        self.assertEqual(report.withdrawal(b)[::2], (40, (3,)))
        self.assertEqual(report.withdrawal(a[:2]), (None, {}, ()))

    def test_bad_receipt(self):
        a, b, c = self.moves()
        for events in ([b, c], [a, b, (13, c[1])], [a, (12, b[1].replace("ok", "failed")), c],
                       [a, b, (12, c[1].replace("6,8", "8,6"))], [(12, a[1].replace("3,1", "1,3")), b, c],
                       [a, b, (12, "next next.cmd stop"), c], self.moves("3,3")):
            with self.subTest(events=events), self.assertRaises(ValueError):
                report.withdrawal(events)

    def test_charges_end_at_last_period_before_stop(self):
        def line(ms, seat, wood):
            costs = " ".join(f"{k}=0/1/0/0/0" for k in report.stockpiles.Spending.KINDS)
            return f"EE-AI {ms} p{seat} cp spend {costs} | f=100 w={wood} s=0 g=0 i=0"
        rows = [line(1, 2, 30), line(2, 2, 11), line(3, 1, 10), line(4, 2, 9), line(5, 2, 1)]
        balance = report.bills(rows, 2, 2, 5)
        self.assertEqual(balance, dict(bills_from=1, bills_to=4, initial_wood=30, final_wood=9, paid_wood=16))
        with self.assertRaises(ValueError):
            report.bills(rows, 2, 1, 5)
        with self.assertRaises(ValueError):
            report.bills(rows, 2, 2, 50_000)

    def test_crew_only_including_changed_jobs(self):
        events = [(ms, f"- deposit unit={unit} res={kind} amount=15") for ms, unit, kind in
                  [(9, 3, 5), (10, 1, 3), (10, 2, 5), (11, 3, 5), (12, 3, 6), (13, 3, 5), (14, 1, 5)]]
        events.append((13, "next next.death unit=citizen doing=build id=3"))
        d = report.follow(events, (1, 3), "gold", 10, 14)
        self.assertEqual((d["paid"], d["nonwood_payers"], d["ore_payers"]), (2, 1, 1))
        self.assertEqual((d["dead"], d["same_ore"], d["kept_nonwood"]), (1, 30, 45))


if __name__ == "__main__":
    unittest.main()
