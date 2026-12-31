from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import upgrade_orders as audit

TREE = {3052: ("irrigation", "0"), 4092: ("hardened_chisel_tech", "0")}


def receipt(t, player=1, tech=3052, result="ok"):
    return (f"EE-AI {t} p{player} next next.cmd research n=1 a={tech} b=1 first=5 "
            f"result={result} reason=none | f=21 w=15")


def marker(t, tech=3052):
    return f"EE-AI {t} p1 {audit.MARKER}id={tech} workers=14 | f=21 w=15"


class TestIrrigationWindows(unittest.TestCase):
    @staticmethod
    def ready(ms, player=1, food=104, wood=70):
        return (f"EE-AI {ms} p{player} {audit.READY}food={food} wood={wood} cost=75/75 "
                f"| f={food} w={wood} s=49 g=404 i=716")

    @staticmethod
    def paid(ms, wait):
        return f"EE-AI {ms} p1 {audit.IRRIGATION}id=3052 wait={wait} | f=39 w=10"

    def read(self, *lines):
        return list(audit.irrigation_windows(iter(lines), 1, TREE))

    def test_first_affordable_sample_and_same_tick_debit(self):
        row, = self.read(self.ready(10), self.ready(15, player=2, wood=100), receipt(20, player=2),
                         "EE-AI 25 p1 next next.view | f=105 w=85",
                         "EE-AI 30 p1 next next.view | f=114 w=85",
                         receipt(30).replace("f=21 w=15", "f=39 w=10"), self.paid(30, 20))
        self.assertEqual((row["ready_ms"], row["affordable_ms"], row["paid_ms"]), (10, 25, 30))
        self.assertEqual((row["wait_ms"], row["funded_wait_ms"], row["refusals"]), (20, 5, 0))
        self.assertEqual((row["charged_food"], row["charged_wood"]), (75, 75))

    def test_zero_wait_uses_actual_quote(self):
        row, = self.read(self.ready(5, food=78, wood=68).replace("75/75", "57/53"),
                         receipt(5), self.paid(5, 0))
        self.assertEqual((row["cost_food"], row["cost_wood"]), (57, 53))
        self.assertEqual((row["charged_food"], row["charged_wood"]), (57, 53))
        self.assertEqual((row["wait_ms"], row["funded_wait_ms"]), (0, 0))

    def test_refusal_and_new_window_do_not_move_the_first_clock(self):
        old, new, open_window = self.read(self.ready(10, wood=120), receipt(10, result="refused"),
                                         self.ready(30), receipt(45, tech=4092), receipt(50),
                                         self.paid(50, 20), self.ready(70))
        self.assertEqual((old["refusals"], old["affordable_ms"], old["paid_ms"]), (1, 10, None))
        self.assertEqual((new["ready_ms"], new["wait_ms"], new["refusals"]), (30, 20, 0))
        self.assertIsNone(new["charged_food"])
        self.assertIsNone(new["affordable_ms"])
        self.assertIsNone(new["funded_wait_ms"])
        self.assertIsNone(open_window["paid_ms"])

    def test_reject_false_payment_and_wrong_first_clock(self):
        with self.assertRaisesRegex(ValueError, "unmatched payment"):
            self.read(self.ready(5), receipt(5, result="refused"), self.paid(5, 0))
        with self.assertRaisesRegex(ValueError, "wait mismatch"):
            self.read(self.ready(5), receipt(6), self.paid(6, 0))
        self.assertEqual(self.read(receipt(5), self.ready(5, player=2)), [])


