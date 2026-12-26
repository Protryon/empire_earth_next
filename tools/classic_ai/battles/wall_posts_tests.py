"""Check that wall comparisons differ only at the order to stay or leave."""
from dataclasses import replace
from hashlib import sha256
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import wall_posts as posts


class WallPosts(unittest.TestCase):
    def test_cases_share_the_same_deployment(self):
        first = list(posts.scenarios())
        follow = list(posts.follow_up())
        self.assertEqual((len(first), len(follow)), (96, 60))
        self.assertTrue({b.seed for b in first}.isdisjoint({b.seed for b in follow}))
        for a, b in zip((first+follow)[::2], (first+follow)[1::2], strict=True):
            self.assertEqual(a.response, "hunt")
            self.assertEqual(replace(a, response="trial"), b)
            self.assertIn(b.epoch, (3, 4, 5))
            placed = {b.facing*x for p, name, x, _ in b.slots() if p != b.seat and name == b.defense[-1]}
            self.assertEqual(placed, {b.gap//2+3})

    def test_order_rules_are_exclusive(self):
        scripts = {k: posts.controller(k) for k in posts.MODES + posts.FOLLOW}
        self.assertEqual(len(set(scripts.values())), 6)
        clear = b"                for _, id in ipairs(live) do mi.fight[id] = nil end\n"
        self.assertEqual(scripts["release"].replace(clear, b""), scripts["next"])
        for mode, src in scripts.items():
            self.assertEqual(src.count(b"wall.posts held="), 1)
            self.assertNotIn(b"-- @", src)
            self.assertEqual(b"m.far_since" in src, mode == "delay")
            self.assertEqual(b"local covered =" in src, mode == "range")
            self.assertEqual(b"local front, targets" in src, mode == "front")
        with self.assertRaises(ValueError):
            posts.controller("typo")

    def test_wrong_controller_or_duration(self):
        sha = sha256(posts.controller("range")).hexdigest()
        metadata = dict(harness={"trial_militia.lua": sha}, exe="sim", arena={}, overlay="a", seconds=195)
        self.assertEqual(posts.identity(metadata, "range"), ("sim", {}, "a", {}))
        with self.assertRaises(ValueError):
            posts.identity(metadata, "hold")
        with self.assertRaises(ValueError):
            posts.identity(dict(metadata, seconds=120), "range")

    def setUp(self):
        self.battle = list(posts.scenarios())[1]
        self.trace = [f"EE-AI 3 p2 next next.print battle.unit type=arch03_simple_bowman id={n}" for n in range(9)]
        self.trace.append("EE-AI 4 p2 next next.print classic_lua wall.posts held=9 walls=11")
        self.info = dict(site="30,40,1,0", breach_ms=100, engagement_ms=110)

    def test_hits_stop_at_breach_and_release(self):
        def hit(t, x=39, y=45):
            return f"EE-AI {t} p2 combat hit source=5 hp=4 x={x} y={y}"

        events = [hit(10), hit(11, x=40), hit(12, y=46), "EE-AI 22 p2 next next.print classic_lua wall.posts released=1",
                  hit(23), hit(100), hit(111)]
        r = posts.observations(self.trace+events, self.battle, self.info)
        self.assertEqual((r["shooters"], r["damage"], r["outside"], r["before_release"]), (1, 20, 8, 4))
        self.assertEqual((r["released"], r["first_release_ms"]), (1, 22))

    def test_rotation_and_reversed_facing(self):
        events = ["EE-AI 6 p2 combat hit source=7 hp=6 x=35 y=31",
                  "EE-AI 7 p2 combat hit source=7 hp=9 x=35 y=30"]
        r = posts.observations(self.trace+events, replace(self.battle, facing=-1), dict(self.info, site="30,40,0,1"))
        self.assertEqual((r["damage"], r["outside"]), (15, 6))

    def test_no_missing_or_extra_assignments(self):
        with self.assertRaises(ValueError):
            posts.observations(self.trace[:-1], self.battle, self.info)
        with self.assertRaises(ValueError):
            posts.observations(self.trace, replace(self.battle, response="hunt"), self.info)
        self.trace.append("EE-AI 45 p2 next next.print classic_lua wall.posts released=10")
        with self.assertRaises(ValueError):
            posts.observations(self.trace, self.battle, self.info)


if __name__ == "__main__":
    unittest.main()
