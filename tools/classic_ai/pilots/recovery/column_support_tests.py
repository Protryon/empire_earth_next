import sys
from pathlib import Path
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import column_support as support


def death(t, uid="2", owner=2):
    return (f"EE-AI {t} p1 cp unit.death unit=inf04_phalanx id={uid} "
            f"killer={owner}:b_guard_tower_bronze:s last=47 x=14 y=8")


def shot(t, uid="1", target="47", x=2):
    return f"EE-AI {t} p1 combat hit source={uid} victim={target} owner=2 hp=80 x={x} y=8"


class ColumnSupport(unittest.TestCase):
    team = {"1": "gun_siege04_catapult", "2": "inf04_phalanx"}

    def test_checks_only_departing_guns_through_swaps(self):
        lines = [
            shot(900),
            "EE-AI 1200 p1 next next.print classic_lua army.swap id=12 old=1 new=4 type=gun_siege06_trebuchet",
            shot(1500, "2"), shot(1600, "3"), death(1800),
            shot(2000, "4"), shot(2100, "1"), shot(3000, "4"),
        ]
        row, = support.losses(iter(lines), 1, self.team, 1000, 3000)
        self.assertEqual((row["status"], row["first"], row["later"]), ("no_hit_yet", 200, 2))
        self.assertIsNone(row["last_age"])

    def test_recent_damage_distance_and_identity(self):
        lines = [shot(1000), shot(1999), shot(2000), shot(3000, target="48"), shot(32000, x=1), death(32000)]
        row, = support.losses(lines, 1, self.team, 1000, 34000)
        self.assertEqual((row["status"], row["last_age"]), ("firing", 0))
        self.assertEqual((row["direct"], row["earlier"], row["nearby"]), (2, 4, 2))
        row, = support.losses([shot(1000), death(31001)], 1, self.team, 0, 32000)
        self.assertEqual(row["status"], "quiet")

    def test_no_guns_and_lost_guns_are_separate(self):
        records = [death(10, "1"), death(11), death(12, "3")]
        rows = support.losses(records, 1, self.team, 10, 20)
        self.assertEqual([(x["gun"], x["status"]) for x in rows], [(1, "no_hit_yet"), (0, "all_lost")])
        row, = support.losses(records, 1, {"2": "inf04_phalanx"}, 10, 20)
        self.assertEqual(row["status"], "no_guns")
        self.assertFalse(support.losses(records, 1, self.team, 10, 20, {3}))

    def test_count_one_upgraded_death_from_latest_march_per_game(self):
        first = dict(policy="a", seed=23, seat=1, ms=80, soldier="1", casualty="4", start=2)
        last = first | dict(soldier="4", start=12)
        other = first | dict(policy="b")
        self.assertEqual(support.latest_departures([last, other, first]), [last, other])
        with self.assertRaises(ValueError):
            support.latest_departures([last, last])

    def test_reject_bad_interval_and_duplicate_death(self):
        with self.assertRaises(ValueError):
            support.losses([], 1, self.team, 10, 10)
        with self.assertRaises(ValueError):
            support.losses([death(20), death(21)], 1, self.team, 10, 30)


if __name__ == "__main__":
    unittest.main()
