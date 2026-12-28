"""Raid and dispatch clocks can disagree about why a party returned."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import raid_recalls as recalls


def note(ms, body, seat=2):
    return f"EE-AI {ms} p{seat} next next.print classic_lua {body} | f=3"


def send(ms=200000, n=2):
    return [note(ms, "party.sent id=19 n=2 phase=3 members=1,2"),
            note(ms, f"army.raid sent={n} enemy=1 pool=2 guns=1")]


def lost(ms, unit, x=1):
    return f"EE-AI {ms} p2 next next.death unit=citizen id={unit} x={x} y=2 killer=1:p:s"


class Recalls(unittest.TestCase):
    def test_home_recall_survives_a_change_to_defend(self):
        lines = [note(101, "dispatch.defend why=hit"), note(193000, "dispatch.clear"),
                 note(198000, "dispatch.clear", 1), *send(),
                 note(201000, "dispatch.defend why=hit"),
                 note(201000, "dispatch.release task=raid id=12 why=stalled"),
                 note(201000, "dispatch.release task=raid id=19 why=home"),
                 note(202000, "army.raid done back=2 task=defend why=fled"),
                 note(203000, "dispatch.release task=raid id=19 why=stalled")]
        r, = recalls.launches(lines, 2, 500000)
        self.assertEqual((r["cleared_ms"], r["alarm_ms"], r["cut_ms"]), (7000, 1000, 1000))
        self.assertEqual(r["previous_alarm_ms"], 192899)
        self.assertEqual((r["why"], r["cut"], r["guns"], r["pool"]), ("fled", "home", 1, 2))

    def test_ignore_earlier_launch_and_do_not_estimate_unseen_alarm_length(self):
        rows = list(recalls.launches([note(200000, "dispatch.clear"), *send()], 2, 400000))
        self.assertIsNone(rows[0]["previous_alarm_ms"])
        self.assertEqual(recalls.interval(rows, 200001)["parties"], 0)
        self.assertEqual(recalls.interval(rows, 200000)["delay_ms"], 0)
        with self.assertRaises(ValueError):
            list(recalls.launches([note(1, "dispatch.defend why=hit"), note(3, "dispatch.defend why=hit")], 2, 5))

    def test_full_three_minute_intervals_only(self):
        lines = [lost(19999, 3), lost(20000, 4), *send(), lost(200000, 5),
                 note(202000, "army.raid done back=2 task=raid why=nowhere"),
                 lost(203000, 6, -10000), lost(379999, 7), lost(380000, 8)]
        r, = recalls.launches(lines, 2, 380000)
        self.assertEqual((r["prior_land"], r["next_land"]), (1, 2))
        self.assertIsNone(r["cleared_ms"])
        self.assertIsNone(r["alarm_ms"])
        self.assertIsNone(r["cut"])
        r, = recalls.launches(lines, 2, 379999)
        self.assertIsNone(r["next_land"])

    def test_reject_incomplete_roster_and_repeated_recalls(self):
        for lines in (send(n=3), [*send(), note(202000, "dispatch.release task=raid id=19 why=home"),
                                   note(203000, "dispatch.release task=raid id=19 why=stalled")]):
            with self.assertRaises(ValueError):
                list(recalls.launches(lines, 2, 500000))


if __name__ == "__main__":
    unittest.main()
