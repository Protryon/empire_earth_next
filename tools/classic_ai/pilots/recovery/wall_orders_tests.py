"""Verify wall order attribution, sighting age, and real build receipts."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import wall_orders as walls


class WallTrips(unittest.TestCase):
    def test_filtered_job_and_missing_loss_record(self):
        original = dict(action="repair")
        site = dict(unit="b_wall_bronze", id=800, previous_hit_age_ms=31_000)
        death = dict(ms=3_600_000, before_contact=dict(action="move"),
                     before_recall=original, site_before_recall=site)
        result = walls.previous_job([death, dict(death, ms=3_599_999), dict(death, site_before_recall={"id": 802})])
        self.assertEqual(result, dict(deaths=2, repair=2, wall=1, unknown=1, recent=1, busiest=800, peak=1))

    def test_intermediate_raid_only(self):
        d = {"from": "10,5", "at": "35,5"}
        self.assertTrue(walls.crossed(d, 25, 11))
        for x, y in ((25, 12), (5, 6), (10, 5), (29, 5), (37, 4)):
            self.assertFalse(walls.crossed(d, x, y))

    def test_only_accepted_repairs(self):
        notice = "EE-AI 10 p1 next next.print classic_lua militia.zone at=25,5 source=militia"
        body = "p1 next next.print classic_lua repair.wall id=800 worker=400 from=10,5 at=35,5 wait=0"
        order = "p1 next next.cmd repair n=1 a=800 first=400 result=ok"
        for ms, recent in [(30009, True), (30010, False)]:
            prefix = f"EE-AI {ms} "
            lines = [notice, prefix+body, prefix+order]
            accepted, _, _, _ = walls.dispatch(lines, 1, ms)
            self.assertEqual(accepted[ms, 400, 800]["crossing"], recent)
            self.assertFalse(walls.dispatch([notice, prefix+body, prefix+order.replace("ok", "fail")], 1, ms)[0])
            with self.assertRaises(ValueError):
                walls.dispatch(lines[:-1], 1, ms)

    def test_tower_needs_purchase_and_real_damage(self):
        built = "EE-AI 23 p1 next next.cmd build n=1 b=44 first=31 result=ok"
        message = "EE-AI 23 p1 next next.print classic_lua repair.guard tower=44 worker=31 result=ok"
        hit = "EE-AI 30 p1 combat hit source=44 victim=2 owner=2"
        self.assertEqual(walls.dispatch([built, message, hit], 1, 30)[3]["hits"], 1)
        with self.assertRaises(ValueError):
            walls.dispatch([built.replace("b=44", "b=45"), message], 1, 30)


if __name__ == "__main__":
    unittest.main()
