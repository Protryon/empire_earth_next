from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import battery_slots as slots


def plan(t, stage, size, count, opened, asked=0):
    return (f"EE-AI {t} p2 next next.print classic_lua battery.{stage} id=4 epoch=3 filled={size} slots={count} "
            f"guns=1 outside=1 open={opened} asked={asked} free=0 match=0 taken=0 paid=1 waiting=2 "
            "obsolete=0 shops=1 idle=0 | f=630 w=500 s=0 g=190 i=55")


class BatterySlots(unittest.TestCase):
    request = plan(100, "request", 2, 20, 4)
    release = plan(200, "release", 13, 8, 2, 2)
    gather = plan(210, "gather", 13, 0, 0)
    march = "EE-AI 220 p2 next next.print classic_lua army.march id=4 n=2 at=1 ids=7:gun_siege04_catapult,8:pike"
    roster = "EE-AI 220 p2 next next.print classic_lua army.roster id=4 lost=1 at=3,4 units=7,8"

    def test_tracks_the_issued_roster_separately(self):
        lines = [self.request, self.release, self.gather, self.march, self.roster]
        item, = slots.observe(lines, 2)
        self.assertEqual((item["size"], item["wanted"], item["unfilled"], item["paid"]), (22, 4, 2, 1))
        self.assertEqual((item["gathered"], item["marched"], item["weapons"]), (1, 2, 1))
        self.assertEqual(slots.observe(lines, 1), [])

    def test_expiry_and_unfinished_groups(self):
        row, = slots.observe([self.request, self.release.replace(".release", ".expire")], 2)
        self.assertEqual(row["release"], "expire")
        self.assertIsNone(row["marched"])
        self.assertIsNone(row["weapons"])
        self.assertEqual(slots.observe([self.release], 2), [])

    def test_rejects_impossible_history(self):
        for extra in ([self.request], [self.release, self.release], [self.march, self.roster],
                      [self.gather, self.release], [self.release.replace("free=0 match=0", "free=0 match=1")],
                      [self.release.replace("asked=2", "asked=3")], [plan(99, "gather", 1, 0, 0)]):
            with self.assertRaises(ValueError):
                slots.observe([self.request, *extra], 2)


if __name__ == "__main__":
    unittest.main()
