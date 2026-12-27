"""Checks for the one-shot Copper intervention and paired score audit."""
from hashlib import sha256
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_roll as roll
import copper_scores as audit
import copper_stability as stats


class Copper(unittest.TestCase):
    def test_starting_early_does_not_allow_extra_draws(self):
        for offset, options in ((1, {}), (0, dict(world=True)), (0, dict(focus="land"))):
            with self.assertRaisesRegex(ValueError, "opening tests"):
                audit.load(None, 17, "early", (), offset, {}, from_start=True, **options)

    def test_private_imports_against_an_unmodified_opponent(self):
        shared = b'require("lib.groups")'
        private = b'require("classic_lua.trial_groups")'
        with tempfile.TemporaryDirectory() as d:
            opponent = Path(d)/"classic_alt"
            opponent.mkdir()
            (opponent/"main.lua").write_bytes(b'require("classic_alt.army")')
            (opponent/"army.lua").write_bytes(shared + b'\n' + shared)
            (opponent/"misc.lua").write_bytes(b'require("lib.tactics")')
            scripts = {"main.lua": b'require("classic_lua.army")', "army.lua": private + b'\n' + private,
                       "misc.lua": b'require("lib.tactics")'}
            expected = {k:sha256(v).hexdigest() for k, v in scripts.items()}
            self.assertEqual(audit.private_reference(opponent, scripts), expected)
            (opponent/"army.lua").write_bytes(shared + b'\n' + shared + b'\nreturn')
            self.assertNotEqual(audit.private_reference(opponent, scripts), expected)

    def test_private_group_module_requires_the_same_source(self):
        overlay = {"main.lua": "probe", "lib/groups.lua": "private"}
        scripts = {"main.lua": "probe", "trial_groups.lua": "private"}
        self.assertEqual(audit.overlay_files(overlay, scripts), set(scripts))
        self.assertEqual(audit.overlay_files({"main.lua": "probe"}, scripts), {"main.lua"})
        for bad in [{}, {"trial_groups.lua": "base"}]:
            with self.assertRaises(ValueError):
                audit.overlay_files(overlay, bad)
        with self.assertRaises(ValueError):
            audit.overlay_files(overlay | scripts, scripts)

    def test_opening_and_selection_order(self):
        source = Path(__file__).resolve().parents[4] / "data/ai/classic_lua/strategy.lua"
        main = source.read_bytes()
        choice = source.with_name("purchasing.lua").read_bytes()
        probe = roll.inject(main, 3)
        self.assertEqual(main, probe.replace(roll.PROBE.replace("COUNT", "3").encode(), b""))
        self.assertEqual(roll.probe_modules(source, 3, "all"), {"strategy.lua": probe})
        files = roll.probe_modules(source, 3, "land")
        self.assertEqual(files["strategy.lua"], probe)
        align = files["purchasing.lua"].decode("latin1")
        self.assertIn("for i = 1, 7 do pad[i]", align)
        self.assertLess(align.index(roll.FAVORITE), align.index("rng.align"))
        self.assertLess(align.index("rng.align"), align.index("cp.favorite_sea = choose_favorite"))
        reroll = roll.probe_modules(source, 3, "cav03_horseman")["purchasing.lua"].decode("latin1")
        self.assertEqual(choice.count(b"ai.random("), reroll.count("ai.random("))
        self.assertNotIn("rng.align", reroll)
        self.assertLess(reroll.index("local chosen = l[ai.random"), reroll.index('if class == "cav03_horseman"'))
        for n in (-1, 11):
            with self.assertRaises(ValueError):
                roll.inject(main, n)
        with self.assertRaises(ValueError):
            roll.inject(main, 1, 'horse"')
        with self.assertRaises(ValueError):
            roll.inject(probe, 1)
        with self.assertRaises(ValueError):
            roll.inject(b"empty", 1)

    def test_archived_selection_and_current_overlay(self):
        source = Path(__file__).resolve().parents[4] / "data/ai/classic_lua/strategy.lua"
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            archive = root / "main.lua"
            archive.write_bytes(source.read_bytes() + source.with_name("purchasing.lua").read_bytes())
            self.assertEqual(roll.probe_modules(archive, 3, "land"),
                             {"main.lua": roll.inject(archive.read_bytes(), 3, "land")})
            out = root / "arm/strategy.lua"
            roll.write_overlay(source, out, 3, "land")
            self.assertIn(b"rng.align", out.with_name("purchasing.lua").read_bytes())
            self.assertIn(b"rng.copper", out.read_bytes())
            out.unlink()
            with self.assertRaises(FileExistsError):
                roll.write_overlay(source, out, 3, "record")
            self.assertFalse(out.exists())

    def test_one_receipt_for_the_right_player(self):
        prefix = "EE-AI 100 p2 next next.print classic_lua rng.copper time=100 "
        zero = prefix+"count=0 draws= |"
        two = prefix+"count=2 draws=0,65535 |"
        self.assertEqual((100, ()), audit.parse_probe([zero], 2, 0))
        self.assertEqual((100, (0, 65535)), audit.parse_probe([two], 2, 2))
        for lines in ([], [two, two], [zero], [two.replace("p2", "p1")], [two.replace("65535", "65536")],
                      [two.replace("time=100", "time=99")], [two.replace("0,65535", "0")]):
            with self.assertRaises(ValueError):
                audit.parse_probe(lines, 2, 2)

    def test_world(self):
        log = "EE-STUDY WORLD ms=10 count=1 before=869948897 after=2133477664\n"
        self.assertEqual((10, 869948897, (2133477664,)), audit.world_probe(log, 1, 9))
        for msg in (log+log, log.replace("count=1", "count=2"), log.replace("7664", "7663"), ""):
            with self.assertRaises(ValueError):
                audit.world_probe(msg, 1, 9)
        with self.assertRaises(ValueError):
            audit.world_probe(log, 1, 11)

    def test_missed_copper_requires_a_verified_early_finish(self):
        report = {"epoch_ms": {"1": [1, 500, 900], "2": [1, 600]},
                  "players": [{"index": 1, "epoch": 2}, {"index": 2, "epoch": 1}]}
        audit.check_missed(report, ["ordinary game"], 2)
        self.assertTrue(all(v is None for v in audit.milestones([], 2, None, 1234).values()))
        with self.assertRaises(ValueError):
            audit.check_missed(report, [], 1)
        with self.assertRaises(ValueError):
            audit.check_missed(report, ["classic_lua rng.copper time=100"], 2)
        report["players"][1]["epoch"] = 2
        with self.assertRaises(ValueError):
            audit.check_missed(report, [], 2)

    def test_mixed_openings_fail_before_scoring(self):
        from types import SimpleNamespace
        series = {1: {7: {"ms": 100}}}
        actors = [SimpleNamespace(roll_ms=t, game=(None, None, series), seat=1) for t in (None, 10)]
        with self.assertRaisesRegex(ValueError, "inconsistent pre-Copper comparison"):
            list(audit.score(actors))

    def test_alignment_skips_two_selection_draws(self):
        prefix = "EE-AI 100 p2 next next.print classic_lua rng."
        pick = prefix+"land rolled=horse used=horse choices=mace,horse |"
        pad = prefix+"align land=horse count=2 draws=11,12 |"
        seen = {(8, "draw", 10): 11}
        args = ("land", 100, 2, 8, 8, seen, "test")
        self.assertEqual(("horse", "horse"), audit.favorite([pick, pad], *args))
        self.assertEqual(12, seen[8, "draw", 11])
        for bad in ([pick], [pick, pad.replace("11", "10")], [pick.replace("used=horse", "used=mace"), pad],
                    [pick, pad.replace("11,12", "11")]):
            with self.assertRaises(ValueError):
                audit.favorite(bad, *args)
        self.assertEqual(("horse", "mace"), audit.favorite(
            [pick.replace("used=horse", "used=mace")], "mace", *args[1:]))

    def test_different_orders_and_clocks(self):
        log = ["EE-AI 3 p1 next next.cmd train a=4 | f=3", "EE-AI 5 p2 next next.cmd move b=1 | f=0"]
        orig = list(audit.orders(log, 2))
        self.assertEqual((5, "move b=1", ""), audit.first_order(orig, []))
        self.assertEqual((None, "", ""), audit.first_order(orig, audit.orders([log[1][:-1]+"3"], 2)))
        self.assertEqual((4, "move b=1", "move b=1"), audit.first_order(orig, [(4, "move b=1")]))
        a = [(i, dict(ms=str(i), units="a", rng="b", ai="c")) for i in range(1, 4)]
        b = [(i, dict(fields)) for i, fields in a]
        b[0][1]["ai"] = "d"
        b[2][1]["rng"] = "a"
        self.assertEqual(dict(tick_ms=1, ai_ms=1, units_ms=None, rng_ms=3), audit.first_ticks(a, b))
        with self.assertRaises(ValueError):
            audit.first_ticks(a, a[:-1])
        with self.assertRaises(ValueError):
            audit.first_ticks(a, a[1:])

    def test_distinguishes_two_full_sites_from_three(self):
        sites = "p1 next next.print classic_lua supply.mines kind=iron want=18 sites="
        two = sites+"10:1,2:6:full/11:2,3:6:full/12:3,4:0:enemy"
        three = two.replace("0:enemy", "6:full")
        lines = ["EE-AI 4 "+three, "EE-AI 5 "+two, "EE-AI 6 p1 next next.cmd train n=1 result=ok reason=none",
                 "EE-AI 7 "+three.replace("p1", "p2"), "EE-AI 8 p1 next next.cmd train n=1 result=bad reason=off",
                 "EE-AI 9 "+three, "EE-AI 13 "+three.replace("iron", "gold")]
        row = audit.milestones(lines, 1, 5, 12)
        self.assertEqual((9, None, 6), (row["three_iron_ms"], row["three_gold_ms"], row["train_gap_ms"]))


