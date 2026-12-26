"""Verify siege observations against actual raid and army orders."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import raid_engines as engines


def note(ms, body):
    return f"EE-AI {ms} p1 next next.print classic_lua {body} | f=3 w=0 s=0 g=0 i=5"


class RaidEngines(unittest.TestCase):
    trip = dict(at_ms=1000, members=2, sent=2, duration_ms=500, flee_ms=300, own=30, foe=60, strikers=1,
                why="fled", back=2, after_citizens=0)
    launch = dict(n=2, guns=0, left=1, free=0)
    balance = dict(n=2, guns=0, near=0, committed=0, own=30, enemy=60, fixed=15, sites=1, towers=1)

    def test_armed_building_pushes_strength_over_the_strict_cutoff(self):
        for fixed, enough in ((14, 1), (15, 0), (60, 0)):
            result = engines.match(self.trip, (1000, self.launch), (1300, self.balance | dict(fixed=fixed)), [])
            self.assertEqual(result["mobile_enough"], enough)
            self.assertEqual((result["free"], result["left"]), (0, 1))
            self.assertNotIn("march_id", result)

    def test_reject_changed_order_partial_roster_and_impossible_strengths(self):
        for launch, turn in [
                ((1001, self.launch), None),
                ((1000, self.launch | dict(n=3)), None),
                ((1000, self.launch | dict(free=2)), None),
                ((1000, self.launch), None),
                ((1000, self.launch), (1200, self.balance)),
                ((1000, self.launch), (1300, self.balance | dict(enemy=33))),
                ((1000, self.launch), (1300, self.balance | dict(fixed=61))),
                ((1000, self.launch), (1300, self.balance | dict(near=1)))]:
            with self.subTest(launch=launch, turn=turn), self.assertRaises(ValueError):
                engines.match(self.trip, launch, turn, [])

    def test_nearest_march_can_be_a_previous_departure(self):
        lines = [note(900, "army.march id=7 n=2 at=1 ids=3:inf04_phalanx"),
                 note(900, "army.march id=7 n=2 at=2 ids=4:gun_siege04_catapult"),
                 note(980, "army.march id=8 n=1 at=1 ids=7:inf04_phalanx"),
                 note(990, "army.march id=9 n=2 at=1 ids=8:-,9:gun_siege04_catapult"),
                 note(1100, "army.march id=10 n=1 at=1 ids=11:gun_siege06_trebuchet")]
        columns, launches, turns = engines.departures(lines, 1)
        self.assertEqual((launches, turns), ({}, {}))
        self.assertEqual(columns, [(900, "7", 2, 1), (1100, "10", 1, 1)])
        row = engines.match(self.trip, (1000, self.launch), (1300, self.balance), columns)
        self.assertEqual((row["march_id"], row["march_delta"]), ("7", -100))
        for invalid in (lines[1:], lines[:1], lines[:2]+lines[:1],
                        [lines[0], lines[1].replace("ids=4", "ids=3")]):
            with self.assertRaises(ValueError):
                engines.departures(invalid, 1)

    def test_observer_may_only_add_the_two_markers(self):
        original = [note(10, "party.sent id=5 phase=3 n=1 members=2"),
                    note(10, "army.raid sent=1 enemy=2 town=6,5 pool=2"),
                    "EE-AI 11 p1 next next.print group flee id=5 enemy=60 own=30",
                    note(13, "army.raid done sent=1 back=1 why=fled")]
        launch = note(10, "raid.engines id=5 n=1 guns=0 left=0 free=0")
        turn = note(11, "raid.balance id=5 n=1 guns=0 near=0 committed=0 own=30 enemy=60 fixed=50 sites=1 towers=1")
        trace = [original[0], launch, original[1], turn, *original[2:]]
        with TemporaryDirectory() as folder:
            control, replay = (Path(folder)/name for name in ("control", "repeat"))
            for path in (control, replay):
                path.mkdir()
                (path/"ticks").write_text("CT same\n")
            (control/"game.log").write_text("\n".join(original)+"\n")
            (replay/"game.log").write_text("\n".join(trace)+"\n")
            data = engines.observe(control, replay, 1, 20)
            self.assertEqual(data[10, "5"]["turn"], 11)
            for bad in (original, trace+[turn], trace+[launch.replace("id=5", "id=6")], trace[:-1]):
                (replay/"game.log").write_text("\n".join(bad)+"\n")
                with self.assertRaises(ValueError):
                    engines.observe(control, replay, 1, 20)
            (replay/"ticks").write_text("CT different\n")
            with self.assertRaisesRegex(ValueError, "ticks"):
                engines.observe(control, replay, 1, 20)


if __name__ == "__main__":
    unittest.main()
