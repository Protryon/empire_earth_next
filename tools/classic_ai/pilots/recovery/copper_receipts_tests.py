"""Regression checks for target, building and spending receipts."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_payment_gaps as cash
import copper_repair_watch as watch
import copper_weapon_targets as weapons


def log(ms, body, seat=1, stock="g=15 i=0"):
    return f"EE-AI {ms} p{seat} {body} | f=0 w=25 s=0 {stock}"


class Targets(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        db = weapons.confirm.battles.exchange.TREE.parent
        cls.objects = weapons.table(db/"dbobjects.csv")
        cls.families = weapons.table(db/"dbfamily.csv")

    def event(self, kind="inf02_sampson", enemy="citizen", who=1, send=1, aim=-1):
        body = (f"next next.print classic_lua attack.immune id=3 class={kind} at=59,46 target=21 "
                f"enemy={enemy} kind=citizen task=attack role=army aim={aim} send={send}")
        return next(weapons.receipts([log(500, body, who)], 1, self.objects, self.families))

    def test_real_weapons(self):
        self.assertEqual({name for name, r in self.families.items() if float(r["mDamage[19]"])},
                         weapons.STRUCTURES)
        for kind in ("inf02_sampson", "siege04_ram", "siege06_heavy_ram"):
            self.assertEqual(self.event(kind)["ammo"], 19)
            for enemy in ("b_guard_tower_bronze", "b_settlement", "b_wall_copper"):
                with self.assertRaises(ValueError):
                    self.event(kind, enemy)
        with self.assertRaises(ValueError):
            self.event("gun_siege04_catapult")
        self.assertEqual(self.event("domestic_wolf", "b_settlement")["family"], "building")

    def test_only_same_seat_and_actual_repeats(self):
        with self.assertRaises(ValueError):
            self.event(who=2)
        with self.assertRaises(ValueError):
            self.event(send=0)
        self.assertEqual(self.event(send=0, aim=21)["sent"], 0)

    def test_hits_deposits_and_group_membership(self):
        attack = "next next.cmd attack n=3 a=21 b=0 ids=1a first=3 result=ok reason=none"
        hit = "combat hit source=3 victim=17 owner=2 x=2 y=0 hp=16"
        lines = [log(100, "- deposit unit=8 cls=1 res=5 amount=30 store=17 t=100", 2),
                 log(400, hit), log(500, attack), log(501, attack.replace("ok", "refused")),
                 log(502, attack.replace("first=3", "first=6")), log(510, hit, 2),
                 log(515, hit.replace("=16", "=0")), log(520, hit), log(530, hit),
                 log(540, "next next.death unit=citizen x=2 y=0 id=21 last=6", 2),
                 log(550, "cp unit.death unit=inf02_sampson x=2 y=1 id=3 last=9"),
                 log(551, hit)]
        data = weapons.activity(lines, 1, self.event(), 550)
        self.assertEqual((data["repeat_first"], data["hits"], data["first_hit_ms"]), (1, 2, 20))
        self.assertEqual((data["victims"], data["site_hits"], data["store_damage"]), (1, 0, 32))
        self.assertEqual((data["target_death"], data["attacker_death"]), (540, 550))


class Repair(unittest.TestCase):
    first = dict(time=500, site=11, built=0, walking=12, unit=13)

    def receipt(self, at, built=0, site=11):
        return log(at, f"next next.print classic_lua repair.watch id={site} built={built}"
                   " hp=100 first=build/11/52 second=build/22/36")

    def test_same_site_and_actual_order(self):
        records = [self.receipt(500), self.receipt(1500, 1), self.receipt(2500, -1)]
        row = watch.observations(records, 1, self.first, 3000)
        self.assertEqual((row["built_ms"], row["gone_ms"]), (1500, 2500))
        self.assertEqual((row["first_work_ms"], row["second_near_ms"]), (500, 500))
        self.assertIsNone(row["second_work_ms"])
        self.assertIsNone(row["first_near_ms"])

    def test_reject_missing_samples_or_changed_site(self):
        for rows in ([], [self.receipt(500, 1)], [self.receipt(500, site=23)],
                     [self.receipt(501)], [self.receipt(500)], [self.receipt(500), self.receipt(4000)]):
            with self.assertRaises(ValueError):
                watch.observations(rows, 1, self.first, 5000)

    def test_probe_insertion(self):
        with self.assertRaises(ValueError):
            watch.watch(watch.ANCHOR*2, self.first)
        body = watch.watch(watch.ANCHOR, self.first)
        self.assertIn("local site = ai.unit(11)", body)
        self.assertIn("status(12), status(13)", body)
        self.assertIn("view.time < 600500", body)


class Metal(unittest.TestCase):
    def spend(self, ms):
        items = {"citizens": "0/0/0/0/6", "soldiers": "0/0/0/10/0"}
        vector = " ".join(k+"="+items.get(k, "0/0/0/0/0") for k in cash.ledger.KINDS)
        return log(ms, "cp spend "+vector)

    def test_deposits_after_report_can_share_timestamp(self):
        deposit = "- deposit unit=3 res=5 carried=25 amount=25 bonus=0.000 store=4"
        data = cash.balances([log(95, deposit, 2), log(100, deposit), self.spend(100),
                              log(100, deposit), self.spend(101)], 1, 100)
        self.assertEqual((data["gold_delivered"], data["gold_soldiers"], data["gold_residual"]), (25, 10, 0))
        self.assertEqual((data["iron_other"], data["iron_residual"]), (6, 6))

    def test_refuse_incomplete_windows(self):
        for rows in ([], [self.spend(1)], [self.spend(1), self.spend(48000)],
                     [log(100, "cp spend citizens=0/0/0/0/0")]):
            with self.assertRaises(ValueError):
                cash.balances(rows, 1, 48000)


if __name__ == "__main__":
    unittest.main()
