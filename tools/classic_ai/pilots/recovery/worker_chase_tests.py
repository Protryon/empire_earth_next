"""Keep only the first citizen cohort, including split groups and later reassignment."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import worker_chase as c


def fight():
    return [
        "EE-AI 100 p2 - next.print classic_lua militia fight citizens=3 soldiers=0 raiders=5",
        "EE-AI 100 p2 next next.members attack ids=a76f352a units=7,8",
        "EE-AI 100 p2 next next.cmd attack n=2 ids=a76f352a first=7 a=51 b=0 result=ok",
        "EE-AI 100 p2 next next.cmd attack n=1 first=9 a=56 b=0 result=ok",
        "EE-AI 200 p2 combat hit source=7 victim=56 hp=2 owner=1",
        "EE-AI 230 p2 combat hit source=8 victim=9 hp=10 owner=2",
        "EE-AI 240 p2 combat hit source=77 victim=56 hp=8 owner=1",
        "EE-AI 250 p2 next next.members attack ids=2b8a4873 units=8,22",
        "EE-AI 250 p2 next next.cmd attack n=2 ids=2b8a4873 first=8 a=65 b=0 result=ok",
        "EE-AI 30100 p2 combat hit source=8 victim=65 hp=3 owner=1",
        "EE-AI 40000 p2 next next.death unit=citizen id=8 x=8 y=5 d=20 killer=1:b_guard_tower_paleo:t doing=fight",
        "EE-AI 40100 p2 next next.death unit=citizen id=22 x=9 y=6 d=20 killer=1:b_guard_tower_paleo:t doing=move",
        "EE-AI 40200 p2 next next.cmd gather n=1 first=7 a=125 result=refused",
        "EE-AI 65100 p2 next next.cmd gather n=1 first=7 a=125 result=ok",
        "EE-AI 66100 p2 - deposit unit=7 amount=15",
        "EE-AI 66100 p2 - deposit unit=21 amount=16",
        "EE-AI 120100 p2 cp income got=0/0/0/0/0",
    ]


class Defense(unittest.TestCase):
    def test_four_limits_share_the_earliest_decision(self):
        rows = [dict(order_ms=t, sample_ms=905000, tick_ms=t, opponent_ms=None) for t in (None, 100, 120, 140)]
        self.assertEqual(c.common_start(rows), 100)
        for i, key, value in ((2, "order_ms", 99), (1, "order_ms", None), (3, "tick_ms", 139),
                              (0, "order_ms", 99), (2, "opponent_ms", 119), (3, "sample_ms", 905001)):
            bad = [row.copy() for row in rows]
            bad[i][key] = value
            with self.subTest(i=i, key=key), self.assertRaises(ValueError):
                c.common_start(bad)
        with self.assertRaises(ValueError):
            c.common_start([row | {"sample_ms": 900099} for row in rows])

    def test_same_ids_only(self):
        first, later, _, end = c.follow(fight(), 2, 100, 120)
        self.assertEqual((first["targets"], first["crew"], first["attacked_again"]), (2, 3, 1))
        self.assertEqual((first["damage"], first["dealt_by"], first["deaths"]), (2, 1, 0))
        self.assertEqual((later["damage"], later["dealt_by"], later["new_gather_order"]), (5, 2, 0))
        self.assertEqual((end["deaths"], end["deaths_far"], end["deaths_at_tower"]), (1, 1, 1))
        self.assertEqual((end["deaths_fighting"], end["new_gather_order"]), (1, 1))
        self.assertNotIn("crew_deposited", end)
        events = c.commands(fight(), 2, 120100)
        row, = c.outcomes(events, {7, 8, 9}, 100, (120,))
        self.assertEqual((row["crew_deposited"], row["all_deposited"]), (15, 31))

    def test_reject_bad_selection(self):
        for i, old, new in ((0, "soldiers=0", "soldiers=1"), (1, "a76f352a", "12345678"),
                            (3, "first=9", "first=8"), (0, "citizens=3", "citizens=4")):
            lines = fight()
            lines[i] = lines[i].replace(old, new)
            with self.subTest(field=old), self.assertRaises(ValueError):
                c.follow(lines, 2, 100, 120)
        with self.assertRaisesRegex(ValueError, "unverified"):
            c.follow(fight()[:1]+fight()[2:], 2, 100, 120)

    def test_require_end_and_unique_deaths(self):
        with self.assertRaisesRegex(ValueError, "log ends"):
            c.follow(fight()[:-1], 2, 100, 120)
        with self.assertRaisesRegex(ValueError, "duplicate casualty"):
            c.follow(fight()[:11]+fight()[10:], 2, 100, 120)

    def test_other_seat_can_establish_the_end_but_never_supply_a_receipt(self):
        log = ["EE-AI 90 p2 - deposit unit=9 amount=15", "EE-AI 91 p1 - deposit unit=7 amount=14",
               "EE-AI 100 p2 - deposit unit=9 amount=16"]
        self.assertEqual([(t, v, ids) for t, v, _, ids in c.commands(log, 1, 100)], [(91, "deposit", [7])])
        log.insert(1, "EE-AI 91 p1 next next.members stop ids=a76f352a units=7,8")
        with self.assertRaisesRegex(ValueError, "missing group receipt"):
            list(c.commands(log, 1, 100))

    def test_identify_stopped_workers_by_previous_attack(self):
        stop = [
            "EE-AI 240 p2 next next.members stop ids=a76f352a units=7,8",
            "EE-AI 240 p2 next next.cmd stop n=2 first=7 a=0 b=0 ids=a76f352a result=ok",
            "EE-AI 240 p2 next next.print classic_lua militia.pursuit selected=2 stopped=2 code=ok",
        ]
        self.assertEqual(c.first_stop(fight()[:4]+stop, 2, 240), ({7, 8}, {51}, None))
        with self.assertRaisesRegex(ValueError, "active attack"):
            c.first_stop(stop, 2, 240)
        with self.assertRaisesRegex(ValueError, "missing first"):
            c.first_stop(fight()[:4]+stop, 2, 241)

    def test_raiders_after_pursuit(self):
        lines = ["EE-AI 10 p1 combat hit source=51 victim=7 owner=2 x=10 y=10 hp=6",
                 "EE-AI 210 p1 combat hit source=51 victim=7 owner=2 x=25 y=10 hp=6",
                 "EE-AI 320 p1 combat hit source=52 victim=8 owner=2 x=20 y=8 hp=7",
                 "EE-AI 60100 p1 combat hit source=51 victim=8 owner=2 x=26 y=10 hp=15",
                 "EE-AI 60101 p1 cp unit.death id=51 unit=inf02_spearman"]
        rows = c.threat(lines, 2, 100, (60, 300), {7}, {51}, (10, 10))
        first, later = rows
        self.assertEqual((first["target_damage"], first["others_damage"], first["targets_dead"]), (6, 0, 0))
        self.assertEqual((later["site_damage"], later["others_damage"], later["targets_dead"]), (6, 15, 1))


if __name__ == "__main__":
    unittest.main()
