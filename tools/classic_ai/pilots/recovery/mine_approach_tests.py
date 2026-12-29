from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import mine_approach as check


def order(ms, worker=11, target=35):
    return f"EE-AI {ms} p1 next next.cmd gather n=1 a={target} first={worker} result=ok"


def death(ms, worker=11, unit="citizen"):
    return (f"EE-AI {ms} p1 next next.death unit={unit} id={worker} x=4 y=7 "
            "d=10 hit=100 killer=3:spear:s doing=stone")


class ApproachTests(unittest.TestCase):
    def test_last_order_before_hit_and_other_earnings(self):
        lines = [order(1), order(900, target=36), order(901, target=37),
                 "EE-AI 950 p1 - deposit unit=11 res=6 amount=15", death(1000, unit="female_citizen")]
        row, = check.losses(lines, 1, {"3"})
        self.assertEqual((row["site"], row["all_returns"], row["returned"], row["short_unpaid"]), (35, 15, 0, 1))
        lines.insert(-1, "EE-AI 980 p1 - deposit unit=11 res=4 amount=19")
        row, = check.losses(lines, 1, {"3"})
        self.assertEqual((row["returned"], row["short_unpaid"]), (19, 0))

    def test_distinct_workers_and_prior_deaths(self):
        lines = [order(1), order(2, 12), order(3, 13), order(4, 13),
                 death(500), death(700, 12), order(900, 14), death(2700, 14)]
        a, b, c = check.losses(lines, 1, {"2", "3"})
        self.assertEqual((a["crew"], b["previous"], c["previous"]), (3, 0, 2))
        self.assertEqual(len(list(check.losses(lines, 1, {"3"}, 700))), 2)

    def test_ignore_other_seats_refusals_and_incomplete_records(self):
        lines = [order(0).replace("ok", "failed"), order(10).replace("p1", "p2"),
                 death(500).replace("x=4 y=7", "x=-10000 y=-10000"), death(700)]
        row, = check.losses(lines, 1, {"3"})
        self.assertEqual((row["site"], row["short_unpaid"]), (None, 0))
        self.assertEqual(list(check.losses(lines, 1, {"2"})), [])

    def test_deadline_inclusive(self):
        for t in (180_000, 180_001):
            row, = check.losses([order(0), death(t)], 1, {"3"})
            self.assertEqual(row["short_unpaid"], int(t == 180_000))


if __name__ == "__main__":
    unittest.main()
