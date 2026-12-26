"""Check attribution and the observation windows around a fight at a mine."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import raid_metal_supply as supply

Load = supply.mines.Load


def note(ms, body):
    return f"EE-AI {ms} p2 next next.print classic_lua {body} | f=1 w=0 s=0 g=0 i=0"


def raid(ms, group, phase=3):
    return [note(ms, f"party.sent id={group} n=2 phase={phase} members=1,2"),
            note(ms, "army.raid sent=2 enemy=1 town=3,4 pool=6")]


def strike(ms, uid=1, owner=1):
    return f"EE-AI {ms} p2 combat hit source={uid} victim=9 owner={owner} x=5 y=8 hp=3"


class MetalSupply(unittest.TestCase):
    sites = {6: ("iron", 5, 14), 5: ("gold", 5, 2)}

    def test_one_patch_per_hit_break_ties_by_patch_id(self):
        self.assertEqual(supply.near_patch(5, 8, self.sites, 6), (36, 5))
        self.assertEqual(supply.near_patch(5, 10, self.sites, 6), (16, 6))
        self.assertIsNone(supply.near_patch(5, 8, self.sites, 5))

    def test_only_match_outgoing_enemy_hits_during_a_raid(self):
        lines = [strike(4), *raid(10, 8), strike(11), strike(12, owner=2), strike(14, 3),
                 note(15, "party.swap id=8 old=1 new=12"), strike(16, 12),
                 note(20, "army.raid done sent=2 back=2 why=fled"), strike(21, 12)]
        (trip, hits), = supply.contacts(lines, 2, self.sites, 100)
        self.assertEqual((trip["group"], trip["members"]), ("8", 2))
        self.assertEqual(hits, {5: [(11, "9"), (16, "9")]})

    def test_repeat_attacks_do_not_restart_the_ten_minute_window(self):
        lines = []
        for time, group, age in [(1, 11, 2), (100, 12, 3), (300100, 13, 4), (600100, 14, 4)]:
            lines.extend(raid(time, group, age))
            lines += [strike(time + 2), note(time + 5, "army.raid done sent=2 back=2 why=fled")]
        trips, visits = supply.analyze(lines, 2, self.sites, 900000)
        self.assertEqual([t["group"] for t in trips], ["12", "13", "14"])
        self.assertEqual([t["overlapping"] for t in visits], [0, 1, 0])
        self.assertEqual(visits[0]["before_ms"], 102)
        self.assertEqual(visits[-1]["after_ms"], 299899)

    def test_credit_carryover_separately_from_new_money(self):
        reports = {6: [dict(ms=40000, workers=3, status="open"),
                       dict(ms=300000, workers=0, status="enemy"),
                       dict(ms=350000, workers=0, status="open"),
                       dict(ms=900000, workers=0, status="open")]}
        commands = {"1": [(100000, 6)], "2": [(360000, 6), (450000, 6)], "3": [(460000, 6)]}
        ours = [Load(300000, "1", "iron", 15, 6, 100000),
                Load(370000, "2", "iron", 15, 6, 360000),
                Load(600000, "2", "iron", 10, 6, 450000),
                Load(650000, "2", "iron", 20, 5, 605000)]
        theirs = [Load(t, "12", "iron", 5, 6, 0) for t in (0, 299999, 600000, 900000)]
        row = supply.outcome(reports, commands, ours, theirs, 300000, 6, 900000)
        self.assertEqual([row[k] for k in ("status", "first_open_ms", "reports")], ["enemy", 50000, 1])
        self.assertEqual([row[k] for k in ("ordered", "arrived", "twice")], [2, 1, 1])
        self.assertEqual([row[k] for k in ("first_order_ms", "first_delivery_ms")], [60000, 70000])
        self.assertEqual([row[k] for k in ("own_5", "own_10", "new_own")], [30, 10, 25])
        self.assertEqual([row[k] for k in ("before_foe", "foe_5", "foe_10")], [10, 0, 5])

    def test_a_different_order_by_the_same_worker_cannot_explain_this_load(self):
        load = Load(1000, "10", "iron", 10, 6, 900)
        with self.assertRaisesRegex(ValueError, "matching order"):
            supply.outcome({}, {"10": [(810, 6), (900, 5)]}, [load], [], 800, 6, 1000)


if __name__ == "__main__":
    unittest.main()
