"""Check experimental lobbies, matched passenger counts and independent scoring."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import waves


def message(msg):
    return f"debugstring EE-AI 50000 p1 next next.print wave.{msg} | f=15000\n"


class WaveTests(unittest.TestCase):
    case = waves.Wave(3501, 50, "mixed", "fighters", "carrier")
    finish = message("finish result=partial ms=100000 sea=landed air=landed first=67000 last=98500 "
                     "peak=48 halfway=92000 landed=44 assembled=40 lost=3 home=2 other=1 aboard=0 "
                     "ships_lost=1 aircraft_lost=2 deployed=4 escorts_lost=3 carrier_lost=1")
    ready = message("defense ready") + message("patrol ready")

    def test_same_force(self):
        for n in (14, 50):
            for mode in waves.ROUTES:
                case = waves.Wave(3501, n, mode, "none", "none")
                s = case.settings()
                self.assertEqual(s["n"], n)
                a, b = s["by_sea"], n-s["by_sea"]
                self.assertTrue((s["vessels"]-1)*7 < a <= s["vessels"]*7)
                self.assertTrue((s["hulls"]-1)*5 < b <= s["hulls"]*5)
                self.assertEqual(s["vessels"] > 0, mode != "air")
                self.assertEqual(s["hulls"] > 0, mode != "sea")
                self.assertLess(s["wait"] + 503000, case.seconds*1000)

    def test_defenders_must_show_up(self):
        for ready in ("", message("defense ready"), message("patrol ready")):
            with self.assertRaises(ValueError):
                waves.score(self.case, ready + self.finish)
        self.assertEqual(waves.score(self.case, message("skip no_pair"))["result"], "no_pair")

    def test_two_landed_tactics_can_still_lose_troops(self):
        row = waves.score(self.case, self.ready + self.finish)
        self.assertEqual((row["ships"], row["aircraft"]), (3, 6))
        self.assertEqual((row["landed"], row["assembled"], row["lost"]), (44, 40, 3))
        self.assertEqual(row["deployed"], 4)
        self.assertEqual(row["escorts_lost"], 3)

    def test_inconsistent_results(self):
        for trace in (self.finish*2, "next.error\n" + self.finish, self.finish.replace("lost=3 ", "lost=5 "),
                      self.finish.replace("assembled=40", "assembled=49"),
                      self.finish.replace("deployed=4", "deployed=2"),
                      self.finish.replace("ships_lost=1", "ships_lost=4"),
                      self.finish.replace("aircraft_lost=2", "aircraft_lost=-1")):
            with self.assertRaises(ValueError):
                waves.score(self.case, self.ready + trace)


if __name__ == "__main__":
    unittest.main()
