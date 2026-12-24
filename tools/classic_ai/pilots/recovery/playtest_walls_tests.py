"""Spatial and receipt checks for a multiplayer wall playtest."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import playtest_walls as walls
from playtest_pressure_tests import command, message


class Orders(unittest.TestCase):
    def test_count_incoming_damage_by_source_before_death_of_the_upgraded_weapon(self):
        lines = [message(1, "party.sent id=5 members=30,31"),
                 "EE-AI 2 p2 combat hit source=8 victim=30 owner=3 hp=100",
                 message(3, "party.swap id=5 old=30 new=32"),
                 message(4, "siege.respond target=32 sent=2", seat=2),
                 "EE-AI 5 p2 combat hit source=8 victim=32 owner=3 hp=50",
                 "EE-AI 6 p3 next next.print group flee id=5",
                 "EE-AI 7 p2 combat hit source=20 victim=32 owner=3 hp=10",
                 "EE-AI 8 p3 cp unit.death id=32 unit=gun_siege06_trebuchet killer=2:inf04_short_sword:s last=20",
                 "EE-AI 9 p2 cp building.lost id=8 unit=b_guard_tower_bronze",
                 "EE-AI 10 p3 combat hit source=32 victim=8 owner=2 hp=80"]
        r, = walls.gun_losses(lines)
        self.assertEqual((r["role"], r["group"], r["responded_ms"], r["back_ms"]), ("raid", "5", 4, 6))
        self.assertEqual((r["received"], r["from_towers"], r["from_killer"], r["hits"]), (60, 50, 10, 0))
        with self.assertRaises(ValueError):
            walls.gun_losses(lines+lines)

    def test_named_gun_only_and_opening_confirmed_after_target_loss(self):
        order = "fort.volley group=1 task=raid gun=30 guns=2 target=8"
        lines = [message(5, order),
                 "EE-AI 6 p3 combat hit source=31 victim=8 owner=2 hp=80",
                 "EE-AI 7 p3 combat hit source=30 victim=8 owner=2 hp=40",
                 "EE-AI 8 p2 combat hit source=8 victim=30 owner=3 hp=12",
                 message(9, "fort.adjust gun=30 tower=8"),
                 "EE-AI 10 p2 cp building.lost id=8 last_owner=3 last=31",
                 message(11, "fort.passage group=1 target=8"),
                 "EE-AI 12 p3 cp unit.death id=30 last=9"]
        row, = walls.volleys(lines)
        at_hit, = walls.volleys(lines, before=8)
        self.assertEqual((at_hit["hits"], at_hit["incoming"], at_hit["passage_ms"]), (1, 0, None))
        self.assertEqual([row[k] for k in ("hits", "damage", "first_hit_ms", "incoming", "received",
                                           "withdrawals", "stop", "stop_ms", "last", "passage_ms")],
                         [1, 40, 7, 1, 12, 1, "target_lost", 10, "31", 11])

    def test_order_windows_are_per_seat_and_close_on_reassignment(self):
        first = "fort.volley group=1 gun=30 target=8"
        lines = [message(1, first), message(1, "fort.volley group=1 gun=20 target=8", seat=4),
                 message(2, first.replace("group=1", "group=2")),
                 "EE-AI 3 p3 combat hit source=30 victim=8 owner=2 hp=80",
                 message(4, "fort.volley group=2 gun=32 target=10"),
                 "EE-AI 5 p3 cp unit.death id=32 last=9",
                 "EE-AI 6 p4 next next.print group gone id=1 task=raid lost=3"]
        self.assertEqual([(r["stop"], r["hits"]) for r in walls.volleys(lines)],
                         [("reassigned", 0), ("gone", 0), ("new_order", 1), ("gun_lost", 0)])

    def test_finite_wall_and_orientation(self):
        segment = ((2, 3), (2, 6))
        forward = walls.relation((6, 9), segment, (1, 1))
        back = walls.relation((6, 9), segment[::-1], (1, 1))
        self.assertEqual((forward["distance"], forward["depth"], forward["along"]), (5, 4, 2))
        self.assertEqual((back["depth"], back["along"]), (4, -1))
        self.assertIsNone(walls.relation((6, 9), segment, (2, 0))["depth"])
        self.assertLess(walls.relation((0, 4), segment, (1, 1))["depth"], 0)
        with self.assertRaises(ValueError):
            walls.relation((6, 9), ((0, 1), (0, 1)), (1, 1))

    def test_no_future_walls_or_foreign_orders(self):
        lines = ["EE-GAME 1 p1 order verb=train target=2:b_capitol:p1@0,2",
                 "EE-GAME 2 p1 order verb=build class=b_guard_tower_a at=5,3",
                 "EE-GAME 3 p2 order verb=wall at=5,2 at=5,5",
                 "EE-GAME 4 p1 order verb=wall at=4,2 at=4,5",
                 "EE-GAME 5 p1 order verb=gate at=4,4",
                 "EE-GAME 6 p1 order verb=repair target=8:b_guard_tower_a:p1@5,3",
                 "EE-GAME 7 p1 order verb=repair target=7:b_guard_tower_a:p2@5,3"]
        home, posts, segments, details = walls.orders(lines, 1)
        self.assertEqual((home, posts, len(segments)), ((0, 2), {"8": (5, 3)}, 1))
        self.assertEqual([(r["verb"], r["depth"]) for r in details],
                         [("build", None), ("gate", 0), ("repair", 1)])
        with self.assertRaises(ValueError):
            walls.orders(lines[1:], 1)

    def test_worker_death_needs_same_victim_and_tick_for_tower_id(self):
        worker = "EE-AI {} p3 next next.death unit=citizen x=4 y=3 killer=1:b_guard_tower_a:t id={}"
        lines = ["EE-GAME 1 p1 order verb=train target=2:b_capitol:p1@0,2",
                 "EE-GAME 2 p1 order verb=wall at=2,1 at=2,7",
                 "EE-AI 6 p1 combat hit source=8 owner=3 victim=23 x=4 y=3 hp=4",
                 "EE-AI 6 p1 combat hit source=9 owner=3 victim=24 x=4 y=3 hp=4",
                 worker.format(6, 23), worker.format(6, 25), worker.format(7, 24),
                 worker.format(8, 26).replace("4 y=3", "-10000 y=-10000")]
        self.assertEqual([d["tower"] for kind, d in walls.fortifications(lines, 1) if kind == "deaths"],
                         ["8", None, None])

    def test_known_tower_and_active_party_only(self):
        death = "EE-AI {} p3 cp unit.death unit=archer x=4 y=3 killer={}:b_guard_tower_a:s id={} last={}"
        lines = ["EE-GAME 1 p1 order verb=train target=2:b_capitol:p1@0,2",
                 "EE-GAME 2 p1 order verb=wall at=2,1 at=2,7",
                 message(3, "party.sent id=5 phase=1 n=2 members=21,22"),
                 message(3, "army.raid sent=2 enemy=2"),
                 message(4, "party.swap id=5 old=21 new=23"),
                 death.format(5, 1, 23, 8), death.format(6, 1, 21, 9), death.format(7, 2, 23, 8),
                 message(8, "army.raid done sent=2"), death.format(9, 1, 22, 8),
                 "EE-GAME 10 p1 order verb=repair target=8:b_guard_tower_a:p1@5,3"]
        a, b, c = (d for label, d in walls.fortifications(lines, 1) if label == "deaths")
        self.assertEqual((a["enemy"], a["raid"], a["depth"], a["tower_depth"]), (2, "5", 2, 3))
        self.assertIsNone(b["tower_x"])
        self.assertIsNone(b["raid"])
        self.assertIsNone(c["raid"])

    def test_factories_and_building_losses(self):
        lines = [command(1, "build", 34, b=11), command(2, "build", 34, b=12),
                 command(3, "build", 34, b=13, result="refused"),
                 command(4, "train", 27, first=11, b=2), command(5, "train", 31, first=11, seat=2),
                 command(6, "train", 27, first=12, result="refused"),
                 "EE-AI 7 p3 cp building.lost unit=b_siege_factory id=12 built=0 hp=1 x=4 y=5"]
        table = {"b_siege_factory": {"row": "34"}, "stone": {"row": "35", "mAIKind": "10"},
                 "horse": {"row": "36", "mAIKind": "3"}}
        orders = list(walls.siege(lines, {"27": "stone", "31": "horse"}, table))
        self.assertEqual([k for k, _ in orders], ["units", "factories", "factories"])
        self.assertEqual([r["training"] for _, r in orders[1:]], [2, 0])
        self.assertEqual([r["built"] for _, r in orders[1:]], [None, 0])


if __name__ == "__main__":
    unittest.main()
