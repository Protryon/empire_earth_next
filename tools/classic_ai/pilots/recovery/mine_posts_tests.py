"""Measure the same soldiers and the same resource over a bounded interval."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import mine_posts as posts


class Guard(unittest.TestCase):
    def setUp(self):
        self.start = (10, "next next.print classic_lua dispatch.watch id=4 site=7 kind=iron at=11,12 "
                          "workers=5 home=10 ids=1,2")
        self.stop = (50, "next next.print classic_lua dispatch.unwatch id=4 site=7 n=2 why=alarm reached=1")

    def test_first_post(self):
        at, site, troops, d = posts.post([self.start, self.stop, self.start])
        self.assertEqual((at, site, troops, d["stood_down"], d["reason"]), (10, 7, (1, 2), 50, "alarm"))
        self.assertNotIn("stood_down", posts.post([self.start])[3])
        self.assertEqual(posts.post([]), (None, None, (), {}))

    def test_wrong_post(self):
        for events in ([self.stop], [self.start, (55, self.stop[1].replace("site=7", "site=6"))],
                       [(10, self.start[1].replace("1,2", "2,2"))]):
            with self.assertRaises(ValueError):
                posts.post(events)

    def test_matching_roster_and_patch(self):
        events = [(10, "combat hit source=1"), (11, "combat hit source=1"), (12, "combat hit source=3"),
                  (16, "cp unit.death unit=guard id=2"), (20, "cp unit.death unit=guard id=1"),
                  (17, "next next.print classic_lua party.sent members=1,5"),
                  (18, "next next.print classic_lua push.sent members=1,3")]
        losses = [dict(site=site, at_ms=t) for site, t in ((6, 12), (7, 14), (7, 20))]
        self.assertEqual(posts.duty(events, losses, (1, 2), 7, 10, 20),
                         dict(guards_hit_enemy=1, guards_dead=1, miners_lost=1, raiders=1, assault=1,
                              deployed=1, first_loss_ms=14))


if __name__ == "__main__":
    unittest.main()
