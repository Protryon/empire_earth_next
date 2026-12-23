"""Checks for the Classic town attack reports."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import push_orders


def note(text, ms=100, seat=1):
    return f"EE-AI {ms} p{seat} next next.print classic_lua {text} | f=0 w=50"


def sample(**changes):
    values = dict(select=20, go=240, army=20, top=100, raid=0, epoch=3, enemy=1, ahead=0,
                  threat=0, sampson=0, guns=0, engines=0, held=0, free=0)
    values.update(changes)
    return note("push.check " + " ".join(f"{k}={v}" for k, v in values.items()))


class TownChecks(unittest.TestCase):
    def test_guards_reduce_party_below_minimum(self):
        row = push_orders.measure([sample(ahead=1, select=19), sample(ahead=1, select=16, raid=1),
                                   sample(ahead=1), sample(select=19)], 1, None)
        self.assertEqual((row["checks"], row["below_minimum"], row["one_tower"]), (4, 1, 0))

    def test_strong_enough_against_one_or_two_towers(self):
        row = push_orders.measure([sample(), sample(go=239), sample(go=440, guns=1, engines=1, held=1),
                                   sample(epoch=2, enemy=0), sample(enemy=2), sample(threat=1),
                                   sample(top=0), sample(raid=1), sample(ahead=1)], 1, 100)
        self.assertEqual((row["quiet_lead"], row["one_tower"], row["two_towers"]), (3, 2, 1))
        self.assertEqual((row["with_samson"], row["with_guns"], row["with_siege"], row["any_siege"]),
                         (0, 1, 1, 1))

    def test_cutoff_seat_and_ended_groups(self):
        row = push_orders.measure([note("army.push sent=50", 0, 2), note("army.raid sent=7"),
                                   note("army.push sent=18"), note("army.push back why=bled sent=18 alive=12"),
                                   note("army.push done sent=18 back=8 why=home"),
                                   note("army.push sent=30", 150), note("army.push done sent=30 back=20 why=nowhere", 151)],
                                  1, 150)
        self.assertEqual((row["raids"], row["pushes"], row["sent"], row["first_ms"], row["small"]), (1, 2, 48, 100, 1))
        self.assertEqual((row["retreats"], row["back_bled"], row["finished"], row["nowhere"]), (1, 1, 1, 0))
        self.assertEqual((row["finished_sent"], row["finished_left"]), (18, 8))

    def test_independent_pilot_markers(self):
        row = push_orders.measure([note("push.edge ready=400 top=100 all=800"), note("push.open n=20 guards=4")], 1, None)
        self.assertEqual((row["allowed"], row["opened"], row["pushes"], row["first_ms"]), (1, 1, 0, None))


if __name__ == "__main__":
    unittest.main()
