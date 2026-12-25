"""Checks for the first stop skipped after a militia retreat."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_return_job as jobs


def event(ms, detail, seat=1):
    return f"EE-AI {ms} p{seat} {detail} | f=1 w=2 s=3 g=4 i=5"


def order(ms, action, target=0, result="ok"):
    return event(ms, f"next next.cmd {action} n=1 a={target} b=9 ids=dd first=1 result={result}")


def offer(ms, age=19_000, have=5):
    return event(ms, f"next next.print classic_lua return.job worker=1 resource=wood since={age} have={have} want=3")


def credit(ms, amount, unit=1):
    return event(ms, f"- deposit unit={unit} res=3 amount={amount}")


START = [
    event(1000, "next next.print classic_lua militia run citizens=1 soldiers=0 raiders=4"),
    order(1000, "move", 8), order(8000, "gather", 42), order(9000, "gather", 50, "failed"),
]
HOME = dict(seed=7, seat=1, offset=0, sample_ms=330_000, policy="home", roll_ms="500", draws="0")
TRIAL = HOME | dict(policy="resumejob", order_ms="20000", original="stop n=1 first=1 result=ok |",
                    opponent_ms="", tick_ms="20000")


class JobTests(unittest.TestCase):
    def test_cutter_needs_a_prior_stop_and_the_same_tree(self):
        note = event(30_000, "next next.print classic_lua return.tree worker=1 tree=42 since=10000 have=8 want=5")
        case, = jobs.offers([note], 1, 500, 30_000, tree=True)
        self.assertEqual((case["resource"], case["repeated_ms"]), ("wood", 20_000))
        line = order(20_000, "gather", 42)
        history = [order(8_000, "gather", 42), order(20_000, "stop"), line, credit(21_000, 5)]
        row = jobs.follow(history, HOME, case)
        self.assertEqual((row["prior_action"], row["target"], row["prior_credit"]), ("gather", 42, 5))
        for seq in ([line], [order(19_999, "stop"), line], history + [order(29_000, "move", 42)],
                    [order(20_000, "stop"), order(20_000, "gather", 52)]):
            with self.assertRaises(ValueError):
                jobs.follow(seq, HOME, case)

    def test_timing_and_overstaffing(self):
        lines = [offer(1000).replace("p1", "p2"), offer(20_000), offer(500_000)]
        case, = jobs.offers(lines, 1, 500, 20_000)
        self.assertEqual(case["withdrawn"], 1000)
        self.assertEqual(case["resource"], "wood")
        for line in (offer(20_000, age=120_000), offer(20_000, have=4), offer(499, age=10)):
            with self.assertRaises(ValueError):
                list(jobs.offers([line], 1, 500, 20_000))

    def test_worker_and_seat_receipts(self):
        case, = jobs.offers([offer(20_000)], 1, 500, 20_000)
        lines = START + [credit(1000, 25), credit(20_000, 10), order(20_000, "stop"),
                         order(20_000, "gather", 42), credit(50_000, 2, 2),
                         credit(60_000, 200).replace("p1", "p2"), credit(140_000, 15),
                         credit(320_000, 10), credit(320_001, 15)]
        v = jobs.follow(lines, HOME, case)
        self.assertEqual((v["prior_credit"], v["worker_2m"], v["worker_5m"]), (10, 15, 25))
        self.assertEqual((v["delivered"], v["wood"], v["first_return_ms"]), (27, 27, 120_000))
        self.assertEqual((v["target"], v["stop_at"], v["same_target"]), (42, 1, 1))
        v = jobs.follow(lines, HOME | dict(sample_ms=60_000), case)
        self.assertEqual((v["window_ms"], v["worker_5m"], v["delivered"]), (40_000, 0, 2))
        with self.assertRaises(ValueError):
            jobs.follow(lines, HOME, case | dict(withdrawn=999))

    def test_require_same_worker_before_first_action(self):
        def run(normal, changed, row=TRIAL):
            with patch.object(jobs.log, "path_lines", side_effect=[changed, normal]):
                return list(jobs.paired(Path("bank"), [HOME, row], "resumejob"))
        old = START + [order(20_000, "stop"), order(20_000, "gather", 55)]
        new = START + [offer(20_000), offer(25_000, age=24_000)]
        a, b = run(old, new)
        self.assertEqual((a["reassigned"], a["same_target"], b["skips"]), (55, 0, 2))
        self.assertEqual((a["stop_at"], b["stop_at"]), (1, 0))
        for normal, changed, row in (
                (old, new, TRIAL | dict(opponent_ms="19999")),
                (old, new, TRIAL | dict(draws="1")),
                (old, new, TRIAL | dict(order_ms="21000")),
                (old, START, TRIAL), (old, new + [order(20_000, "stop")], TRIAL),
                (old, START + [order(10_000, "gather", 54), offer(20_000)], TRIAL)):
            with self.assertRaises(ValueError):
                run(normal, changed, row)


if __name__ == "__main__":
    unittest.main()
