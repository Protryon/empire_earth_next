"""Regression cases for matching citizen and soldier combat logs to guard assignments."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import defender_routes as routes


class Routes(unittest.TestCase):
    post = ("EE-AI 30 p1 next next.print classic_lua post.soldier id=27 class=spear x=58 y=42 tx=36 ty=71 "
            "radius=25 hp=85 action=attack hold=lua group=4 role=army task=defend militia=0 aim=70 first=1")
    shot = "EE-AI 31 p1 combat hit source=27 victim=80 owner=2 x=59 y=40 hp=5"
    loss = ("EE-AI 40 p1 cp unit.death unit=spear x=60 y=41 d=38 goal=attack killer=2:citizen:c "
            "kd=1 id=27 last=95")

    def test_attribution(self):
        stats, records = routes.observe([self.shot, self.post, self.shot, self.loss], 1, 40)
        self.assertEqual(stats["defend_beyond"], 1)
        self.assertEqual(stats["beyond_35"], 1)
        self.assertEqual(stats["victim_of_citizen"], 1)
        self.assertEqual(stats["early_beyond"], 1)
        self.assertEqual(records[0]["hits"], 1)
        self.assertEqual(records[0]["sample_ms"], 30)
        for loss in (self.loss.replace("p1", "p2"), self.loss.replace("40 p1", "41 p1"),
                     self.loss.replace("2:citizen:c", "1:spear:s"), self.loss.replace("d=38", "d=-1")):
            stats, records = routes.observe([self.post, loss], 1, 40)
            self.assertEqual(stats["combat"], 0)
            self.assertFalse(records)

    def test_reassignment(self):
        latest = self.post.replace("30 p1", "39 p1").replace("first=1", "first=2")
        for field, result in (("task=raid", "raid"), ("militia=1", "militia")):
            assignment = latest.replace("task=defend", field) if result == "raid" else latest.replace("militia=0", field)
            stats, records = routes.observe([self.post, assignment, self.loss], 1, 42)
            self.assertEqual(stats["defend"], 0)
            self.assertEqual(records[0]["duty"], result)
        stats, records = routes.observe([self.post, self.loss.replace("d=38", "d=25")], 1, 40)
        self.assertEqual((stats["defend"], stats["defend_beyond"]), (1, 0))

    def test_duty_and_killer(self):
        loss = self.loss.replace("citizen:c", "b_guard_tower_bronze:b")
        for task in ("push", "attack", "retreat", "raid", "defend"):
            stats, _ = routes.observe([self.post.replace("task=defend", "task=" + task), loss], 1, 40)
            self.assertEqual(stats[task], 1)
            self.assertEqual(stats["tower"], int(task == "defend"))
        stats, _ = routes.observe([self.post, loss.replace("d=38", "d=20")], 1, 40)
        self.assertEqual(stats["tower"], 0)

    def test_stale_or_unknown(self):
        for loss in (self.loss.replace("40 p1", "50000 p1"), self.loss.replace("unit=spear", "unit=bow"),
                     self.loss.replace("id=27", "id=28")):
            stats, records = routes.observe([self.post, loss], 1, 50000)
            self.assertEqual((stats["combat"], stats["linked"]), (1, 0))
            self.assertFalse(records)
        for lines in ([self.post, self.post], [self.loss], [self.post, self.loss, self.loss],
                      [self.post.replace("first=1", "first=2")], [self.post.replace("hp=85", "hp=0")]):
            with self.assertRaises(ValueError):
                routes.observe(lines, 1, 42)


if __name__ == "__main__":
    unittest.main()
