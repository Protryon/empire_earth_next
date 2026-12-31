"""Check roster membership, observation limits and repeat assignments."""
import sys
from pathlib import Path
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from released_raids import held, released


def note(ms, body):
    return f"EE-AI {ms} p3 next next.print classic_lua {body} | f=0"


def loss(ms, uid, killer="2:b_guard_tower_bronze:t"):
    return f"EE-AI {ms} p3 cp unit.death unit=inf06_pikeman id={uid} killer={killer} goal=attack"


def origin():
    return [note(10, "party.sent id=4 n=2 phase=5 members=60"),
            note(10, "party.sent id=4 n=2 phase=5 members=61"),
            note(10, "army.raid sent=2 enemy=2"),
            note(20, "army.raid escape id=4 units=2"),
            note(22, "group id=4 task=retreat x=3 y=4 tx=0 ty=0")]


def done(n=2):
    return note(30, f"army.raid done ms=20 sent=2 back={n} task=retreat why=fled")


class HeldRaidTests(unittest.TestCase):
    def test_death_before_release_and_after_raid(self):
        events = origin() + [
            note(23, "cover.sent id=4 n=2 phase=5 members=60"),
            note(23, "cover.sent id=4 n=2 phase=5 members=61"),
            loss(24, 60), done(1),
            note(30, "party.sent id=5 n=1 phase=5 members=61"),
            note(31, "party.swap old=61 new=81"),
            loss(33, 61), loss(33, 81)]
        row, = held(events, 3, end=150000)
        self.assertEqual((row["held_ms"], row["released_ms"], row["back"]), (23, 30, 1))
        self.assertEqual((row["lost"], row["towers"], row["held"]), (2, 2, 2))
        self.assertEqual((row["before_release"], row["after_release"], row["after_raid"]), (1, 0, 1))
        self.assertEqual(row["observed_ms"], 120000)

    def test_short_log_and_second_party(self):
        events = [note(23, "cover.sent id=4 n=1 phase=5 members=60"),
                  done(1), note(41, "cover.sent id=7 n=2 phase=6 members=61,77"),
                  loss(42, 60), loss(44, 61, "0:animal"), loss(45, 77)]
        first, second = held(events, 3)
        self.assertEqual((first["lost"], first["after_release"]), (1, 1))
        self.assertEqual((second["lost"], second["before_release"]), (1, 1))
        self.assertEqual(second["observed_ms"], 4)
        self.assertIsNone(second["released_ms"])
        self.assertEqual(list(held(events, 2)), [])
        self.assertEqual(list(held(origin() + [done()], 3)), [])

    def test_missing_or_repeated_member(self):
        event = note(23, "cover.sent id=4 n=2 phase=5 members=60")
        for events in ([event], [event, event]):
            with self.assertRaises(ValueError):
                list(held(events, 3))

    def test_elapsed_limit_and_timestamp_boundary(self):
        events = [note(50, "cover.sent id=5 n=3 phase=5 members=60,61,62"),
                  loss(120050, 61), loss(120051, 60), loss(120052, 62)]
        row, = held(events, 3)
        self.assertEqual(row["lost"], 1)
        self.assertEqual(next(held(events, 3, end=120049))["lost"], 0)


class ReleasedRaidTests(unittest.TestCase):
    def test_out_of_targets_is_a_handoff_without_a_withdrawal(self):
        log = origin()[:3] + [note(30, "army.raid done ms=20 sent=2 back=2 task=raid why=nowhere"),
                              loss(50, 60), note(60, "party.sent id=5 n=1 phase=5 members=61"),
                              loss(70, 61)]
        self.assertEqual(list(released(log, 3)), [])
        row, = released(log, 3, all_handoffs=True)
        self.assertEqual((row["task"], row["reason"], row["retreat_ms"]), ("raid", "nowhere", None))
        self.assertEqual((row["lost"], row["towers"], row["another_raid"]), (1, 1, 1))
        log.insert(3, note(30, "party.release id=4 n=2 x=3 y=4 tx=0 ty=0 members=60,61"))
        row, = released(log, 3, all_handoffs=True)
        self.assertEqual((row["roster"], row["last_distance"]), ("recorded", 5))
        self.assertEqual(list(released(log, 3)), [])

    def test_recorded_roster_replaces_the_launch_estimate(self):
        prefix = "party.release id=4 n=2 x=3 y=4 tx=6 ty=8 members="
        log = origin() + [note(30, prefix+"61"), note(30, prefix+"97"), done(),
                          loss(30, 60), loss(33, 97, "1:catapult:s")]
        item, = released(log, 3)
        self.assertEqual((item["roster"], item["tracked"], item["last_distance"]), ("recorded", 2, 5))
        self.assertEqual((item["lost"], item["towers"]), (1, 0))
        with self.assertRaisesRegex(ValueError, "incomplete release"):
            list(released(origin() + [note(30, prefix+"61"), done()], 3))

    def test_order_on_the_release_tick_and_later_swaps(self):
        log = origin() + [
            note(24, "party.swap id=4 old=61 new=65"), loss(30, 60), done(1),
            note(32, "army.roster id=9 units=65,78"), note(36, "army.swap id=9 old=65 new=76"),
            loss(37, 61), loss(38, 65), loss(39, 76), loss(40, 76)]
        item, = released(log, 3)
        self.assertEqual((item["tracked"], item["reported"], item["lost"]), (1, 1, 1))
        self.assertEqual((item["other_assignment"], item["after_assignment"]), (1, 1))
        self.assertEqual((item["last_distance"], item["observed_ms"]), (5, 10))

    def test_another_raid_stops_charging_the_previous_one(self):
        log = origin() + [done(), note(40, "party.sent id=6 n=1 phase=5 members=61"),
                          note(40, "army.raid sent=1 enemy=1"), loss(44, 61), loss(58, 60, "1:enemy:s")]
        item, = released(log, 3)
        self.assertEqual((item["another_raid"], item["lost"], item["towers"]), (1, 1, 0))

    def test_observation_limits(self):
        log = origin() + [done(), loss(60030, 60), loss(120031, 61)]
        item, = released(log, 3)
        self.assertEqual((item["lost"], item["first_minute"], item["towers"]), (1, 1, 1))
        self.assertEqual(item["observed_ms"], 120000)
        item, = released(log, 3, end=60029)
        self.assertEqual((item["observed_ms"], item["lost"]), (59999, 0))

    def test_deaths_without_an_opponent_and_incomplete_rosters(self):
        log = origin() + [done(), loss(500, 60, "-1:-:-"), loss(750, 61, "3:friendly:s")]
        item, = released(log, 3)
        self.assertEqual(item["lost"], 0)
        with self.assertRaisesRegex(ValueError, "incomplete roster"):
            list(released(log[1:], 3))
        self.assertEqual(list(released(origin(), 3)), [])


if __name__ == "__main__":
    unittest.main()