class TestGatherReturns(unittest.TestCase):
    @staticmethod
    def load(ms, player=1, unit=42, store=61, resource=6, carried=15):
        return (f"EE-AI {ms} p{player} - deposit unit={unit} cls=32 res={resource} "
                f"carried={carried} amount=19 bonus=0.250 store={store} t={ms}")

    def test_same_worker_store_and_full_cargo_on_both_sides(self):
        before = [self.load(t) for t in (40_000, 140_000, 260_000)]
        after = [self.load(t) for t in (580_000, 670_000, 750_000)]
        lines = before + [receipt(400_000, tech=4092), self.load(450_000)] + after
        row, = audit.gather_returns(iter(lines), 1, TREE)
        self.assertEqual((row["before"], row["after"]), (2, 2))
        self.assertEqual((row["before_ms"], row["after_ms"], row["change_ms"]), (110_000, 85_000, -25_000))
        for change in (dict(player=2), dict(unit=2), dict(store=2), dict(resource=5), dict(carried=12)):
            different = lines[:-3] + [self.load(580_000, **change)] + after[1:]
            self.assertEqual(list(audit.gather_returns(different, 1, TREE)), [])
        for order in (receipt(400_000, tech=4092, result="failed"), receipt(400_000, 2, 4092), receipt(400_000)):
            self.assertEqual(list(audit.gather_returns(before + [order] + after, 1, TREE)), [])

    def test_unrelated_deposit_interrupts_a_trip_and_another_seat_does_not(self):
        before = [self.load(t) for t in (50_000, 150_000, 250_000)]
        after = [self.load(t) for t in (600_000, 690_000, 780_000)]
        for player in (1, 2):
            lines = before + [receipt(400_000, tech=4092), after[0], self.load(625_000, player, resource=2)] + after[1:]
            self.assertEqual(len(list(audit.gather_returns(lines, 1, TREE))), int(player == 2))


class TestCatapults(unittest.TestCase):
    def test_count_each_weapon_once_even_across_multiple_marches(self):
        log = [
            "EE-GAME 1 p1 epoch to=5",
            "EE-AI 2 p1 next next.print classic_lua army.march id=23 ids=10:gun_siege04_catapult,11:inf04_phalanx",
            "EE-AI 3 p1 next next.print classic_lua army.march id=24 ids=10:gun_siege04_catapult",
            receipt(4, tech=6090, result="refused"), receipt(5, player=2, tech=6090),
            receipt(6, tech=6090),
            "EE-GAME 7 p1 epoch to=6",
            "EE-AI 7 p1 combat hit source=12 victim=80 owner=2 hp=130",
            "EE-AI 7 p2 combat hit source=80 victim=12 owner=1 hp=20",
            "EE-AI 8 p1 next next.print classic_lua army.march id=25 ids=20:gun_siege04_catapult",
            "EE-AI 9 p1 next next.print classic_lua army.swap id=24 old=10 new=12 type=gun_siege06_trebuchet",
            "EE-AI 10 p1 combat hit source=10 victim=80 owner=2 hp=45",
            "EE-AI 11 p1 combat hit source=12 victim=80 owner=2 hp=220",
            "EE-AI 12 p1 combat hit source=12 victim=11 owner=1 hp=20",
            "EE-AI 13 p3 combat hit source=85 victim=12 owner=1 hp=40",
            "EE-AI 14 p1 next next.print classic_lua party.swap old=12 new=13",
            "EE-AI 15 p1 combat hit source=13 victim=85 owner=3 hp=12",
            "EE-AI 16 p1 cp unit.death unit=pathpoint id=13",
            "EE-AI 17 p1 cp unit.death unit=cannon id=13 killer=3:cavalry:s",
        ]
        row, = audit.catapults(log, 1, {6090: ("trebuchet_upgrade", "7")})
        self.assertEqual((row["unit"], row["group"], row["marches"]), (10, 23, 2))
        self.assertEqual((row["paid"], row["advance"], row["swap"], row["replacement"]), (6, 7, 9, 12))
        self.assertEqual((row["first"], row["as_cat"], row["after"]), (7, 45, 362))
        self.assertEqual((row["hit"], row["death"], row["enemy"]), (7, 17, "3:cavalry:s"))

    def test_follow_phalanx_and_separate_the_two_technologies(self):
        log = [
            "EE-GAME 1 p1 epoch to=5", receipt(2, tech=6090),
            "EE-AI 3 p1 next next.print classic_lua army.march id=9 ids=10:inf04_phalanx,11:gun_siege04_catapult",
            "EE-AI 4 p1 combat hit source=10 victim=20 owner=3 hp=12", receipt(5, tech=6082),
            "EE-AI 6 p1 next next.print classic_lua army.swap old=10 new=22 type=inf06_pikeman",
            "EE-AI 7 p1 combat hit source=22 victim=21 owner=3 hp=36",
        ]
        tree = {6090: ("trebuchet_upgrade", "7"), 6082: ("pikeman_upgrade", "7")}
        foot, = audit.phalanxes(log, 1, tree)
        gun, = audit.catapults(log, 1, tree)
        self.assertEqual((foot["unit"], foot["paid"], foot["as_phalanx"], foot["after"]), (10, 5, 12, 36))
        self.assertEqual((gun["unit"], gun["paid"], gun["as_cat"], gun["after"]), (11, 2, 0, 0))

    def test_observed_payment_does_not_infer_conversion_or_death(self):
        log = [
            "EE-GAME 1 p2 epoch to=5", receipt(2, player=2, tech=6090),
            "EE-AI 3 p2 next next.print classic_lua army.march id=9 ids=50:gun_siege04_catapult",
            "EE-AI 4 p1 next next.print classic_lua army.swap old=50 new=51",
            "EE-AI 5 p2 cp unit.death unit=pathpoint id=50",
        ]
        row, = audit.catapults(log, 2, {6090: ("trebuchet_upgrade", "7")})
        self.assertEqual(row["paid"], 2)
        for field in ("advance", "first", "swap", "death"):
            self.assertIsNone(row[field])
        self.assertEqual(list(audit.catapults(log, 1, TREE)), [])