class Comparisons(unittest.TestCase):
    def setUp(self):
        self.rows = [
            dict(seed=n, seat=n, policy=arm, offset=i, sample_ms=250, roll_ms=50, draws=str(i),
                 value=10*i + (n if arm == "test" else 0))
            for n in (1, 2) for i in range(3) for arm in ("base", "test")
        ]

    def test_shared_variance_cancels(self):
        pairs = stats.blocks(self.rows, "base", "test")
        data = stats.summarize(pairs, "value", 100)
        self.assertEqual(1.5, data["mean"])
        self.assertEqual(2, data["positive_maps"])
        self.assertEqual(6, data["positive_pairs"])
        self.assertEqual(0, data["sign_flips"])
        self.assertEqual(0, data["single_sd"])
        self.assertGreater(data["unpaired_sd"], 0)
        self.assertEqual(data, stats.summarize(pairs, "value", 100))

    def test_zero_does_not_reverse_sign(self):
        for row in self.rows:
            if row["policy"] == "test" and row["offset"] == 1:
                row["value"] = 10 if row["seed"] == 1 else 9
        self.assertEqual(1, stats.summarize(stats.blocks(self.rows, "base", "test"), "value", 50)["sign_flips"])

    def test_weaker_roll_can_move(self):
        for row in self.rows:
            if row["policy"] == "test":
                row["value"] = (20, -1, 11)[row["offset"]] + row["seed"]
        summary = stats.summarize(stats.blocks(self.rows, "base", "test"), "value", 50)
        self.assertEqual(0.5, summary["delta_min"])
        self.assertEqual(1.5, summary["delta_max"])
        self.assertEqual((0, 1), (summary["omit_min_low"], summary["omit_min_high"]))
        self.assertEqual((1, 2), (summary["omit_low"], summary["omit_high"]))

    def test_budget_uses_distinct_rolls_within_each_map(self):
        groups = [[-3, 3], [-3, 3]]
        self.assertEqual(0, stats.budget_sd(groups, 2))
        self.assertEqual(0.75, stats.budget_sd(groups, 1))
        self.assertEqual(2, stats.budget_sd([[1, 1], [5, 5]], 2, budget=2))
        for count in (0, 3, 4):
            with self.assertRaises(ValueError):
                stats.budget_sd(groups, count)

    def test_gold_requires_both_food_and_gold_and_an_iron_shortage(self):
        prefix = "EE-AI 100 p2 next next.print classic_lua rng."
        base = "inf03_maceman"
        horse = "cav03_horseman"
        price = prefix+"price iron=30 food=60 gold=60 |"
        for f, g, i, expected in ((60, 60, 29, horse), (60, 60, 30, base), (59, 60, 0, base), (60, 59, 0, base)):
            def pick(used):
                return (prefix+f"land rolled={base} used={used} choices={base},{horse} "
                        f"| f={f} w=400 s=0 g={g} i={i}")
            args = ("sparegold", 100, 2, 1194, 0, {}, "test")
            self.assertEqual((base, expected), audit.favorite([price, pick(expected)], *args))
            for bad in ([price, pick(horse if expected == base else base)], [pick(expected)]):
                with self.assertRaises(ValueError):
                    audit.favorite(bad, *args)

    def test_rejects_incomplete_pairs(self):
        for rows in (self.rows[1:], self.rows[2:], self.rows+self.rows[:1], self.rows[:6]):
            with self.assertRaises(ValueError):
                stats.blocks(rows, "base", "test")
        for key in ("seat", "roll_ms", "sample_ms", "draws"):
            with self.assertRaises(ValueError):
                stats.blocks([dict(self.rows[0], **{key: -1})]+self.rows[1:], "base", "test")


if __name__ == "__main__":
    unittest.main()
