"""Check reassignments against a live job, current receipt and deposit window."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import job_reassignments as jobs


def order(ms, cmd, resource=301, seat=1, ok=True):
    return f"EE-AI {ms} p{seat} next next.cmd {cmd} n=1 a={resource} b=0 first=16777351 result={'ok' if ok else 'failed'}"


def reset(ms, target=301):
    return [order(ms, "stop"), order(ms, "gather", target)]


def pay(ms):
    return f"EE-AI {ms} p1 - deposit unit=16777351 cls=32 res=3 carried=15 amount=15"


class Reassignments(unittest.TestCase):
    def test_windows_deliveries_and_target_changes(self):
        lines = [order(1, "gather"), *reset(12001), *reset(24002), pay(24003), *reset(24004),
                 *reset(24005, 305), *reset(24006, 305)]
        out = jobs.measure(lines, 1, 1000, 24005)
        self.assertEqual((out["stop_gather"], out["same"], out["rapid_unpaid"]), (4, 3, 1))
        self.assertEqual((out["workers_repeated"], out["longest"], out["last_ms"]), (1, 1, 12001))

    def test_require_actual_deposit_trace_by_cutoff(self):
        lines = [pay(2), pay(8), pay(11)]
        jobs.measure(lines, 1, 5, 10, 30)
        for seat, total in [(1, 45), (2, 30)]:
            with self.assertRaisesRegex(ValueError, "deposited"):
                jobs.measure(lines, seat, 5, 10, total)

    def test_only_consecutive_stops_and_same_worker_repeats(self):
        lines = [order(10, "gather"), order(11, "attack", seat=2), order(12, "move", ok=False)]
        for t in range(13, 18):
            lines.extend(reset(t))
        lines += [order(19, "stop"), order(20, "gather"), order(21, "repair"), *reset(22)]
        out = jobs.measure(lines, 1, 10, 22)
        self.assertEqual((out["same"], out["rapid_unpaid"], out["fourth_or_later"]), (5, 5, 2))
        self.assertEqual((out["longest"], out["worker"], out["target"]), (5, 16777351, 301))

    def test_no_link_across_a_group_order_or_reused_id(self):
        group = [
            "EE-AI 20 p1 next next.members attack ids=4c15293c units=16777365,16777351,16777217",
            "EE-AI 20 p1 next next.cmd attack n=3 a=99 b=0 first=16777365 ids=4c15293c result=ok"]
        for change in [group, ["EE-AI 20 p1 next next.death unit=citizen id=16777351"],
                       ["EE-AI 20 p1 cp unit.death unit=archer id=16777351"]]:
            lines = [order(10, "gather"), *change, *reset(30)]
            self.assertEqual(jobs.measure(lines, 1, 0, 30)["same"], 0)
        for invalid in [group[:1], group[:1] + [order(20, "build")], ["EE-AI 20 p1 next next.error bad"]]:
            with self.assertRaises(ValueError):
                jobs.measure(invalid, 1, 0, 30)


if __name__ == "__main__":
    unittest.main()
