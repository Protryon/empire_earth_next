"""Check the scope and time boundaries of the gather reset counter."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gather_resets as g


def command(t, action="gather", target=40, worker=6, seat=2, n=1, ok="ok"):
    return (f"EE-AI {t} p{seat} next next.cmd {action} n={n} a={target} b=0 ids=00 first={worker} "
            f"result={ok} reason=none | f=0")


def sample(at, epoch=2):
    return f"EE-AI {at} p2 next next.print classic_lua t=500 e={epoch} cit=20/30"


def rows(lines):
    return list(g.observe([sample(0)]+lines))


class Resets(unittest.TestCase):
    def test_wait_for_copper_and_keep_prior_receipt(self):
        self.assertEqual(list(g.observe([sample(0, 1), command(1)])), [])
        lines = [command(20), sample(12000), command(12020, "stop"), command(12020)]
        r, = g.observe(lines)
        self.assertEqual((r["gathers"], r["stops"], r["repeats"], r["no_deposit"]), (1, 1, 1, ""))
        self.assertEqual(rows([command(1), command(12002, "stop"), command(12002)])[0]["repeats"], 0)

    def test_one_worker_one_target_and_one_update(self):
        for order in (command(20, worker=4), command(20, target=4), command(21),
                      command(20, ok="rejected"), command(20, n=2), command(20, seat=1)):
            with self.subTest(order=order):
                r, = rows([command(10), command(20, "stop"), order])
                self.assertEqual(r["repeats"], 0)
        r, = rows([command(10), command(12, "repair"), command(20, "stop"), command(20)])
        self.assertEqual(r["repeats"], 0)

    def test_deposit_between_orders_does_not_break_the_order_streak(self):
        lines = [command(1), "EE-AI 5 p2 - deposit unit=6 cls=480 res=3 amount=15"]
        for i in range(10, 60, 10):
            lines.extend((command(i, "stop"), command(i)))
        lines.append(command(60, target=41))
        r, = g.observe(lines, start=1, end=40)
        self.assertEqual((r["repeats"], r["no_deposit"], r["fourth_or_later"], r["longest"]), (4, 3, 1, 4))
        self.assertEqual((r["worker"], r["target"], r["last_ms"], r["previous_resource"]), ("6", "40", 40, 3))


if __name__ == "__main__":
    unittest.main()
