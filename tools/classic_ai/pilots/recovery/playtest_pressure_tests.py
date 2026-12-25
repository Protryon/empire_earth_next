"""Order receipts in multiplayer playtests and self-play."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import playtest_pressure as pressure


def message(ms, body, seat=3):
    return f"EE-AI {ms} p{seat} next next.print classic_lua {body} | f=10 w=3 s=2 g=1 i=4"


def command(ms, job, a, *, b=1, first=200, n=1, result="ok", seat=3):
    return f"EE-AI {ms} p{seat} next next.cmd {job} a={a} b={b} first={first} n={n} result={result}"


def army(ms, n, threat=0):
    return f"EE-AI {ms} p3 next next.view cit=88 army={n}/562 threat={threat}"


def building(ms, site=5):
    return f"EE-AI {ms} p3 cp building.lost unit=b_barracks id={site} built=0 hp=1 x=104 y=93"


class Orders(unittest.TestCase):
    def test_one_worker_two_sites(self):
        lines = [command(1, "build", 34, b=5), command(1, "repair", 2, first=201),
                 command(1, "repair", 7, result="refused"), command(1, "repair", 3),
                 "EE-AI 25 p3 next next.death unit=citizen id=200", building(207)]
        row, = pressure.construction_orders(lines, 3)
        self.assertEqual((row["site"], row["other"], row["worker_ms"]), ("5", "3", 24))
        self.assertEqual((row["built"], row["hp"], row["y"]), (0, 1, 93))

    def test_unchanged_or_later_or_batch(self):
        lines = [command(1, "build", 34, b=5), command(1, "repair", 5),
                 command(2, "repair", 3), command(2, "move", 2, n=3),
                 command(2, "repair", 1, seat=1)]
        self.assertEqual(list(pressure.construction_orders(lines, 3)), [])

    def test_group_already_fighting_and_reassigned(self):
        lines = ["EE-AI 1 p3 next next.print group id=51 lost=4 units=27",
                 message(2, "army.aid id=51 town=8 units=27"),
                 "EE-AI 3 p3 next next.print group id=51 lost=5 units=26",
                 message(4, "army.aid id=51 town=5 units=26"),
                 "EE-AI 40 p3 next next.print group gone id=51 lost=31", building(60)]
        a, b = pressure.aid(lines, 3)
        self.assertEqual((a["end"], a["later_lost"], a["site"]), ("retasked", 1, None))
        self.assertEqual((b["end"], b["later_lost"], b["site"]), ("gone", 26, 5))

    def test_task_coordinate_is_ambiguous(self):
        lines = [message(1, "army.task id=63 mission=3 aid at=104,93 units=21"), building(4), building(5, 6)]
        row, = pressure.aid(lines, 3)
        self.assertEqual((row["at"], row["site"], row["later_lost"]), ("104,93", None, None))


class Saving(unittest.TestCase):
    names = {"1": "citizen", "2": "s02_fishing_boat_stone", "3": "inf09_grenadier", "4": "priest"}

    def test_boundaries_and_refusals(self):
        lines = [command(20, "train", 3), message(30, "epoch.advance from=8 to=9"),
                 message(35, "demand t2=9/0/0/4/4"), army(40, 64), command(50, "train", 1, b=5, n=3),
                 command(57, "train", 3, result="refused"), command(63, "train", 3, seat=1),
                 command(70, "train", 2), army(90, 2, 50), command(110, "train", 3),
                 command(111, "research", 8201), command(120, "research", 9)]
        r, = pressure.training_gaps(lines, 3, self.names)
        self.assertEqual((r["reason"], r["price"], r["duration_ms"]), ("paid", "9/0/0/4/4", 90))
        self.assertEqual((r["previous_order"], r["gap_start"], r["gap_end"]), (20, 30, 110))
        self.assertEqual((r["gap_hires"], r["boats"], r["other_trained"], r["gap_refusals"]), (3, 1, 1, 1))
        self.assertEqual((r["gap_start_army"], r["gap_end_army"], r["gap_threat"]), (64, 2, 1))

    def test_support_ends_gap(self):
        lines = [message(1, "epoch.advance from=2 to=3"), command(5, "train", 4), army(13, 44),
                 command(21, "research", 3), command(23, "train", 3)]
        r, = pressure.training_gaps(lines, 3, self.names)
        self.assertEqual((r["previous_order"], r["following_order"], r["gap_ms"]), (5, 23, 16))

    def test_unpaid_and_teardown(self):
        lines = [message(1, "epoch.advance from=3 to=4"), command(2, "research", 4, result="refused"),
                 message(11, "epoch.advance from=3 to=4"), army(20, 1), building(100)]
        a, b = pressure.training_gaps(lines, 3, self.names)
        self.assertEqual((a["reason"], a["gap_ms"], a["gap_min_army"]), ("retry", 10, None))
        self.assertEqual((b["reason"], b["gap_ms"], b["gap_min_army"]), ("end", 10, 1))
        self.assertIsNone(b["following_order"])


if __name__ == "__main__":
    unittest.main()
