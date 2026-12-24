"""A hit belongs to one weapon ID, one seat and one side of the scoring deadline."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_gun_positions as guns


def hit(ms, x, y, gun=19, seat=1):
    return f"EE-AI {ms} p2 combat hit source=40 victim={gun} owner={seat} x={x} y={y} hp=10"


def loss(ms, gun=19, seat=1):
    return (f"EE-AI {ms} p{seat} cp unit.death unit=gun_siege06_trebuchet id={gun} "
            "killer=2:inf04_short_sword:s last=40")


class GunTests(unittest.TestCase):
    game = dict(seed="42", seat="1", policy="livegun", offset="0", sample_ms="30000", guns_dead="1")

    def test_final_sequence_excludes_an_earlier_visit_and_a_replacement(self):
        lines = [hit(5, 7, 8, 18), hit(6, 7, 8, seat=2), hit(7, 7, 8), hit(9, 7, 9),
                 hit(12, 7, 8), hit(4000, 7, 8, gun=20), hit(5012, 7, 8), loss(5012),
                 hit(6000, 8, 8), loss(7000, 20, 2), loss(30000, 21)]
        r, = guns.lost(lines, self.game)
        self.assertEqual((r["gun"], r["first_hit_ms"], r["from_killer"]), ("19", 7, 40))
        self.assertEqual((r["x"], r["y"], r["same_tile_hits"], r["same_tile_ms"]), (7, 8, 2, 5000))

    def test_single_or_missing_hit(self):
        for damage, expected in (([], (0, None)), ([hit(1, 0, 0)], (1, 0))):
            r, = guns.lost(damage+[loss(2)], self.game)
            self.assertEqual((r["same_tile_hits"], r["same_tile_ms"]), expected)

    def test_wrong_count_and_duplicate_death_raise(self):
        with self.assertRaisesRegex(ValueError, "loss count"):
            guns.lost([loss(30000)], self.game)
        with self.assertRaisesRegex(ValueError, "duplicate weapon"):
            guns.lost([loss(1), loss(2)], self.game)

    def test_distinguish_mixed_case_policies(self):
        with patch.object(guns.panel.audit.LOG, "path_lines", return_value=[]) as lookup:
            self.assertEqual(list(guns.collect([dict(self.game, policy="catSight", guns_dead=0)], [Path("a")])), [])
            lookup.assert_called_once_with(Path("a/rngcatSight00/42/game.log"))

    def test_reject_unknown_seat_and_unsafe_paths_before_opening_logs(self):
        for fields in (dict(seat="0"), dict(policy="../a"), dict(offset="-1")):
            with self.assertRaisesRegex(ValueError, "invalid panel"):
                list(guns.collect([self.game | fields], []))


if __name__ == "__main__":
    unittest.main()
