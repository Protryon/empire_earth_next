"""Test the timing and membership checks for the departure location report."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import staging


def assembly(time, group=4):
    start = f"EE-AI {time} p2 next next.print classic_lua army."
    place = f"staging id={group} n=4 at=1 home=10,2 wait=30780 members="
    return [start+place+"7:9:11:0:attack,8:13:14:0:move",
            start+place.replace("at=1", "at=3")+"9:10:10:99:idle,10:7:10:0:move",
            start+f"march id={group} n=4 at=1 ids=7:gun_siege04_catapult,8:pike,9:pike,10:pike",
            start+f"roster id={group} lost=0 at=2,1 units=7,8,9,10"]


def hit(ms, who=2):
    src, dst = (7, 5) if who == 2 else (5, 7)
    return f"EE-AI {ms} p{who} combat hit source={src} victim={dst} owner={3-who} x=7 y=1 hp=18 | f=0"


class Staging(unittest.TestCase):
    def test_ignores_sheltered_units_and_measures_distance(self):
        [row] = staging.positions(assembly(300), 2)
        self.assertEqual((row["wait_ms"], row["guns"], row["home_d2"]), (30780, 1, 82))
        self.assertEqual((row["outside_others"], row["closest_d2"], row["within4"], row["within8"]),
                         (2, 5, 1, 2))

    def test_roster_and_chunk_mismatch(self):
        for was, now in [("at=3 home", "at=4 home"), ("7:9:", "8:9:"),
                         ("10:7:", "11:7:"), ("at=3 home=10", "at=3 home=11")]:
            lines = [line.replace(was, now) for line in assembly(300)]
            with self.assertRaises(ValueError):
                list(staging.positions(lines, 2))
        with self.assertRaises(ValueError):
            list(staging.positions(assembly(300)[2:], 2))

    def test_second_departure_replaces_first(self):
        lines = [*assembly(300), hit(301), *assembly(310, 5), hit(310), hit(311), hit(312, 1), hit(320)]
        a, b = list(staging.outcomes(lines, 2, 320))
        self.assertEqual((a["damage"], a["observed_ms"], a["taken"]), (18, 10, 0))
        self.assertEqual((b["damage"], b["observed_ms"], b["taken"], b["fired_ms"]), (36, 10, 18, 0))
        with self.assertRaises(ValueError):
            list(staging.outcomes([*assembly(300), *assembly(300, 8), hit(301)], 2, 320))

    def test_first_five_minutes_only(self):
        death = ("EE-AI 400 p2 cp unit.death unit=gun_siege04_catapult x=1 y=7 d=8 "
                 "goal=attack killer=1:archer:s kd=3 id=7 last=5 | f=8")
        [row] = staging.outcomes([*assembly(300), hit(299), hit(350, 1), death], 2, 320000)
        self.assertEqual((row["death_ms"], row["damage"], row["taken"], row["killer"]),
                         (100, 0, 18, "1:archer:s"))
        [row] = staging.outcomes([*assembly(300), hit(300299), hit(300300)], 2, 340000)
        self.assertEqual((row["fired_ms"], row["damage"]), (299999, 18))


if __name__ == "__main__":
    unittest.main()
