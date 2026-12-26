"""A unit swap must not change the arena, price, initiative or anything else in the roster."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import guard_mix as mix


def fixture():
    return [dict(panel="first", seed=b.seed, label=b.label, gap=b.gap, seat=b.seat, guards=len(b.defense)-3,
                 site="50,50,1,0", attacking=b.attack, defense=mix.s.cost(b.defense),
                 facing=b.facing, width=b.width, epoch=b.epoch, **mix.factors(b),
                 total_net=100 if mix.factors(b)["missile"] == mix.s.BOW else -20,
                 guns_lost=0, lost=1, guards_lost=2, towers_down=0, rear_kill=0)
            for b in mix.schedule("first")]


class GuardMix(unittest.TestCase):
    def test_replay_and_prices(self):
        for panel in mix.PANELS:
            cases = list(mix.schedule(panel))
            self.assertEqual(len(cases), 128)
            self.assertEqual(len({b.encounter() for b in cases}), 128)
            self.assertEqual({b.seat for b in cases}, {1, 2})
            self.assertEqual({mix.s.cost(b.defense[3:]) for b in cases}, {2480, 3100})
            for b in cases:
                self.assertEqual(mix.s.Battle.read(b.record()), b)
                self.assertEqual(b.attack, mix.ATTACKS[b.label])
                self.assertEqual(b.response, "hunt")

    def test_one_change_at_a_time(self):
        rows = fixture()
        report = list(mix.report(rows))
        self.assertEqual(len(report), 6)
        for r in report:
            self.assertEqual(r["pairs"], 32)
            gain = 120 if r["axis"] == "missile" else 0
            self.assertEqual(r["gain"], gain*32)
            self.assertEqual(r["median_gain"], gain)
            self.assertEqual(r["better"], 32 if gain else 0)
            self.assertEqual(r["worse"], 0)
        for axis in mix.AXES:
            for a, b in mix.pairs(rows, axis):
                self.assertEqual({k for k in mix.AXES if a[k] != b[k]}, {axis})

    def test_bad_pairing(self):
        rows = fixture()
        for changed in (rows[:-1], rows+[rows[0]], [rows[0] | {"site": "9,8,1,0"}]+rows[1:],
                        [rows[0] | {"defense": 1}]+rows[1:]):
            with self.assertRaises(ValueError):
                list(mix.report(changed))

    def test_mixed_line_is_invalid(self):
        case = next(mix.schedule("second"))
        guard = list(case.defense)
        guard[4] = mix.s.PIKE
        with self.assertRaises(ValueError):
            mix.factors(mix.replace(case, defense=tuple(guard)))

    def test_equipment_at_constant_age_and_price(self):
        for panel in mix.AGES:
            rows = []
            for meta, b in mix.entries(panel):
                self.assertEqual(mix.s.Battle.read(b.record()), b)
                self.assertEqual((b.epoch, b.attack), (5, mix.ATTACKS["column"]))
                self.assertEqual(b.defense[:3], (meta["tower"],)*2+(mix.s.BARRACKS,))
                guard = (meta["line"], meta["line"], meta["missile"], meta["cavalry"])
                n = len(b.defense[3:]) // 4
                self.assertIn(n, (8, 10))
                self.assertEqual(b.defense[3:], guard*n)
                self.assertEqual(mix.s.cost(guard), 310)
                self.assertEqual(mix.s.cost((meta["tower"],)), 175)
                rows.append(dict(panel=panel, seed=b.seed, label=b.label, gap=b.gap, seat=b.seat,
                                 guards=n*4, site=b.footprint, attacking=b.attack, defense=mix.s.cost(b.defense),
                                 facing=b.facing, width=b.width, epoch=b.epoch, **meta,
                                 total_net=60 if meta["tower"] == mix.s.TOWER else -20,
                                 guns_lost=0, lost=1, guards_lost=2, towers_down=0, rear_kill=0))
            effects = list(mix.report(rows))
            self.assertEqual([r["axis"] for r in effects], list(mix.UPGRADES))
            for r in effects:
                self.assertEqual((r["pairs"], r["mean_gain"]), (64, 80 if r["axis"] == "tower" else 0))
            for change in ({"epoch": 3}, {"label": "battery"}, {"tower": "missing"}, {"site": ()}):
                with self.assertRaises(ValueError):
                    list(mix.report([rows[0] | change]+rows[1:]))

    def test_reserves_keep_the_same_budget_and_terrain(self):
        for panel in mix.RESERVES:
            rows = []
            for meta, b in mix.entries(panel):
                self.assertEqual(mix.s.cost(b.defense[3:]), meta["budget"])
                self.assertEqual(b.epoch, 5 if b.label == "column" else 3)
                self.assertEqual(mix.s.Battle.read(b.record()), b)
                rows.append(dict(panel=panel, seed=b.seed, label=b.label, gap=b.gap, seat=b.seat,
                                 site=b.footprint, attacking=b.attack, defense=mix.s.cost(b.defense),
                                 facing=b.facing, width=b.width, epoch=b.epoch, **meta,
                                 total_net=5 if meta["variant"] == "standing" else 1,
                                 guns_lost=0, lost=1, guards_lost=2, towers_down=0, rear_kill=0))
            self.assertEqual(len(rows), 128)
            effects = list(mix.report(rows))
            self.assertEqual(len(effects), 12)
            for effect in effects:
                self.assertEqual((effect["pairs"], effect["gain"]), (8, 32))
            for changed in (rows[:-1], rows+rows[:1], rows[8:],
                            [rows[0] | {"site": ()}]+rows[1:],
                            [rows[0] | {"budget": 2520}]+rows[1:]):
                with self.assertRaises(ValueError):
                    list(mix.report(changed))


if __name__ == "__main__":
    unittest.main()
