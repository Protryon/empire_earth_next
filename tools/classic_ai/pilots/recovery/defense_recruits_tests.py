"""Regressions for passive recruit observations, payments, and hits."""
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import defense_recruits as r


class DefenderTests(unittest.TestCase):
    def test_track_first_sight_separately_from_orders(self):
        rows = [
            "EE-AI 99 p1 next next.cmd train n=1 a=17 first=7 result=ok",
            "EE-AI 100 p1 next next.cmd train n=2 a=17 first=7 result=ok",
            "EE-AI 100 p1 next next.print classic_lua recruits.paid class=pike producer=7 x=4 y=3",
            "EE-AI 101 p1 next next.cmd train n=1 a=18 first=6 result=ok",
            "EE-AI 102 p2 combat hit source=201 victim=101 owner=1 hp=19",
            "EE-AI 103 p1 next next.print classic_lua recruits.seen class=pike unit=100 initial=1 x=1 y=1",
            "EE-AI 103 p1 next next.print classic_lua recruits.seen class=pike unit=101 initial=0 x=4 y=4",
            "EE-AI 104 p1 next next.print classic_lua recruits.seen class=pike unit=102 initial=0 x=3 y=4",
            "EE-AI 105 p1 combat hit source=102 victim=201 owner=2",
            "EE-AI 105 p2 next next.cmd attack a=101 n=12 result=ok",
            "EE-AI 105 p2 next next.cmd attack a=101 n=18 result=refused",
            "EE-AI 106 p2 combat hit source=201 victim=101 owner=1 hp=10",
            "EE-AI 106 p1 cp unit.death id=101 x=4 y=4",
            "EE-AI 300100 p1 cp unit.death id=102 x=7 y=5",
        ]
        names = {"17": "pike", "18": "citizen"}
        totals, units = r.roster(rows, 1, 100, names)
        self.assertEqual(totals, dict(train=3, citizens=1, normal_soldier_orders=1, observed=2, engaged=2,
                                      dealt=1, dead=1, dead_without_hit=1, died_same_tile=1, first_dealt_ms=5,
                                      hits=2, damage=29, attackers=1, same_tile_hits=2, same_tile_damage=29,
                                      same_tile_attackers=1))
        self.assertEqual(units[0]["first_received_ms"], 2)
        self.assertEqual((units[0]["targeted"], units[0]["largest_order"]), (1, 12))
        self.assertIsNone(units[1]["death_ms"])
        for bad in (rows[2:], rows + [rows[6]], [rows[1].replace("ok", "refused"), rows[2]]):
            with self.assertRaises(ValueError):
                r.roster(bad, 1, 100, names)

    def test_compare_ticks_and_keep_untested_seat_events(self):
        with tempfile.TemporaryDirectory() as tmp:
            a, b = Path(tmp)/"original", Path(tmp)/"observed"
            for folder in (a, b):
                folder.mkdir()
                (folder/"ticks").write_bytes(b"game\n")
            (a/"game.log").write_bytes(b"receipt\n")
            report = b"EE-AI 110 p2 next next.print classic_lua recruits.seen unit=12\n"
            (b/"game.log").write_bytes(report+b"receipt\n")
            r.exact(a, b, 2)
            with self.assertRaises(ValueError):
                r.exact(a, b, 1)
            (b/"ticks").write_bytes(b"different\n")
            with self.assertRaises(ValueError):
                r.exact(a, b, 2)


if __name__ == "__main__":
    unittest.main()
