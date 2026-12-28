"""The payroll observers must agree with the game they describe."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import labor_recovery as pay
from arrivals_tests import arrival
from workforce_balance_tests import report, receipt


def sample(ms=100):
    return (f"EE-AI {ms} p1 next next.print classic_lua labor.pay miss=25 on=1 paid=0 wait=7 room=150 "
            "sites=3 idle=2 food=1210 hold=2640 income=200 trained=0 why=reserve_food | f=1210")


class PayTests(unittest.TestCase):
    def test_first_inclusive_and_last_exclusive(self):
        rows = report(100, number=10) + [receipt(110), receipt(120, "cancel")]
        rows += ["EE-AI 150 p2 next next.cmd research a=4 result=ok",
                 "EE-AI 151 p2 next next.cmd research a=4 result=error",
                 "EE-AI 152 p2 next next.cmd research a=1300 result=ok", receipt(200)]
        rows += report(200)
        result = pay.budget(rows, 2, 100, 200)
        self.assertEqual((result["gaps"], result["missing"], result["reported"]), (1, 20, 1))
        self.assertEqual((result["orders"], result["cancels"], result["ages"], result["pay_ms"]), (1, 1, 1, 150))

    def test_copper_survey_counts_only_accepted_orders_for_the_same_player(self):
        def census(ms, epoch):
            return [row.replace("t=0 cit", f"t=0 e={epoch} cit") for row in report(ms)]

        lines = census(10, 1) + [receipt(20, result="refused"), receipt(30, unit=999)]
        lines += census(100, 2) + [receipt(110), receipt(111), receipt(112)] + census(200, 3)
        with TemporaryDirectory() as tmp:
            path = Path(tmp) / "100" / "2-origin"
            path.mkdir(parents=True)
            (path / "game.log").write_text("\n".join(lines))
            self.assertEqual(pay.survey(path), dict(seed=100, seat=2, samples=2, large=2, space_food=2, under_three=1))
            (path / "game.log").write_text("\n".join(census(100, 1)))
            self.assertEqual(pay.survey(path)["samples"], 0)
            (path / "game.log").write_text("")
            with self.assertRaises(ValueError):
                pay.survey(path)

    def test_bad_training_sites_and_duplicate_samples(self):
        self.assertEqual(list(pay.observed([sample()], 22, 2)), [])
        for rows in ([sample(), sample()], [sample().replace("idle=2", "idle=4")],
                     [sample().replace("miss=25", "miss=9")], [sample().replace("trained=0", "trained=151")]):
            with self.assertRaises(ValueError):
                list(pay.observed(rows, 22, 1))

    def test_observer_must_match_orders_ticks_and_staffing(self):
        with TemporaryDirectory() as root:
            a, b = (Path(root) / "123" / f"1-{name}" for name in ("source", "probe"))
            for path in (a, b):
                path.mkdir(parents=True)
                (path / "ticks").write_text("the same clock")
            jobs = "EE-AI 100 p1 next next.print classic_lua labor.jobs fields=7"
            order = receipt(100).replace("p2", "p1")
            (a / "game.log").write_text(order + "\n" + jobs + " | f=0\n")
            result = jobs + " | f=50\n" + sample() + "\n" + order + "\n"
            (b / "game.log").write_text(result)
            self.assertEqual(list(pay.observe(a, b))[0]["why"], "reserve_food")
            for altered in (result.replace("train ", "cancel "), result.replace("fields=7", "fields=8"),
                            result.replace("p1 next next.print classic_lua labor.pay", "p2 next next.print classic_lua labor.pay")):
                (b / "game.log").write_text(altered)
                with self.assertRaises(ValueError):
                    list(pay.observe(a, b))
            (b / "game.log").write_text(result)
            (b / "ticks").write_text("changed")
            with self.assertRaises(ValueError):
                list(pay.observe(a, b))

    def test_work_before_death_and_arrivals_after_the_window(self):
        def death(uid, xy="x=50 y=51"):
            return (f"EE-AI 20 p1 next next.death unit=female_citizen id={uid} {xy} killer=2:enemy:s "
                    "doing=wood now=move foes=8/70")

        lines = [arrival(10, 7, 1), arrival(11, 8), "EE-AI 14 p1 - deposit unit=7 amount=15",
                 death(7), death(8, "x=-10000 y=-10000"), death(9), arrival(21, 10)]
        data = pay.arrivals(lines, 1, 10, 21)
        self.assertEqual((data["arrivals"], data["amount"], data["useful"]), (2, 15, 1))
        self.assertEqual((data["old_dead"], data["new_dead"], data["fast_dead"], data["dead_empty"]), (1, 1, 1, 0))
        self.assertEqual((data["hit_wood"], data["unsafe_dead"], data["wood_eight"]), (1, 1, 1))
