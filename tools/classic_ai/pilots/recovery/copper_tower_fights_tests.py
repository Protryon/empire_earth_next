from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_tower_fights as towers


def attack(ms, source=7, target=18, seat=1, hp=5, owner=None):
    owner = 3-seat if owner is None else owner
    return (f"EE-AI {ms} p{seat} combat hit source={source} victim={target} "
            f"owner={owner} x=4 y=3 hp={hp} | f=5")


def death(ms=40_000, unit=7, seat=1, tower=18, name="horse", cause="t"):
    return (f"EE-AI {ms} p{seat} cp unit.death unit={name} x=7 y=8 d=12 goal=attack "
            f"killer={3-seat}:guard:{cause} id={unit} last={tower} | f=7")


def loss(ms, target=18, seat=2, attacker=1, built=1):
    return (f"EE-AI {ms} p{seat} cp building.lost unit=b_guard_tower id={target} "
            f"cls=461 x=4 y=3 built={built} last=7 last_owner={attacker} | f=16")


def read(*lines, stop=160_000):
    return list(towers.fights(lines, stop, dict(horse=65, gun=140, priest=25)))


class TowerFights(unittest.TestCase):
    def test_same_tile_and_reused_identifiers_across_players(self):
        a, b = read(attack(15_000), death(), death(seat=2), loss(60_000, target=19))
        self.assertEqual((a["attack"], a["outcome"]), ("same", "hit"))
        self.assertEqual((b["attack"], b["outcome"]), ("none", "untouched"))

    def test_window_limits_same_tick_and_later_projectile(self):
        a, b, c, d = read(attack(9_999), attack(10_000, 8), attack(40_000, 9, 20),
                          death(), death(unit=8), death(unit=9), death(unit=10),
                          attack(40_001, 10), loss(160_000))
        self.assertEqual([r["attack"] for r in (a, b, c, d)], ["earlier", "same", "other", "none"])
        counts = towers.totals([a, b, c, d], 260)
        self.assertEqual((counts["fell"], counts["fallen"], counts["firing"]), (260, 1, 1))
        self.assertEqual(counts["same_fell"], 65)
        self.assertEqual(read(attack(9_999), death())[0]["outcome"], "untouched")
        self.assertEqual(read(death(), attack(160_000, 25))[0]["outcome"], "hit")
        self.assertEqual(read(death(), attack(160_001, 25), stop=200_000)[0]["outcome"], "untouched")

    def test_other_losses_and_attacks_do_not_count(self):
        rows = read(attack(14_000, hp=0), attack(17_000, owner=0), attack(38_000, owner=1),
                    death(name="priest"), death(cause="b"), death(), death(ms=160_001))
        self.assertEqual(len(rows), 1)
        self.assertEqual((rows[0]["attack"], rows[0]["outcome"]), ("none", "untouched"))

    def test_fall_requires_attribution_and_full_observation(self):
        for event in (loss(55_000, attacker=-1), loss(70_000, built=0), loss(12_000)):
            self.assertEqual(read(death(), event)[0]["outcome"], "removed")
        self.assertEqual(read(death(), loss(40_000))[0]["outcome"], "fell")
        self.assertEqual(read(death(), loss(50_000), stop=159_999)[0]["outcome"], "short")
        self.assertEqual(read(death(tower=0), loss(50_000))[0]["outcome"], "unknown")

    def test_ledger_checks(self):
        self.assertEqual(towers.totals([], 0)["units"], 0)
        with self.assertRaises(ValueError):
            towers.totals(read(death()), 70)
        with self.assertRaises(ValueError):
            read(death(), death())
        with self.assertRaises(ValueError):
            read(death(), loss(50_000), loss(60_000))

    def test_credit_needs_both_ids_and_the_same_tick(self):
        blow = death(33_000, unit=19, seat=2, tower=7, name="gun", cause="s")
        for hit in (attack(32_999, target=19), attack(33_000), attack(33_000, 12, 19)):
            self.assertEqual(read(hit, blow, death())[0]["military"], 0)
        rows = read(attack(33_000, target=19), blow, attack(34_000), loss(34_000), death())
        counts = towers.totals(rows, 65)
        self.assertEqual((counts["military"], counts["buildings"]), (140, 1))
        self.assertEqual(counts["untouched_military"], 0)

    def test_final_blow_filters_off_map_and_old_worker_kills(self):
        worker = ("EE-AI 33000 p2 next next.death unit=citizen x=4 y=3 "
                  "killer=1:horse:s id=25 | f=2")
        hit = attack(33_000, target=25)
        for event in (worker.replace("x=4 y=3", "x=-10000 y=-10000"),
                      worker.replace("id=25", "id=26"), worker.replace("1:horse", "2:horse")):
            self.assertEqual(read(hit, event, death())[0]["citizens"], 0)
        self.assertEqual(read(hit, worker, death(63_001), stop=200_000)[0]["citizens"], 0)
        self.assertEqual(read(hit, worker, death(63_000), stop=200_000)[0]["citizens"], 1)


if __name__ == "__main__":
    unittest.main()
