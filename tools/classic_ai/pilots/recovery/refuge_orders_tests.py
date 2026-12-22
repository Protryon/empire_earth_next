import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import refuge_orders as orders
import retreat_audit


def log(worker, site, changed):
    digest = retreat_audit.fingerprint([worker])
    return "\n".join([
        *([f"EE-AI 100 p2 next next.print classic_lua militia.refuge n=1 from=3,5 to={site},5 id=9"]
          if changed else []),
        "EE-AI 100 p2 next next.print classic_lua militia run citizens=1 soldiers=2 raiders=4",
        f"EE-AI 100 p2 next next.cmd move n=1 a={site} b=5 ids={digest} first={worker} result=ok",
        f"EE-AI 102 p2 - deposit unit={worker} amount=10",
        f"EE-AI 300101 p2 next next.death unit=citizen id={worker}",
    ]) + "\n"


class RefugeOrders(unittest.TestCase):
    def test_an_order_is_not_a_delivery(self):
        lines = [
            "EE-AI 110 p2 next next.cmd gather n=1 a=40 b=0 first=7 result=ok",
            "EE-AI 111 p2 next next.cmd repair n=1 a=50 b=0 first=8 result=ok",
            "EE-AI 120 p2 next next.print classic_lua militia run citizens=1",
            "EE-AI 120 p2 next next.cmd move n=1 a=60 b=5 first=7 result=ok",
            "EE-AI 130 p2 - deposit unit=7 amount=0",
            "EE-AI 140 p2 - deposit unit=9 amount=1",
            "EE-AI 150 p2 next next.death unit=citizen id=10",
            "EE-AI 61000 p2 next next.cmd gather n=1 a=40 b=0 first=11 result=ok",
        ]
        self.assertEqual(orders.return_to_work(lines, 2, 100, 63000, [7, 8, 9, 10, 11, 12]), dict(
            again=1, job=3, job_by_minute=2, alive_unpaid=4, unpaid_gather=2,
            unpaid_other_job=1, unpaid_moved_again=1))
        short = orders.return_to_work(lines, 2, 100, 140, [7, 8, 9, 10, 11, 12])
        self.assertIsNone(short["job_by_minute"])
        self.assertEqual(short["alive_unpaid"], 5)

    def compare(self, trial, tick=101):
        case = dict(seed=100, seat=2, policy="test", start_ms=0, end_ms=400000)
        with tempfile.TemporaryDirectory() as temp:
            a, b = Path(temp) / "original", Path(temp) / "redirect"
            a.write_text(log(7, 3, False))
            b.write_text(trial)
            return list(orders.compared(case, [a, b], tick))

    def test_five_minute_followup_on_the_same_workers(self):
        old, new = self.compare(log(7, 8, True))
        self.assertEqual((old["destination"], new["destination"]), ("3,5", "8,5"))
        self.assertEqual((old["redirects"], new["redirects"]), (0, 1))
        self.assertEqual((old["group_lost"], new["group_paid"], new["group_deposit"]), (0, 1, 10))

    def test_identical_games(self):
        a, b = self.compare(log(7, 3, False), None)
        self.assertIsNone(a["workers"])
        self.assertIsNone(b["first_minute_lost"])

    def test_record_delayed_or_identical_ticks_separately_from_receipts(self):
        for tick in (200_000, None):
            _, b = self.compare(log(7, 8, True), tick)
            self.assertEqual((b["decision_ms"], b["changed_ms"]), (100, tick))

    def test_decisions_after_the_paired_cutoff_are_out_of_scope(self):
        late = log(7, 3, False) + log(7, 8, True).replace("EE-AI 100 ", "EE-AI 400001 ")
        _, b = self.compare(late, 400030)
        self.assertIsNone(b["decision_ms"])
        self.assertEqual(b["redirects"], 0)

    def test_first_change_must_be_the_intended_move(self):
        before = [(30, "train n=1")]
        after = [(30, "train n=2")]
        with self.assertRaisesRegex(ValueError, "first changed command"):
            orders.check_command(before, after, 100, {"from": "3,5", "to": "8,5"})

    def test_no_credit_without_a_changed_destination_and_matching_group(self):
        for worker, goal, time in [(8, 5, 101), (7, 3, 101), (7, 8, 99)]:
            with self.subTest(worker=worker, goal=goal, time=time), self.assertRaises(ValueError):
                self.compare(log(worker, goal, True), time)


if __name__ == "__main__":
    unittest.main()
