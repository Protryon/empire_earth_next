"""Regression cases for idle producers and alternative soldiers."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import force_supply as supply


class Alternative(unittest.TestCase):
    demand = ("EE-AI 7000 p1 next next.print classic_lua forces.supply epoch=3 size=1 queued=0 threat=28906 "
              "strength=3720 share=1000 goal=3168/0/0/1650/1650 stock=4126/4223/12/1200/1733 rate=182/161/4/75/85 "
              "options=2")
    option = "EE-AI 7000 p1 next next.print classic_lua forces.options "
    gold = option + "start=1 choices=archer:37:3:3:1:1:0:0/40/0/30/0"
    iron = option + "start=2 choices=sword:0:2:2:1:1:1:30/0/0/0/30"
    view = "EE-AI 6000 p1 next next.view epoch=3 army=0/0 threat=42"
    order = "EE-AI 7000 p1 next next.print classic_lua forces.order class=sword army=1 waiting=37 threat=28906 price=60"
    train = "EE-AI 8026 p1 next next.cmd train a=3003 n=1 result=ok"

    def count(self, *rows):
        return supply.summary(supply.options(rows, 1, 7000))

    def test_bottleneck(self):
        counts = self.count(self.demand, self.gold, self.iron, self.demand.replace("7000", "7001"))
        self.assertEqual((counts["alternative"], counts["weak"], counts["all_gold"]), (1, 1, 1))
        self.assertEqual(counts["requests"], 37)
        self.assertEqual(counts["available"], "sword=1")
        counts = self.count(self.demand.replace("threat=28906", "threat=0"), self.gold, self.iron)
        self.assertEqual((counts["alternative"], counts["weak"]), (1, 0))

    def test_replacement_time(self):
        units = [dict(name="bow", cost=[0, 40, 0, 30, 0]), dict(name="blade", cost=[30, 0, 0, 0, 30])]
        self.assertEqual(supply.replacement_choice(units, [120, 160, 0, 100, 0]), ("blade", "bow"))
        self.assertEqual(supply.replacement_choice(units, [120, 160, 0, 100, 60]), ("blade", "bow"))
        self.assertEqual(supply.replacement_choice(units, [120, 160, 0, 100, 100]), ("blade", "blade"))
        self.assertEqual(supply.replacement_choice(units, [0] * 5), ("blade", "blade"))

    def test_already_requested_or_busy(self):
        counts = self.count(self.demand, self.gold, self.iron.replace(":0:", ":1:"))
        self.assertEqual((counts["requested_in_budget"], counts["alternative"]), (1, 0))
        for iron in ("0:2:0:1:1:1", "0:2:2:0:1:1", "0:2:2:1:0:1", "0:2:2:1:1:0"):
            counts = self.count(self.demand, self.gold, self.iron.replace("0:2:2:1:1:1", iron))
            self.assertEqual(counts["alternative"], 0)
        counts = self.count(self.demand.replace("queued=0", "queued=1"), self.gold, self.iron)
        self.assertEqual(counts["no_training"], 0)

    def test_reject_incomplete_or_duplicate_options(self):
        for lines in ([self.demand, self.gold], [self.demand, self.iron, self.gold],
                      [self.demand, self.gold, self.iron.replace("sword", "archer")],
                      [self.demand, self.gold, self.iron.replace("7000", "6999")],
                      [self.demand, self.gold, self.iron.replace("0:2:2", "0:2:5")],
                      [self.demand, self.gold, self.iron[:-2]]):
            with self.assertRaises(ValueError):
                self.count(*lines)

    def test_standing_guard(self):
        def check(size, allow_idle=False):
            order = self.order.replace("threat=28906", "threat=0").replace("army=1", f"army={size}")
            return supply.requests([self.view, order, self.train], 1, 10000, {"3003": "sword"}, allow_idle)
        with self.assertRaises(ValueError):
            check(0)
        with self.assertRaises(ValueError):
            check(6, True)
        self.assertEqual(check(5, True)["followed"], 1)

    def test_complete_pair(self):
        with TemporaryDirectory() as tmp:
            before, after, positions = (Path(tmp) / name for name in ("before", "after", "positions.csv"))
            for folder, lines in ((before, [self.view]), (after, [self.view, self.order, self.train])):
                (folder / "7").mkdir(parents=True)
                (folder / "7/game.log").write_text("\n".join(lines))
            def read(change):
                positions.write_text("seed,policy,seat,last_sample_ms,first_changed_tick_ms\n"
                                     f"7,control,1,9000,{change}\n7,after,1,9000,{change}\n")
                return list(supply.full_games(positions, before, after, {"3003": "sword"}))
            old, trial = read(8400)
            self.assertEqual((old["decisions"], trial["followed"]), (0, 1))
            with self.assertRaises(ValueError):
                read(6000)

    def test_acceptance(self):
        def counts(*commands):
            return supply.requests([self.view, self.order, *commands], 1, 10000, {"3003": "sword"})
        report = counts(self.train, self.train)
        self.assertEqual((report["decisions"], report["followed"], report["exposed"]), (1, 1, 1))
        for a, b in (("p1", "p2"), ("8026", "9001"), ("8026", "7000"), ("3003", "3004"), ("ok", "denied")):
            self.assertEqual(counts(self.train.replace(a, b))["followed"], 0)


if __name__ == "__main__":
    unittest.main()
