import unittest
import ferries


def replay(*messages):
    yield "EE-GAME 0 p0 start seed=31"
    for msg in messages:
        yield "EE-AI " + msg + " | f=27"


START = "100 p1 next next.print classic_lua ferry.start n=2 to=3,4 ship=11 kind=iron patch=30 jobs=2"
LAND = "200 p1 next next.print classic_lua ferry.landed n=2 working=1 patch=30 ids=7,8"
END = "600200 p1 sample epoch=3"


class Ferries(unittest.TestCase):
    def test_receipts_by_worker_and_window(self):
        a, b = ferries.rows(replay(
            START, "150 p1 - deposit unit=7 amount=8 res=2", LAND,
            "201 p2 - deposit unit=7 amount=100 res=6",
            "501 p1 - deposit unit=7 amount=15 res=6",
            "300200 p1 - deposit unit=7 amount=5 res=5",
            "300201 p1 - deposit unit=7 amount=11 res=2",
            "599000 p1 next next.death unit=citizen id=7 killer=2:ship:s", END))
        self.assertEqual((a["worker"], a["first_ms"], a["seed"]), ("7", 501, "31"))
        self.assertEqual((a["metal_5"], a["requested_5"], a["credited_10"]), (20, 15, 31))
        self.assertEqual((a["death_5"], a["death_10"]), (0, 1))
        self.assertEqual(b["credited_10"], 0)
        self.assertIsNone(b["first_ms"])

    def test_absent_trace_and_incomplete_window(self):
        a, b = ferries.rows(replay(
            START, LAND, "500 p1 next next.cmd explore first=7 n=1 result=ok",
            "501 p1 next next.cmd explore first=8 n=1 result=blocked",
            "550 p1 next next.death unit=citizen id=7 killer=-1:-:-",
            "300200 p1 sample epoch=3"))
        self.assertEqual((a["explore_5"], b["explore_5"], a["death_5"]), (1, 0, 0))
        self.assertIsNone(a["death_10"])
        self.assertIsNone(a["credited_5"])

    def test_follow_up_stops_on_next_landing(self):
        a, b, c = ferries.rows(replay(
            "1 p1 cp start exp=,deposits,spending,", START, LAND, START.replace('100 ', '410 '),
            "500 p1 next next.print classic_lua ferry.landed n=1 ids=7",
            "700 p1 - deposit unit=7 amount=10 res=6", END))
        self.assertEqual((a["next_ms"], a["observed_5"]), (500, 0))
        self.assertIsNone(a["credited_5"])
        self.assertEqual((b["credited_5"], c["credited_5"]), (0, 10))

    def test_traced_player_without_receipts(self):
        a, b = ferries.rows(replay("1 p1 cp start exp=,deposits,", START, LAND, END))
        self.assertEqual((a["credited_10"], b["metal_5"]), (0, 0))

    def test_older_logs_and_aborts(self):
        self.assertEqual(list(ferries.rows(replay(
            START, "150 p1 next next.print classic_lua ferry.aborted why=peace",
            START, "200 p1 next next.print classic_lua ferry.landed n=2", END))), [])

    def test_malformed_roster(self):
        for value in ("7,7", "8"):
            with self.assertRaises(ValueError):
                list(ferries.rows(replay(START, LAND.replace("7,8", value), END)))


if __name__ == "__main__":
    unittest.main()
