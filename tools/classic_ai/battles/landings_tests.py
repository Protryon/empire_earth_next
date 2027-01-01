"""Check independent landing counts and incomplete crossings."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import landings as l


class LandingTrial(unittest.TestCase):
    case = l.Crossing(3506, "modern", "manifest", 480)
    example = ("debugstring EE-AI 70000 p1 next next.print landing.finish result=landed "
               "ms=70000 peak=10 first=64000 last=70000 reported=14 delivered=8 left=3 "
               "other=2 aboard=0 lost=1 | f=500 w=400 s=630 g=0 i=0\n")

    def test_an_accepted_order_is_not_a_landing(self):
        row = l.score(self.case, self.example)
        self.assertEqual((row["peak"], row["reported"], row["delivered"]), (10, 14, 8))
        self.assertEqual((row["left"], row["other"], row["lost"]), (3, 2, 1))
        self.assertEqual(row["last"] - row["first"], 6000)

    def test_invalid_or_missing_trace(self):
        for trace in ("", self.example * 2, "next.error\n" + self.example,
                      self.example.replace("other=2", "other=0")):
            with self.assertRaises(ValueError):
                l.score(self.case, trace)

    def test_skip_and_timeout_are_distinct(self):
        skipped = l.score(self.case, "p1 next next.print landing.skip no_pair | f=100")
        self.assertEqual(skipped["result"], "no_pair")
        self.assertNotIn("delivered", skipped)
        timed_out = l.score(self.case, self.example.replace("landed", "timeout"))
        self.assertEqual((timed_out["result"], timed_out["delivered"]), ("timeout", 8))

    def test_rosters_fill_two_carriers(self):
        objects = l.run.spec.objects()
        for roster in l.ROSTERS:
            case = l.Crossing(3501, roster, "manifest", 480)
            s = case.settings()
            self.assertEqual(objects[s["passenger"]]["mCanEnterSeaTransports"], "1")
            self.assertEqual(s["n"] * int(objects[s["passenger"]]["mTransportSize"]),
                             s["hulls"] * int(objects[s["transport"]]["mTransportCapacity"]))


if __name__ == "__main__":
    unittest.main()