class TestImprovements(unittest.TestCase):
    before = "EE-AI 88 p2 next next.event kind=unit_lost | f=169 w=195 s=215 g=247 i=27"
    receipt = ("EE-AI 88 p2 next next.cmd improve n=1 a=104 b=11 ids=360adb70 first=33554709 "
               "result=ok reason=none | f=169 w=95 s=215 g=147 i=27")
    paid = "EE-AI 88 p2 next next.print classic_lua army.primary class=catapult n=3 stat=11 level=1 cost=200"

    def read(self, *lines):
        return list(audit.improvements(lines, 2, {104: "catapult", 462: "tower"}))

    def test_primary_range_with_observed_payment(self):
        row, = self.read(self.before, self.receipt.replace("p2", "p1"), self.receipt, self.paid)
        self.assertEqual((row["source"], row["units"], row["unit"], row["attribute"], row["level"]),
                         ("primary", 3, 33554709, 11, 1))
        self.assertEqual((row["debit"], row["quote"]), (200, 200))
        self.assertIsNone(self.read(self.before.replace("88", "87"), self.receipt, self.paid)[0]["debit"])

    def test_tower_and_unmarked_order(self):
        tower = f"EE-AI 88 p2 {audit.TOWER}class=tower id=33554709 level=1 price=0/0/175/0/0"
        one, two = self.read(self.receipt, self.receipt.replace("a=104", "a=462"), tower)
        self.assertIsNone(one["source"])
        self.assertEqual((two["source"], two["name"], two["quote"]), ("tower", "tower", 175))
        with self.assertRaisesRegex(ValueError, "unmatched"):
            self.read(self.receipt.replace("a=104", "a=462"), tower.replace("33554709", "1"))

    def test_refuse_mismatched_or_duplicate_notices(self):
        failed = self.receipt.replace("n=1", "n=0").replace("ok reason=none", "refused reason=cannot_afford")
        self.assertEqual(self.read(failed)[0]["result"], "refused")
        for lines in ([self.receipt.replace("p2", "p1")], [failed], [self.receipt.replace("88", "87")],
                      [self.receipt.replace("a=104", "a=462")], [self.receipt.replace("b=11", "b=9")],
                      [self.receipt, self.paid]):
            with self.subTest(lines=lines), self.assertRaisesRegex(ValueError, "unmatched"):
                self.read(*lines, self.paid)
        for broken in (self.receipt.replace("adb70", "adb71"), self.receipt.replace("n=1", "n=0")):
            with self.assertRaisesRegex(ValueError, "bad improvement receipt"):
                self.read(broken)


