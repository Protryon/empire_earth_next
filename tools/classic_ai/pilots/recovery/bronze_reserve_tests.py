"""Check replay evidence before counting extra defense purchases."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bronze_reserve as defense
import bronze_pairs


class Reserve(unittest.TestCase):
    train = "EE-AI 350 p2 next next.cmd train n=1 a=3018 b=1 first=42 result=ok | w=12"
    receipt = "EE-AI 350 p2 next next.print classic_lua bronze.cover class=bow tech=3018 paid=1 | w=12"
    pay = "EE-AI 950 p2 next next.cmd research n=1 a=3 b=1 result=ok | f=5"

    def test_price_departures_and_follow_upgrades_without_counting_group_reports(self):
        report = "EE-AI 100 p2 next next.print classic_lua army."
        lines = [report + "march id=10 n=2 at=1 ids=11:inf02_spearman",
                 report + "march id=10 n=2 at=2 ids=12:inf02_spearman",
                 report + "swap id=10 old=12 new=18 type=inf04_phalanx",
                 report + "roster id=10 lost=2 units=11,18",
                 "EE-AI 200 p2 cp unit.death unit=inf02_spearman id=11 killer=1:b_guard_tower_copper:t",
                 "EE-AI 201 p2 cp unit.death unit=inf04_phalanx id=18 killer=1:arch03_simple_bowman:s",
                 "EE-AI 202 p2 cp unit.death unit=inf04_phalanx id=19 killer=1:arch03_simple_bowman:s",
                 "EE-AI 203 p2 cp unit.death unit=inf04_phalanx id=21 killer=1:inf04_short_sword:s"]
        rates = defense.costs.counter_pressure.march.escort.exchange.prices()
        spear, pike = rates["inf02_spearman"], rates["inf04_phalanx"]
        result = defense.loss_roles(lines, 2, 200, 203)
        self.assertEqual(result["priced"], spear + 2 * pike)
        self.assertEqual(result["tower_no_guns"], spear)
        self.assertEqual(result["archer_small"], pike)
        self.assertEqual(result["to_archer"], 2 * pike)
        self.assertEqual(result["to_infantry"], 0)
        lines[0] = lines[0].replace("inf02_spearman", "gun_siege04_catapult")
        with_gun = defense.loss_roles(lines, 2, 200, 203)
        self.assertEqual(with_gun["archer_departed"], pike)
        self.assertEqual(with_gun["archer_no_guns"], 0)
        with self.assertRaisesRegex(ValueError, "partial march"):
            defense.loss_roles(lines[:1], 2, 200, 203)

    def test_full_games_repeat_the_same_defender_as_the_initial_pair(self):
        changed = [self.train, self.receipt, self.pay]
        order = "train n=1 a=3018 b=1 first=42 result=ok"
        plain, variant = bronze_pairs.validate([[self.pay], changed], 2, 350, order)
        self.assertFalse(plain)
        self.assertEqual(variant, [(350, "bow", order)])
        for baseline, trial, at, expected in (
            (changed, changed, 350, order),
            ([], [], 350, order),
            ([], changed, 349, order),
            ([], changed, 350, order.replace("42", "41")),
            ([self.pay.replace("950", "250")], changed, 350, order),
        ):
            with self.assertRaises(ValueError):
                bronze_pairs.validate([baseline, trial], 2, at, expected)

    def test_require_corresponding_purchase(self):
        lines = [self.train, self.receipt]
        self.assertEqual(defense.purchases(lines, 1), [])
        hired, = defense.purchases(lines, 2)
        self.assertEqual(hired[:2], (350, "bow"))
        for invalid in ([self.receipt], [self.train, self.pay, self.receipt], lines * 2):
            with self.assertRaises(ValueError):
                defense.purchases(invalid, 2)
        for wrong in ("p2", "350", "3018", "n=1", "result=ok"):
            with self.assertRaises(ValueError):
                defense.purchases([self.train.replace(wrong, "other"), self.receipt], 2)

    def test_delayed_first_order_and_inactive_game(self):
        before = self.train.replace("350", "200")
        control = [before, self.pay]
        trial = [before, self.train, self.receipt, self.pay]
        paid = defense.purchases(trial, 2)
        defense.check_order(control, trial, 2, 250, paid)
        defense.check_order(control, control, 2, 250, [])
        for start, sequence in ((360, trial), (250, [self.train] + trial),
                                (250, [before, self.train.replace("3018", "3020"), *trial[1:]])):
            with self.assertRaises(ValueError):
                defense.check_order(control, sequence, 2, start, paid)
        with self.assertRaises(ValueError):
            defense.check_order(control, trial, 2, 250, [])

    def test_only_an_accepted_bronze_payment(self):
        other = [self.pay.replace("p2", "p1"), self.pay.replace("a=3", "a=4"),
                 self.pay.replace("n=1", "n=0"), self.pay.replace("ok", "refused"), self.train]
        self.assertIsNone(defense.bronze(other, 2))
        self.assertEqual(defense.bronze(other + [self.pay], 2), 950)
        reverse = [self.pay.replace("950", "225"), self.train, self.receipt]
        with self.assertRaisesRegex(ValueError, "saving for Bronze"):
            list(defense.score(reverse, 2, 200, [300], defense.purchases(reverse, 2)))

    def test_draw_at_hiring_keeps_the_existing_food_policy(self):
        with TemporaryDirectory() as name:
            root = Path(name)
            p = root / "scripts/classic_alt"
            p.mkdir(parents=True)
            rolls = defense.costs.rolls
            mod, line = rolls.HOOKS[defense.DECISION]
            code = line.encode()
            (p / mod).write_bytes(code)
            (p / "econ.lua").write_bytes(b"safe")
            rolls.write_arm(root, "safePlots", {"econ.lua": b"safe"})
            defense.replay.prepare(root, root, "safePlots", 1, 200, 5, decision=defense.DECISION)
            trial = root / "rngsafePlotsAt200R500"
            self.assertEqual((trial / mod).read_bytes(), rolls.alter(code, line, 200, 5))
            self.assertEqual((trial / "econ.lua").read_bytes(), b"safe")
            self.assertFalse((trial / "militia.lua").exists())


if __name__ == "__main__":
    unittest.main()
