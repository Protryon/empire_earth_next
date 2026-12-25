"""Check the observed roster against the issued orders and following combat."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_parties as p


def note(body, ms=10):
    return f"EE-AI {ms} p1 next next.print classic_lua {body}"


class Dispatch(unittest.TestCase):
    def setUp(self):
        self.raid = [
            note("fort.detail kind=raid n=3 total=5 guns=1 free=1 at=50,25"),
            note("party.sent id=8 n=2 members=73"),
            note("party.sent id=8 n=2 members=81"),
            note("army.raid sent=3 enemy=2 town=50,25 pool=2"),
        ]

    def test_stale_count_different_objective_and_upgraded_attacker(self):
        rows, plans = p.parties(iter(self.raid + [
            note("fort.intent size=25 guns=0", 11),
            note("group next id=8 task=raid to=5,6", 12),
            note("party.swap id=8 old=73 new=99", 13),
            note("group next id=8 task=raid to=50,37", 14),
            "EE-AI 15 p1 combat hit source=99 owner=2 victim=91 x=50 y=38 hp=12",
            "EE-AI 16 p1 combat hit source=81 owner=2 victim=92 x=50 y=37 hp=10",
            "EE-AI 16 p2 combat hit source=99 owner=1 victim=77 x=50 y=37 hp=100",
            "EE-AI 17 p2 cp unit.death id=81 killer=1:b_guard_tower_bronze:s",
            "EE-AI 18 p1 cp unit.death id=99 killer=2:b_guard_tower_bronze:s",
            note("army.raid done sent=3 back=1", 20),
            "EE-AI 20 p1 cp unit.death id=81 killer=2:b_guard_tower_bronze:s",
        ]), 1, 40)
        self.assertEqual(plans, [dict(ms=11, size="25", guns="0")])
        row, = rows
        self.assertEqual((row["accepted"], row["n"], row["observed"]), (2, "3", 10))
        self.assertEqual((row["first_inside"], row["orders"], row["inside"]), (0, 2, 1))
        self.assertEqual((row["dead"], row["by_tower"], row["dealt"], row["town"]), (1, 1, 22, 10))

    def test_push_uses_the_departure_destination_and_expires(self):
        row, = p.parties([
            note("fort.detail kind=push n=1 total=3 guns=0 free=0 at=-1,-1"),
            note("push.sent id=7 n=1 members=76"),
            note("army.push sent=1 at=55,56"),
            "EE-AI 300010 p1 cp unit.death id=76 killer=2:b_guard_tower_bronze:s",
        ], 1, 300011)[0]
        self.assertEqual((row["observed"], row["first_x"], row["first_inside"], row["dead"]),
                         (300000, 55, 0, 0))

    def test_reject_bad_roster_and_unmatched_commands(self):
        for old, new in [("81", "73"), ("81", "-"), ("sent=3", "sent=2"), ("free=1", "free=0"),
                         ("n=2 members=73", "n=3 members=73"), ("id=8 n=2 members=81", "id=9 n=2 members=81")]:
            with self.subTest(new=new), self.assertRaises(ValueError):
                p.parties([s.replace(old, new) for s in self.raid], 1, 30)
        for rows in [self.raid[:-1], self.raid[0:1]+self.raid,
                     self.raid+[note("party.swap id=8 old=75 new=93", 14)]]:
            with self.assertRaises(ValueError):
                p.parties(rows, 1, 30)

    def test_only_sent_and_charged_losses_move(self):
        groups, _ = p.parties(self.raid, 1, 32)
        old = [self.raid[-1], "EE-AI 11 p1 next next.print group id=8 task=raid lost=2",
               "EE-AI 11 p1 next next.print group id=6 task=defend lost=3",
               note("army.raid done sent=3 back=1", 21)]
        new = [old[0].replace("sent=3", "sent=2"), old[1].replace("lost=2", "lost=1"),
               old[2].replace("lost=3", "lost=4"), old[3].replace("sent=3", "sent=2")]
        self.assertEqual(p.corrections(old, new, 1, groups), dict(corrected=1, sent_lines=2, loss_lines=2))
        for a, b in (("back=1", "back=2"), ("p1", "p2"), ("lost=4", "lost=2"), ("task=raid", "task=attack")):
            with self.assertRaises(ValueError):
                p.corrections(old, [s.replace(a, b) for s in new], 1, groups)
        with self.assertRaises(ValueError):
            p.corrections(old, old, 1, groups)

    def test_reserving_two_living_members_can_change_the_move(self):
        def march(n, members):
            return iter([f"EE-AI 10 p1 next next.cmd move n={n} a=4 b=5 ids=aa{n} first=73 result=ok reason=none",
                         note(f"party.sent id=8 n={n} members={members}"), note(f"army.raid sent={n}")])

        def check(new, tick=11):
            change = dict(order_ms=10, opponent_ms=None, tick_ms=tick)
            groups = [dict(ms=10, group="8", kind="raid", n="3", accepted=3, total="5")]
            return p.smaller_raid(march(3, "73,81,91"), new, 1, groups, change)

        self.assertEqual(check(march(2, "73,81"))["after"], 2)
        for members, tick in (("73,81", 9), ("73,91", 11), ("73,81", None)):
            with self.assertRaises(ValueError):
                check(march(2, members), tick)


if __name__ == "__main__":
    unittest.main()
