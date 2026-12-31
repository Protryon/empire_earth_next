"""Verify exact source attribution, time limits and observed return fire."""

from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import worker_fire as fire


def hit(t, source, victim, player=2, owner=1, damage=1):
    return f"EE-AI {t} p{player} combat hit source={source} victim={victim} owner={owner} x=0 y=0 hp={damage}"


def loss(t, victim=1, shooter=91, x=30, y=50):
    return [f"EE-AI {t} p1 next next.death unit=citizen x={x} y={y} d=22 epoch=3 killer=2:bow:s kd=7 "
            f"doing=wood now=move foes=3/420 own=4 guard=2:spear:90 tower=5 id={victim}",
            hit(t, shooter, victim)]


class FireTests(unittest.TestCase):
    def test_specific_unit_only(self):
        trace = [
            hit(5, 4, 91, 1, 2), *loss(10), hit(11, 15, 92, 1, 2), hit(12, 4, 91, 3, 2),
            hit(13, 4, 91, 1, 2, 0), *loss(14, 2), *loss(15, 3, 92), hit(16, 4, 91, 1, 2), *loss(18, 5),
        ]
        (a, b), unmatched = fire.observe(trace)
        self.assertEqual(unmatched, 0)
        self.assertEqual(set(a), set(fire.FIELDS))
        self.assertEqual((a["source"], b["source"]), (91, 92))
        self.assertEqual((a["deaths"], a["before_reply"], a["extra_before_reply"]), (3, 2, 1))
        self.assertEqual((a["first_reply_ms"], a["last_hit_before_ms"]), (16, 5))
        self.assertEqual((a["foes"], a["own"], a["guard_type"]), (3, 4, "spear"))
        self.assertIsNone(b["first_reply_ms"])

    def test_same_tick_reply_and_unordered_receipts(self):
        (a,), missing = fire.observe([*loss(40, 2), hit(10, 4, 91, 1, 2), *loss(10)])
        self.assertFalse(missing)
        self.assertEqual((a["first_victim"], a["deaths"], a["before_reply"], a["extra_before_reply"]), (1, 2, 0, 0))

    def test_ambiguous_and_missing_damage(self):
        events = [*loss(10), hit(10, 92, 1), loss(20, 2)[0], hit(20, 91, 2, 3), hit(20, 91, 2, damage=0)]
        self.assertEqual(fire.observe(events), ([], 2))
        rows, unmatched = fire.observe([*loss(10), hit(10, 91, 1)])
        self.assertEqual((len(rows), unmatched), (1, 0))

    def test_no_matching_by_tile_or_class(self):
        trace = [*loss(10), *loss(10, 2, 92), loss(11, 3)[0], hit(10, 91, 3)]
        rows, unmatched = fire.observe(trace)
        self.assertEqual([(a["source"], a["deaths"]) for a in rows], [(91, 1), (92, 1)])
        self.assertEqual(unmatched, 1)

    def test_fixed_distance_and_time(self):
        trace = [*loss(1), *loss(300001, 2, x=40), *loss(300002, 3, x=41), *loss(300003, 4, x=30)]
        rows, _ = fire.observe(trace)
        self.assertEqual([(a["deaths"], a["x"]) for a in rows], [(2, 30), (1, 41), (1, 30)])
        self.assertEqual(rows[-1]["stop_ms"], 300003)

    def test_truncated_observation(self):
        trace = [*loss(10), *loss(18, 2), hit(19, 4, 91, 1, 2), *loss(20, 3)]
        (a,), _ = fire.observe(trace, through_ms=18)
        self.assertEqual((a["deaths"], a["stop_ms"], a["first_reply_ms"]), (2, 18, None))

    def test_worker_deleted_or_off_map(self):
        receipt = fire.game_log.selection_hash([2])
        events = [*loss(10, x=-10000, y=-10000), hit(20, 91, 2), loss(20, 2)[0],
                  f"EE-AI 20 p1 next next.cmd delete n=1 first=2 result=ok ids={receipt}"]
        self.assertEqual(fire.observe(events), ([], 0))


if __name__ == "__main__":
    unittest.main()
