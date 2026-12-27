"""Check launch, home recall and combat boundaries in the Classic raid audit."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import raid_returns


def note(t, body, seat=2):
    return f"EE-AI {t} p{seat} next next.print classic_lua {body} | f=0"


def hit(t, source=44, player=2, owner=1, x=60):
    return f"EE-AI {t} p{player} combat hit source={source} victim=33 owner={owner} x={x} y=50 hp=30"


def send():
    return [note(12, "party.sent id=6 n=2 phase=2 members=44"),
            note(12, "party.sent id=6 n=2 phase=2 members=45"),
            note(12, "army.raid sent=2 enemy=1")]


ALERT = note(20, "dispatch.defend why=hit at=48,50")
RELEASE = note(21, "dispatch.release id=6 task=raid why=home at=10,10")
DONE = note(22, "army.raid done ms=10 sent=2 back=2 why=fled task=defend")


class RaidReturns(unittest.TestCase):
    def test_window_begins_at_recall_and_outlives_party(self):
        lines = send() + [ALERT, hit(21), RELEASE, hit(21), DONE, hit(23, 45, x=61),
                          hit(24, 46), hit(25, 5, 1, 2), hit(26, 7, 1, 0),
                          note(35, "dispatch.clear"), hit(60021, 45), hit(60022)]
        row, = raid_returns.returns(iter(lines), 2, 70000)
        self.assertEqual((row["hits"], row["strikers"]), (2, 1))
        self.assertEqual((row["near_hits"], row["all_hits"], row["near_strikers"]), (2, 3, 2))
        self.assertEqual((row["enemy_hits"], row["other_hits"]), (1, 1))
        self.assertEqual((row["first_near_ms"], row["watch_ms"], row["clear_delay_ms"]), (0, 60000, 14))

    def test_area_costs_follow_the_clock_and_site_not_the_disbanded_group(self):
        friend = "EE-AI 23 p2 cp unit.death unit=archer x=60 y=50 killer=1:test:s"
        foe = "EE-AI 25 p1 cp unit.death unit=rider x=48 y=50 killer=2:test:s"
        worker = "EE-AI 24 p2 next next.death unit=citizen x=48 y=50 killer=1:test:s"
        lines = send() + [ALERT, RELEASE, DONE, friend, friend.replace("x=60", "x=61"), worker,
                          worker.replace("killer=1", "killer=-1"), foe, foe.replace("25 ", "60022 ")]
        with patch.object(raid_returns.raid, "prices", return_value={"archer": 60, "rider": 120, "citizen": 50}):
            row, = raid_returns.returns(lines, 2, 70000)
        self.assertEqual((row["near_citizens_lost"], row["near_enemy_citizens_lost"]), (1, 0))
        self.assertEqual((row["near_military_cost"], row["near_enemy_military_cost"]), (60, 120))
        self.assertEqual(row["exchange"], 0)

    def test_follow_upgrades_without_double_counting(self):
        lines = send() + [note(14, "party.swap id=6 old=44 new=61"), ALERT, RELEASE, DONE,
                          hit(23, 61), note(24, "army.swap id=9 old=61 new=62"), hit(25, 62),
                          note(26, "push.swap id=10 old=62 new=63"), hit(27, 63), hit(28, 61)]
        row, = raid_returns.returns(lines, 2, 29)
        self.assertEqual((row["near_strikers"], row["near_hits"], row["other_hits"]), (1, 3, 1))
        self.assertEqual((row["watch_ms"], row["first_near_ms"], row["clear_delay_ms"]), (8, 2, None))

    def test_untracked_early_raid_and_stalled_release(self):
        early = note(2, "dispatch.release id=2 task=raid why=home at=5,6")
        lines = [early, *send(), RELEASE.replace("why=home", "why=stalled"), DONE]
        row, = raid_returns.returns(lines, 2, 30)
        self.assertEqual(row["recall"], "stalled")
        self.assertNotIn("watch_ms", row)

    def test_two_seats_and_an_ordinary_return(self):
        row, = raid_returns.returns(send() + [RELEASE.replace("p2 ", "p1 "), DONE], 2, 30)
        self.assertIsNone(row["recall"])
        self.assertEqual(row["exchange"], 0)

    def test_reject_unmatched_or_duplicate_messages(self):
        for extra in ([RELEASE], [ALERT, ALERT], [note(20, "dispatch.clear")],
                      [ALERT, RELEASE, RELEASE], [ALERT, RELEASE.replace("id=6", "id=7")],
                      [ALERT, DONE, note(40, "dispatch.release id=6 task=raid why=home")]):
            with self.subTest(extra=extra), self.assertRaises(ValueError):
                list(raid_returns.returns(send() + extra, 2, 90))


if __name__ == "__main__":
    unittest.main()
