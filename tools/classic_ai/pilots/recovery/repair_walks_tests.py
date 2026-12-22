"""Check dispatch identity, travel distance and contact cutoffs in repair reports."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import repair_walks


class RepairWalks(unittest.TestCase):
    def sample(self, *events, end=999999):
        lines = (f"EE-AI {e} | f=0 w=0 s=0 g=0 i=0\n" for e in events)
        return list(repair_walks.observe(lines, 1, end))

    @staticmethod
    def job(ms=500, worker=3, start="5,5", built=0, code="ok"):
        return (f"{ms} p1 next next.print classic_lua repair.dispatch worker={worker} source=idle from={start} "
                f"to=8 site=21,5 class=b_granary built={built}",
                f"{ms} p1 next next.cmd repair n=1 a=8 b=0 ids=dd first={worker} result={code}")

    @staticmethod
    def death(ms=20000, worker=3, x=15, age=19500, best=36):
        return (f"{ms} p1 next next.death unit=citizen id={worker} x={x} y=5 d=25 epoch=2 killer=2:spear:s hit=1000",
                f"{ms} p1 next next.print classic_lua repair.end worker={worker} source=idle to=8 age={age} "
                f"best={best} far=100")

    def test_dispatch_and_recall(self):
        rows = self.sample(*self.job(),
                           "1500 p1 next next.print classic_lua militia run citizens=1 soldiers=0 raiders=5",
                           "1500 p1 next next.cmd move n=1 a=1 b=2 ids=ee first=3 result=ok",
                           *self.death(), *self.job(21000, 9, built=1))
        self.assertEqual([r["built"] for r in rows], [0, 1])
        for k in ("dispatches", "accepted", "long_orders", "deaths", "recalled", "long_deaths", "observed", "still_far"):
            self.assertEqual(rows[0][k], 1, k)
        self.assertEqual(rows[1]["deaths"], 0)

    def test_distance_uses_death_and_closest_observation(self):
        for kwargs in ({"x": 16}, {"best": 25}):
            row, = self.sample(*self.job(), *self.death(**kwargs))
            self.assertEqual((row["observed"], row["still_far"]), (1, 0))
        row, = self.sample(*self.job(start="6,5"), *self.death())
        self.assertEqual((row["deaths"], row["long_orders"], row["long_deaths"]), (1, 0, 0))
        row, = self.sample(*self.job(), *self.death(age=19000))
        self.assertEqual((row["long_deaths"], row["observed"], row["still_far"]), (1, 0, 0))

    def test_accepted_identity_and_time(self):
        row, = self.sample(*self.job(code="refused"), *self.death(),
                           *self.job(1500, 4), *self.death(worker=5))
        self.assertEqual((row["dispatches"], row["accepted"], row["deaths"]), (2, 1, 0))
        row, = self.sample(*self.job(), *self.death(), end=19999)
        self.assertEqual(row["deaths"], 0)
        for ms, expected in [(181500, 1), (181501, 0)]:
            row, = self.sample(*self.job(), *self.death(ms=ms, age=ms - 500))
            self.assertEqual(row["deaths"], expected)

    def test_newer_assignment_supersedes_repair(self):
        row, = self.sample(*self.job(),
                           "600 p1 next next.cmd gather n=1 a=42 b=0 ids=ff first=3 result=ok",
                           *self.death())
        self.assertEqual((row["accepted"], row["deaths"]), (1, 0))


if __name__ == "__main__":
    unittest.main()
