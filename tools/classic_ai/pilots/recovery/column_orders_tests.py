"""The requested size, the recruitment queue and the roster are different observations."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from column_orders import columns


def line(ms, event, seat=2):
    return f"EE-AI {ms} p{seat} next next.print classic_lua {event} | f=220 w=120"


ORDER = "army.attack id=5 kind=0 mission=2 target=1 size=50 held=4 slots=46"


class TestColumns(unittest.TestCase):
    def test_guard_recall_after_release(self):
        rows = columns([
            line(0, ORDER),
            line(10, "strategy.complete id=5 ready=22 add=8 need=30 guard=13"),
            line(11, "army.pair id=5 n=30 need=gun guns=1"),
            line(12, "army.wait_gun id=5 ready=30 guns=1 need=gun reason=paid"),
            line(50, "army.release id=5 filled=31 cancelled=23"),
            line(50, "strategy.cancel id=5 have=31 need=12 why=home"),
        ], 2)
        self.assertEqual(len(rows), 1)
        c = rows[0]
        self.assertEqual((c["requested"], c["held"], c["slots"]), (50, 4, 46))
        self.assertEqual((c["transferred"], c["guard"], c["wait_gun_ms"]), (8, 13, 11))
        self.assertEqual((c["released_units"], c["state"], c["soldiers"]), (31, "home", None))

    def test_only_this_players_land_attacks(self):
        parts = [line(1, ORDER, 1), line(5, ORDER + " navy"), line(8, ORDER + " air"),
                 line(10, ORDER), line(40, "army.release id=5 filled=20 cancelled=30"),
                 line(41, "army.march id=5 at=1 n=19"), line(41, "army.march id=5 at=7 n=19")]
        opened = columns(parts, 2, stop=40)
        self.assertEqual(len(opened), 1)
        self.assertEqual((opened[0]["state"], opened[0]["march_ms"]), ("open", None))
        sent = columns(parts, 2)[0]
        self.assertEqual((sent["state"], sent["march_ms"], sent["soldiers"]), ("sent", 41, 19))
        self.assertFalse(columns(parts[4:], 2))
        with self.assertRaises(ValueError):
            columns(parts + [line(100, ORDER)], 2)

    def test_returns_are_orders(self):
        def task(ms, x):
            return line(ms, f"army.task id=5 mission=2 territory at={x},25 units=14")

        c = columns([line(1, ORDER), task(200, 18), task(500, 30), task(15500, 18),
                     task(30501, 30), task(31000, 25)], 2)[0]
        self.assertEqual(c["first_goal"], "18,25")
        self.assertEqual((c["orders"], c["rapid"], c["returns"]), (5, 2, 1))


if __name__ == "__main__":
    unittest.main()
