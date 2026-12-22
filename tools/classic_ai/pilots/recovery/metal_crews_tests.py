import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import metal_crews as mc


def gather(t, site=246, result="ok"):
    return f"EE-AI {t} p1 next next.cmd gather first=7 a={site} n=1 result={result}"


def transfer(t, mine=246):
    return f"EE-AI {t} p1 next next.print classic_lua crew.demand worker=7 mine={mine} tree=325 kind=iron"


class MetalCrews(unittest.TestCase):
    def test_first_accepted_transfer_and_one_minute_cutoff(self):
        lines = [gather(1, 325), transfer(1), gather(20, 325), transfer(20, 247),
                 gather(24, 325), transfer(24), gather(60_020, 325), transfer(60_020), transfer(60_021)]
        self.assertEqual(mc.transfers(lines, 1, 20, {"246"}),
                         {"7": dict(mine="246", kind="iron", tree="325", sent_ms=24)})
        for order in [gather(25, 325), gather(24, 325, "failed"), gather(24)]:
            with self.assertRaisesRegex(ValueError, "receipt"):
                mc.transfers([order, transfer(24)], 1, 20, {"246"})

    def test_match_the_worker_before_both_runs_and_count_actual_deposits(self):
        crew = {"7": dict(mine="246")}
        log = ["EE-AI 1 p1 - deposit unit=7 res=6 amount=15",
               "EE-AI 200 p2 - deposit unit=7 res=6 amount=20",
               "EE-AI 220 p1 - deposit unit=7 res=6 carried=15 amount=19",
               "EE-AI 300100 p1 next next.death unit=citizen id=7",
               "EE-AI 300101 p1 - deposit unit=7 res=3 amount=40"]
        for previous in [gather(100), gather(60, 325), gather(50, result="failed")]:
            with self.assertRaisesRegex(ValueError, "earlier"):
                mc.follow([previous, *log], 1, 100, crew)
        got = mc.follow([gather(60), *log], 1, 100, crew)
        self.assertEqual(got["7"], dict(food=0, wood=0, stone=0, gold=0, iron=19, lost_ms=300100))
        with self.assertRaisesRegex(ValueError, "invalid deposit"):
            mc.follow([gather(60), log[3], log[2]], 1, 100, crew)


if __name__ == "__main__":
    unittest.main()
