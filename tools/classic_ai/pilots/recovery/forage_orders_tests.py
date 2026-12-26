"""Check attribution when plans stall, buildings get lost or a different store opens first."""
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import forage_orders as f


class Forage(unittest.TestCase):
    plan = "EE-AI 100 p2 next next.print classic_lua forage.drop patch=8 site=5,3 workers=0 at=6,3 dist2=201"
    build = "EE-AI 102 p2 next next.cmd build n=1 a=43 b=21 result=ok"
    paid = "EE-AI 102 p2 next next.print classic_lua forage.paid patch=8 queued=100 id=21 at=6,3"
    lost = "EE-AI 610000 p2 cp building.lost id=21 cls=43 x=6 y=3"

    def test_separate_canceled_and_paid_and_track_all_goods(self):
        lines = [self.plan.replace("100 ", "50 "), self.plan, self.build.replace("b=21", "b=20"),
                 self.build, self.paid, "EE-AI 104 p2 next next.cmd gather a=8 result=refused",
                 "EE-AI 108 p1 next next.cmd gather a=8 result=ok",
                 "EE-AI 112 p2 next next.cmd gather a=8 result=ok",
                 "EE-AI 114 p2 - deposit store=20 res=2 amount=24",
                 "EE-AI 118 p2 - deposit store=21 res=5 amount=10",
                 "EE-AI 119 p2 - deposit store=21 res=2 amount=0",
                 "EE-AI 600101 p2 - deposit store=21 res=2 amount=15",
                 "EE-AI 600102 p2 - deposit store=21 res=2 amount=5", self.lost]
        canceled, paid = f.trace(lines, 2, 620000)
        self.assertIsNone(canceled["store"])
        self.assertEqual(canceled["food"], 0)
        self.assertEqual((paid["store"], paid["build_ms"], paid["lost_ms"]), ("21", 102, 610000))
        self.assertEqual((paid["first_gather_ms"], paid["first_delivery_ms"]), (112, 600101))
        self.assertEqual((paid["food_10m"], paid["food"], paid["other"]), (15, 20, 10))

    def test_receipts_must_match_actual_construction(self):
        events = [self.plan, self.build, self.paid]
        for broken in ([self.plan, self.paid], [self.plan, self.plan], [self.build, self.paid],
                       [self.plan, self.build.replace("ok", "refused"), self.paid],
                       [self.plan, self.build, self.paid.replace("at=6", "at=2")],
                       events + [self.paid], events + [self.lost.replace("x=6", "x=7")],
                       events + [self.lost, "EE-AI 620000 p2 - deposit store=21 res=2 amount=10"]):
            with self.assertRaises(ValueError):
                f.trace(broken, 2, 630000)

    def test_only_allowed_observations_for_the_recorded_player(self):
        with TemporaryDirectory() as folder:
            control, replay = (Path(folder) / k for k in ("base", "watch"))
            for p in (control, replay):
                p.mkdir()
                (p / "ticks").write_bytes(b"123")
            (control / "game.log").write_text(self.build + "\n")
            for plan in (self.plan, self.plan.replace("p2 ", "p1 "), self.plan.replace("drop ", "drop.other ")):
                (replay / "game.log").write_text(plan + "\n" + self.build + "\n")
                if plan == self.plan:
                    self.assertEqual(len(list(f.checked_lines(control, replay, 2))), 2)
                else:
                    with self.assertRaises(ValueError):
                        list(f.checked_lines(control, replay, 2))

    def test_a_second_comparison_reads_new_ticks_even_with_the_same_timestamp(self):
        with TemporaryDirectory() as folder:
            control, replay = (Path(folder) / k for k in ("base", "watch"))
            ticks = b"123" * 30000
            for p in (control, replay):
                p.mkdir()
                (p / "game.log").write_text(self.build + "\n")
                (p / "ticks").write_bytes(ticks)
            self.assertEqual(list(f.checked_lines(control, replay, 2)), [self.build + "\n"])
            path = replay / "ticks"
            before = path.stat()
            for changed in (ticks[:-1] + b"1", ticks[:-1], ticks + b"4"):
                with self.subTest(size=len(changed)):
                    path.write_bytes(changed)
                    os.utime(path, ns=(before.st_atime_ns, before.st_mtime_ns))
                    with self.assertRaisesRegex(ValueError, "observer changed simulation ticks"):
                        list(f.checked_lines(control, replay, 2))


if __name__ == "__main__":
    unittest.main()
