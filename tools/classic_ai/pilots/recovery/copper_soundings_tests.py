"""Check eligible scouting orders and observations of fishing demand."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_soundings as study

READ = ("EE-AI 640 p2 next next.print classic_lua dock.demand have=9 want=2 known=7 docks=2 active=9"
        " waiting=0 free=0 idle=0 short=-1 wood=3658 price=50 pending=0 making=0 delay=0 | f=1 w=3658")
MOVE = "EE-AI 750 p2 next next.cmd move n=1 a=14 b=15 ids=d5 first=81 result=ok reason=none | f=0"
CHART = ("EE-AI 750 p2 next next.print classic_lua scout.chart id=81 from=30,15 to=14,15 town=24,20"
         " sea=3 fog=4 have=9 want=2 result=ok | f=0")


class TestSurvey(unittest.TestCase):
    def test_first_combat_hit_follows_the_explore_order(self):
        scan = ("EE-AI 750 p2 next next.print classic_lua scout.channels id=81 from=30,15 town=24,20"
                " sea=3 island=false have=9 want=2 all=18 local=5 edge=4 possible=2 spots= | f=0")
        order = MOVE.replace("move", "explore")
        hit = "EE-AI 880 p2 combat hit source=81 victim=48 owner=1 x=15 y=32 hp=8"
        line, = study.channel_receipts([scan, order, hit, hit.replace("880", "890")], 2)
        self.assertEqual((line["next_hit_ms"], line["target"]), (880, "15,32"))
        for malformed in ([scan], [scan, MOVE], [scan.replace("edge=4", "edge=10"), order]):
            with self.assertRaises(ValueError):
                list(study.channel_receipts(malformed, 2))

    def test_local_and_known(self):
        rows = list(study.reports([READ, READ.replace("640", "800").replace("want=2", "want=12")], 2, 600, 900))
        stats = study.summarize(rows, 600, 900)
        self.assertEqual((stats["peak_want"], stats["covered"], stats["first_above_ms"]), (12, 1, 800))
        self.assertIsNone(study.summarize(rows, 600, 800)["first_above_ms"])
        self.assertEqual(study.summarize(rows, 840, 950), dict(readings=0))

    def test_reject_excess_fish_and_bad_clocks(self):
        for messages in ([READ, READ], [READ.replace("want=2", "want=18")], [READ.replace("640", "910")]):
            with self.assertRaises(ValueError):
                list(study.reports(messages, 2, 600, 900))

    def test_require_the_matching_ship(self):
        self.assertEqual(list(study.navigation([MOVE, CHART], 2, 600, 900))[0][0], 750)
        for bad in (MOVE.replace("first=81", "first=12"), MOVE.replace("b=15", "b=17"), MOVE.replace("ok", "failed")):
            with self.assertRaisesRegex(ValueError, "receipt"):
                list(study.navigation([bad, CHART], 2, 600, 900))

    def test_require_eligible_coast(self):
        for change in (CHART.replace("sea=3", "sea=0"), CHART.replace("fog=4", "fog=0"),
                       CHART.replace("want=2", "want=16"), CHART.replace("24,20", "50,65")):
            with self.assertRaisesRegex(ValueError, "ineligible"):
                list(study.navigation([MOVE, change], 2, 600, 900))

    def test_one_success(self):
        with self.assertRaisesRegex(ValueError, "ineligible"):
            list(study.navigation([MOVE, CHART, MOVE, CHART], 2, 600, 900))


if __name__ == "__main__":
    unittest.main()