class TestUpgradeOrders(unittest.TestCase):
    def test_irrigation_wait_is_only_attached_to_the_exact_payment(self):
        paid = "EE-AI 8000 p1 next next.print classic_lua irrigation.paid id=3052 wait=0"
        order = receipt(8000)
        rows = list(audit.orders([order, paid, receipt(9001), paid.replace("8000", "9001").replace("wait=0", "wait=44"),
                                  receipt(10000)], 1, TREE))
        self.assertEqual([r["irrigation_wait_ms"] for r in rows], [0, 44, None])
        for lines in ([paid], [order, paid, paid], [order, paid.replace("wait=0", "wait=-1")],
                      [receipt(8000, player=2), paid], [receipt(7999), paid], [receipt(8000, result="failed"), paid],
                      [receipt(8000, tech=4092), paid.replace("3052", "4092")],
                      [order, marker(8000), paid], [order, paid, marker(8000)]):
            with self.subTest(lines=lines), self.assertRaisesRegex(ValueError, "unmatched"):
                list(audit.orders(lines, 1, TREE))

    def test_university_order_needs_its_own_receipt(self):
        tree = {**TREE, 3055: ("oil_lamp", "0")}
        paid = "EE-AI 42 p1 next next.print classic_lua town.paid id=3055 name=oil_lamp"
        order = receipt(42, tech=3055)
        rows = list(audit.orders([order, paid, receipt(45, tech=3055)], 1, tree))
        self.assertEqual([(r["town"], r["name"], r["crew"]) for r in rows],
                         [(True, "oil_lamp", None), (False, "oil_lamp", None)])
        for lines in ([paid], [order, paid, paid], [order, paid.replace("oil_lamp", "philosophy")],
                      [order, paid, marker(42, 3055)], [order, marker(42, 3055), paid],
                      [receipt(42, player=2, tech=3055), paid], [receipt(42, tech=3055, result="failed"), paid]):
            with self.subTest(lines=lines), self.assertRaisesRegex(ValueError, "unmatched"):
                list(audit.orders(lines, 1, tree))

    def test_payment_uses_entered_age_and_exact_seat(self):
        rows = list(audit.orders([
            receipt(90, tech=2), "EE-GAME 153 p1 epoch to=2",
            receipt(180), receipt(180, player=2), marker(180), receipt(181, tech=3),
            receipt(182), "EE-GAME 193 p1 epoch to=3", receipt(194, tech=4092),
        ], 1, TREE))
        self.assertEqual([(r["name"], r["ms"], r["epoch"], r["entered_ms"], r["crew"]) for r in rows], [
            ("irrigation", 180, 2, 153, 14), ("irrigation", 182, 2, 153, None),
            ("hardened_chisel_tech", 194, 3, 193, None),
        ])

    def test_refusals_and_retries_stay_visible(self):
        rows = list(audit.orders([receipt(9, result="failed"), receipt(9), marker(9)], 1, TREE))
        self.assertEqual([(r["result"], r["crew"]) for r in rows], [("failed", None), ("ok", 14)])
        self.assertIsNone(rows[0]["entered_ms"])

    def test_mismatched_receipts_are_not_payments(self):
        for lines in ([receipt(10, player=2)], [receipt(9)], [receipt(10, tech=4092)],
                      [receipt(10, result="failed")], [receipt(10), marker(10)]):
            with self.subTest(lines=lines), self.assertRaisesRegex(ValueError, "unmatched"):
                list(audit.orders([*lines, marker(10)], 1, TREE))

    def test_planned_line_with_no_units_is_a_real_order(self):
        tree = {**TREE, 4082: ("phalanx_upgrade", "7")}
        paid = f"EE-AI 81 p1 {audit.LINE}id=4082 name=phalanx_upgrade epoch=3 units=0"
        lines = ["EE-GAME 80 p1 epoch to=3", receipt(81, tech=4082)]
        row, = audit.orders([*lines, paid], 1, tree)
        self.assertEqual((row["units"], row["crew"], row["entered_ms"]), (0, None, 80))
        for wrong in (paid.replace("units=0", "units=-1"), paid.replace("epoch=3", "epoch=4"),
                      paid.replace("phalanx", "other"), marker(81, tech=4082)):
            with self.subTest(wrong=wrong), self.assertRaisesRegex(ValueError, "unmatched"):
                list(audit.orders([*lines, wrong], 1, tree))

    def test_conversion_notices_require_one_successful_command(self):
        tree = {3051: ("copper_tower_upgrade", "7")}
        paid = f"EE-AI 99 p1 {audit.LINE}id=3051 name=copper_tower_upgrade epoch=2 units=4"
        for lines in ([receipt(98, tech=3051)], [receipt(99, tech=3051, result="failed")],
                      [receipt(99, tech=3051), paid]):
            with self.subTest(lines=lines), self.assertRaisesRegex(ValueError, "unmatched"):
                list(audit.orders([*lines, paid], 1, tree))

    def test_reject_unreadable_command(self):
        with self.assertRaisesRegex(ValueError, "malformed"):
            list(audit.orders(["EE-AI 1 p1 next next.cmd research n=1"], 1, TREE))


if __name__ == "__main__":
    unittest.main()
