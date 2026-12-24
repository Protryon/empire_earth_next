"""Do not count every wall removal as the loss of a completed building to the enemy."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_structures as structures


def loss(t, building, cls, owner, built=1):
    return (f"EE-AI {t} p2 cp building.lost unit={building} id=366 cls={cls} x=43 y=61 d=33 "
            f"built={built} hp=21000 amount=0 last=0 last_owner={owner} | f=10")


class Structures(unittest.TestCase):
    def test_reconcile_both_players(self):
        lines = [loss(8, "b_settlement", 43, 1, 0), loss(10, "b_farm", 43, 1),
                 loss(11, "b_barracks", 34, 2).replace("p2 ", "p1 "),
                 "EE-GAME 12 p1 sample epoch=2", "EE-GAME 12 p2 sample epoch=2"]
        row = dict(seed=1, policy="ore", seat="1", sample_ms="12", lost_buildings="1", enemy_lost_buildings="2")
        r = structures.breakdown(iter(lines), row, completed=True, both=True)
        self.assertEqual((r["completed_production"], r["enemy_hit_town"], r["enemy_completed_farm"]), (1, 1, 1))
        self.assertNotIn("enemy_hit_town", structures.breakdown(lines, row))
        with self.assertRaises(ValueError):
            structures.breakdown(lines, row | {"enemy_lost_buildings": "1"}, both=True)

    def test_foundations_and_unknown_attackers(self):
        lines = [loss(8, "b_settlement", 43, 1, 0), loss(10, "b_gate_copper", 473, -1),
                 loss(11, "b_barracks", 34, 1), loss(12, "b_gate_copper", 473, 1),
                 "EE-GAME 12 p2 sample epoch=2", loss(12, "b_gate_copper", 473, 1)]
        r = structures.losses(lines, 2, 12)
        self.assertEqual((r["removed"], r["attributed"], r["walls_gates"]), (4, 3, 2))
        self.assertEqual((r["other_barriers"], r["hit_barrier"], r["hit_town"], r["hit_production"]), (1, 1, 1, 1))
        self.assertEqual((r["non_barriers"], r["completed_non_barriers"], r["unfinished"]), (2, 1, 1))

    def test_finished_fields_by_building_type(self):
        lines = [loss(1, "b_granary_improved", 43, 1), loss(2, "b_granary", 43, 1, 0),
                 loss(3, "b_farm", 43, 1), loss(4, "b_robotic_farm", 43, 1),
                 loss(5, "b_farm", 43, -1), loss(6, "b_gate_copper", 473, 1),
                 loss(7, "b_barracks", 34, 1), "EE-GAME 8 p2 sample epoch=2"]
        self.assertNotIn("completed_farm", structures.losses(lines, 2, 8))
        r = structures.losses(lines, 2, 8, completed=True)
        self.assertEqual((r["hit_field"], r["completed_granary"], r["completed_farm"]), (4, 1, 2))
        self.assertEqual((r["completed_non_barriers"], r["completed_production"]), (4, 1))

    def test_cutoff_and_construction_state(self):
        for lines in [[], [loss(11, "b_barracks", 34, 1, 3), "EE-GAME 12 p2 sample epoch=2"],
                      [loss(13, "b_barracks", 34, 1), "EE-GAME 12 p2 sample epoch=2"]]:
            with self.assertRaises(ValueError):
                structures.losses(lines, 2, 12)


if __name__ == "__main__":
    unittest.main()
