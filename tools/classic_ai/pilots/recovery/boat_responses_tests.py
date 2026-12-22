"""Check hit, command and delivery evidence for a boat ordered to shelter."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from boat_responses import losses_from_start, observations


class BoatResponseTests(unittest.TestCase):
    def setUp(self):
        self.lines = [
            "EE-AI 980 p1 combat hit source=77 victim=20 owner=2 x=8 y=5 hp=34",
            "EE-AI 980 p2 - navalflee boats units=0",
            "EE-AI 1000 p2 next next.cmd move n=1 a=3 b=5 first=20 result=ok",
            "EE-AI 1000 p2 - next.print classic_lua sea.withdraw boat=20 from=8,5 to=3,5 "
            "enemy=s04_bronze_frigate pos=10,5 d=4 clear=49 attacker=77 tower=11 center=5,5 range=400 sea=1",
            "EE-AI 21000 p2 next next.print classic_lua sea.arrival boat=20 tower=11 under=1",
            "EE-AI 49100 p2 - deposit unit=21 res=2 cls=108 amount=20",
            "EE-AI 51000 p2 - deposit unit=20 res=2 cls=108 amount=20",
            "EE-AI 70000 p2 next next.death unit=boat x=-10000 y=-10000 d=-1 id=20",
            "EE-AI 360000 p2 next next.death unit=boat id=20 x=7 y=2",
        ]

    def read(self, end=301000, **kwargs):
        return observations(self.lines, 2, end, **kwargs)[0]

    def test_single_boat_hit_and_delivery(self):
        r = self.read()
        self.assertEqual((r["naval_calls"], r["empty"], r["selected"]), (1, 1, 0))
        self.assertEqual((r["tower_destinations"], r["released_under_tower"]), (1, 1))
        self.assertEqual((r["first_delay_ms"], r["first_paid_5m"], r["lost_5m"]), (20, 20, 0))
        self.assertIsNone(self.read(300900)["first_paid_5m"])

    def test_approach_and_sailing_time(self):
        line = self.lines[3]
        self.lines[3] = line + " shot=500 speed=65"
        self.assertEqual(self.read()["tower_destinations"], 1)
        self.lines[3] = line + " shot=650 speed=65"
        with self.assertRaisesRegex(ValueError, "uncovered"):
            self.read()
        self.lines[3] = line + " shot=500 speed=10"
        with self.assertRaisesRegex(ValueError, "too far"):
            self.read()

    def test_which_unit_was_hit_and_moved(self):
        for i, old, new, message in [
                (0, "source=77", "source=78", "missing attack"),
                (0, "owner=2", "owner=1", "missing attack"),
                (2, "first=20", "first=19", "receipt"),
                (2, "a=3", "a=7", "receipt"),
                (2, "n=1", "n=3", "receipt"),
                (2, "ok", "failed", "receipt"),
                (3, "clear=49", "clear=65", "invalid retreat"),
                (3, "center=5,5", "center=8,5", "outside tower"),
                (3, "sea=1", "sea=0", "outside tower"),
                (4, "tower=11", "tower=12", "return to work")]:
            with self.subTest(i=i, change=new):
                original = self.lines[i]
                self.lines[i] = original.replace(old, new)
                with self.assertRaisesRegex(ValueError, message):
                    self.read()
                self.lines[i] = original

    def test_observation_requires_no_move_and_a_timeout_is_not_cover(self):
        self.lines[4] = self.lines[4].replace("under=1", "under=0")
        self.assertEqual(self.read()["released_under_tower"], 0)
        self.lines[3] = self.lines[3].replace("withdraw", "exposed")
        del self.lines[4]
        del self.lines[2]
        self.assertEqual(self.read(observer=True)["choices"], 1)
        with self.assertRaisesRegex(ValueError, "wrong naval"):
            self.read()

    def test_production_pause_requires_two_losses(self):
        self.lines.extend([
            "EE-AI 390000 p2 next next.death unit=boat id=21 x=7 y=1",
            "EE-AI 390140 p2 - next.print classic_lua sea.pause boat=21 last=20 until_ms=510140",
        ])
        self.assertEqual(self.read(410000)["pauses"], 1)
        self.lines.pop(-2)
        with self.assertRaisesRegex(ValueError, "missing sinking"):
            self.read(410000)

    def test_boat_lifetimes_and_dock_orders(self):
        lines = self.lines[:8] + [
            "EE-AI 600000 p2 next next.cmd gather n=1 a=4 first=20 result=ok",
            "EE-AI 689000 p2 next next.cmd gather n=1 a=4 first=20 result=ok",
            "EE-AI 690000 p2 next next.death unit=boat id=20 x=7 y=2",
            "EE-AI 701000 p2 next next.cmd train n=2 a=2000 b=3 first=9 result=ok",
            "EE-AI 701000 p2 next next.cmd train n=1 a=2000 b=1 first=10 result=ok",
            "EE-AI 702000 p2 next next.cmd gather n=1 a=4 first=23 result=ok",
            "EE-AI 730000 p2 next next.death unit=boat id=23 x=15 y=2",
            "EE-AI 731000 p2 next next.death unit=boat id=24 x=15 y=2",
        ]
        r = losses_from_start(lines, 2, 730000)
        self.assertEqual((r["lost_boats"], r["fishing_food"], r["lost_without_delivery"]), (2, 40, 1))
        self.assertEqual((r["lost_30s_from_first_gather"], r["lost_near_previous_2m"]), (1, 1))
        self.assertEqual((r["ordered_after_first_loss"], r["most_at_one_dock"]), (3, 2))

    def test_strict_standoff_and_release_geometry(self):
        self.lines[3] += " shot=400 speed=65"
        self.lines[4] += " pos=2,5 center=5,5 range=400 reason=covered"
        with self.assertRaisesRegex(ValueError, "superior range"):
            self.read(require_advantage=True)
        self.lines[3] = self.lines[3].replace("shot=400", "shot=300")
        self.assertEqual(self.read(require_advantage=True)["released_under_tower"], 1)
        self.lines[4] = self.lines[4].replace("pos=2,5", "pos=10,5")
        with self.assertRaisesRegex(ValueError, "invalid release"):
            self.read(require_advantage=True)
        self.lines[4] = self.lines[4].replace("under=1", "under=0").replace("covered", "timeout")
        with self.assertRaisesRegex(ValueError, "invalid release"):
            self.read(require_advantage=True)
        self.lines[4] = self.lines[4].replace("21000", "46000")
        self.assertEqual(self.read(require_advantage=True)["released_under_tower"], 0)
        self.lines[4] = self.lines[4].replace("46000", "2000").replace("timeout", "tower_lost").replace("range=400", "range=0")
        self.assertEqual(self.read(require_advantage=True)["released"], 1)


if __name__ == "__main__":
    unittest.main()
