"""First-order branch selection and affordability-call instrumentation."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import defender_rolls as d


class BranchTests(unittest.TestCase):
    def test_live_militia_stays_in_both_seats(self):
        a = dict(seed="105", seat="1", offset="0", policy="home", sample_ms="9000017", order_ms="")
        b = a | dict(policy=d.SLOT, order_ms="72")
        self.assertEqual(d.anchors([a, b], baseline="home"), {(105, 1): 72})
        with self.assertRaises(ValueError):
            d.anchors([a, b])
        self.assertEqual(d.overlays("home", "home"), ())
        self.assertEqual(d.overlays("home", d.SLOT), ("units.lua",))
        self.assertEqual(d.overlays("home", d.branch("home", 72, 1)), ("units.lua",))
        self.assertEqual(d.overlays(d.m.TOWER, d.m.TOWER), ("militia.lua",))
        self.assertEqual(d.overlays(d.m.TOWER, d.SLOT), ("militia.lua", "units.lua"))

    def test_short_follow_up_excludes_censored_deaths(self):
        samples = [(t, {}) for t in range(0, 300_001, 30_000)]
        partial = d.windows(samples, {1: (200, None)}, 100, 300_000)
        self.assertEqual(len(partial), 12)
        self.assertTrue(all(x is None for x in partial.values()))
        with self.assertRaisesRegex(ValueError, "missing samples"):
            d.windows(samples[:2], {}, 100, 300_100)

    def test_only_matched_reference_with_an_order_change(self):
        a = dict(seed="106", seat="2", offset="0", policy=d.m.TOWER, sample_ms="9000017", order_ms="")
        b = a | dict(policy=d.SLOT, order_ms="2704")
        self.assertEqual(d.anchors([a, b]), {(106, 2): 2704})
        single = b | dict(policy="oreSingle")
        self.assertEqual(d.anchors([a, single], "oreSingle"), {(106, 2): 2704})
        with self.assertRaises(ValueError):
            d.anchors([a, single])
        with self.assertRaises(ValueError):
            d.anchors([a, b], "oreSingle")
        for rows in ([b, a], [a, b]*2, [a, b | dict(order_ms="")], [a, b | dict(seat="1")],
                     [a, b | dict(offset="3")], [a, b | dict(sample_ms="9001100")]):
            with self.assertRaises(ValueError):
                d.anchors(rows)

    def test_one_draw_site_and_receipt(self):
        src = "other\n"+d.LINE+"    return true\nend\n"
        code = d.instrument(src, 41, 5)
        for marker in ("view.time == 41", "not memory.test_draw", "for i = 1, 5", "reserve.roll draws="):
            self.assertEqual(code.count(marker), 1)
        for text, t, n in (("", 1, 1), (src*2, 1, 1), (src, 0, 1), (src, 1, 0), (src, 1, 11)):
            with self.assertRaises(ValueError):
                d.instrument(text, t, n)

    def test_immediate_branch_requires_same_tick_purchase(self):
        left = ["history", "original"]
        right = ["history", "EE-AI 211 p1 next next.print classic_lua defense.thin metal=gold",
                 "EE-AI 211 p1 next next.cmd train n=1 a=1 b=1 result=ok reason=none"]
        d.funding.before_order(iter(left), iter(right), 1, 211, 211, same_tick=True)
        with self.assertRaises(ValueError):
            d.funding.before_order(iter(left), iter(right), 1, 210, 211, same_tick=True)

    def test_ignore_only_an_earlier_allowance_without_any_order_change(self):
        prior = "EE-AI 210 p1 next next.print classic_lua defense.thin metal=gold army=3 class=sword n=1 | g=9\n"
        current = prior.replace("210", "211")
        order = "EE-AI 211 p1 next next.cmd train n=1 a=1 b=1 result=ok reason=none"
        history = ["attack", "original"]
        probe = [prior, "attack", current, order]
        d.funding.before_order(iter(history), d.purchase_log(probe, 1, 211), 1, 211, 211, same_tick=True)
        for extra in (prior.replace("p1", "p2"), prior.replace("n=1", "n=3"),
                      order.replace("211", "210"), prior.replace("thin", "other"), current):
            with self.assertRaises(ValueError):
                d.funding.before_order(iter(history), d.purchase_log([extra, *probe], 1, 211),
                                       1, 211, 211, same_tick=True)


if __name__ == "__main__":
    unittest.main()
