from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from tower_history import towers


def event(t, message, player=2):
    if message.startswith("tower."):
        stage = "-" if message.startswith(("tower.built", "tower.swap")) else "next"
        message = f"{stage} next.print classic_lua {message}"
    return f"EE-AI {t} p{player} {message} | f=12 w=33\n"


class TowerTests(unittest.TestCase):
    def test_first_hit_precedes_swap_notification(self):
        log = [event(10, "tower.outpost id=11 site=4,9 mine=72 covered=1 workers=6"),
               event(20, "tower.built id=11 type=b_guard_tower_bronze"),
               event(22, "combat hit source=11 victim=141"),
               event(24, "combat hit source=14 victim=142"),
               event(25, "tower.swap old=11 new=14 type=b_guard_tower_dark"),
               event(30, "tower.swap old=14 new=18 type=b_guard_tower_middle"),
               event(32, "combat hit source=18 victim=142"),
               event(33, "combat hit source=18 victim=142", player=1),
               event(40, "cp building.lost unit=b_guard_tower_middle id=18 built=1")]
        row, = towers(log)
        self.assertEqual((row["upgrades"], row["last_id"], row["built_ms"]), (2, 18, 20))
        self.assertEqual((row["hits"], row["later_id_hits"], row["first_hit_ms"]), (3, 2, 22))
        self.assertEqual((row["lost_ms"], row["built_at_loss"]), (40, 1))
        early, = towers(log, player=2, through_ms=25)
        self.assertEqual((early["upgrades"], early["last_id"], early["hits"]), (1, 14, 2))
        self.assertIsNone(early["lost_ms"])
        self.assertEqual(list(towers(log, player=1)), [])

    def test_unfinished_then_rebuilt_on_same_tile(self):
        a, b = towers([event(10, "tower.claim id=22 builder=7 mine=248 site=17,58"),
                       event(20, "tower.swap old=22 new=23 type=b_guard_tower_middle"),
                       event(30, "cp building.lost unit=b_guard_tower_middle id=23 built=0"),
                       event(50, "tower.claim id=33 builder=9 mine=248 site=17,58"),
                       event(60, "tower.swap old=33 new=34 type=b_guard_tower_imperial"),
                       event(70, "tower.built id=34 type=b_guard_tower_imperial"),
                       event(80, "combat hit source=34 victim=11")])
        self.assertEqual((a["lost_ms"], a["built_at_loss"], a["hits"]), (30, 0, 0))
        self.assertIsNone(a["built_ms"])
        self.assertEqual((b["built_ms"], b["hits"], b["later_id_hits"]), (70, 1, 1))
        self.assertIsNone(b["lost_ms"])

    def test_old_trace_does_not_infer_an_upgrade(self):
        row, = towers([event(10, "tower.place id=11 site=4,9"),
                       event(30, "combat hit source=12 victim=141"),
                       event(40, "cp building.lost unit=b_guard_tower_middle id=12 built=1 x=4 y=9")])
        self.assertEqual(row["hits"], 0)
        self.assertIsNone(row["built_ms"])
        self.assertIsNone(row["lost_ms"])

    def test_ambiguous_or_cyclic_upgrade(self):
        for link in ("old=1 new=3", "old=3 new=2", "old=2 new=1"):
            with self.subTest(link=link), self.assertRaises(ValueError):
                list(towers([event(1, "tower.place id=1 site=1,1"),
                             event(2, "tower.swap old=1 new=2"),
                             event(3, f"tower.swap {link}")]))
