"""Hold the opening and the spending clock fixed across fishing trials."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_invest as invest


def receipt(event="extra", ms=4500, fields="have=5 want=6 idle=0 short=3 wood=320 price=50 working=42"):
    return f"EE-AI {ms} p2 next next.print classic_lua dock.{event} {fields} | f=78 w=320"


def read(*lines, policy="busy"):
    return list(invest.notices(lines, 2, policy, 1200, 95_000))


class TestInvest(unittest.TestCase):
    def test_other_seat_cannot_activate_this_rule(self):
        self.assertEqual(read(receipt().replace("p2", "p1")), [])

    def test_do_not_issue_a_second_request_during_ordinary_demand(self):
        for arm in ("busy", "oars"):
            with self.assertRaisesRegex(ValueError, "ordinary demand"):
                read(receipt().replace("idle=0", "idle=3"), policy=arm)

    def test_oars_needs_four_prices(self):
        line = receipt().replace("short=3", "short=-2")
        self.assertEqual(read(line, policy="oars")[0][0], 4500)
        with self.assertRaises(ValueError):
            read(line)
        with self.assertRaises(ValueError):
            read(line.replace("wood=320", "wood=199"), policy="oars")

    def test_reject_over_capacity_and_late_orders(self):
        for changed in (receipt(ms=1100), receipt(ms=96_000), receipt().replace("want=6", "want=5")):
            with self.assertRaises(ValueError):
                read(changed)

    def test_count_at_the_shared_sample(self):
        events = read(receipt(), receipt(ms=34_500))
        counts = invest.checks(events, dict(sample_ms=5000, order_ms=4600))
        self.assertEqual(counts["extra_requests"], 1)
        self.assertEqual(counts["first_action_ms"], 4500)

    def test_reject_early_repeat(self):
        with self.assertRaisesRegex(ValueError, "too early"):
            invest.checks(read(receipt(), receipt(ms=34_499)), dict(sample_ms=85_000))

    def test_check_both_players_and_world(self):
        for k in ("order_ms", "opponent_ms", "tick_ms"):
            with self.assertRaisesRegex(ValueError, "diverged"):
                invest.checks(read(receipt()), {k: 4400, "sample_ms": 45_000})
            with self.assertRaisesRegex(ValueError, "diverged"):
                invest.checks([], {k: 5400, "sample_ms": 45_000})

    def test_distinguish_producer_filters(self):
        wait = receipt("wait", fields="dock=27 pos=41,22 threat=recent class=Fishing n=1")
        reopen = receipt("reopen", 4900, "dock=27 ms=400")
        excluded = read(wait, reopen, wait.replace("4500", "5100"), policy="porthold")
        stats = invest.checks(excluded, dict(sample_ms=10_000))
        self.assertEqual((stats["exclusions"], stats["excluded_docks"], stats["reopens"]), (2, 1, 1))
        with self.assertRaisesRegex(ValueError, "danger"):
            read(wait, policy="portfire")
        self.assertEqual(len(read(wait.replace("recent", "42"), policy="portfire")), 1)
        with self.assertRaisesRegex(ValueError, "no earlier"):
            invest.checks(read(reopen, policy="porthold"), dict(sample_ms=10_000))


if __name__ == "__main__":
    unittest.main()
