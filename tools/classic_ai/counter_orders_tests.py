"""Compare old and current counterattack traces on the same one-unit receipt."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import counter_orders as c

ATTACK = "EE-AI 300 p2 next next.cmd attack n=1 a=21 b=0 first=14 result=ok"
START = "EE-AI 300 p2 next next.print classic_lua siege.respond target=21 type=gun_siege04_catapult "
OLD = START + "sent=2 cavalry=2"
NEW = START + "sent=1 cavalry=2 selected=2 continuing=1 eligible=4"


class Receipts(unittest.TestCase):
    def test_first_team_excludes_unrelated_hits_and_late_losses(self):
        wave = START.split("respond")[0] + "wave target=21 pool=2 ready=2 elapsed=0 members=12,14"
        actions = c.counters([wave, ATTACK, NEW], 2)
        trace = ["EE-AI 300 p2 combat hit source=12 victim=21 owner=1 hp=6",
                 "EE-AI 310 p2 combat hit source=99 victim=21 owner=1 hp=6",
                 "EE-AI 320 p2 combat hit source=12 victim=21 owner=1 hp=7",
                 "EE-AI 340 p2 combat hit source=14 victim=22 owner=1 hp=9",
                 "EE-AI 340 p1 cp unit.death unit=gun id=21 last=99",
                 "EE-AI 400 p2 cp unit.death unit=cav id=14 last=22",
                 "EE-AI 60300 p2 cp unit.death unit=cav id=12 last=22"]
        d = c.first_charge(trace, 2, actions, 70000)
        self.assertEqual((d["crew"], d["ordered"], d["losses"], d["hit_enemy"], d["hit_gun"]), (2,1,1,2,1))
        self.assertEqual((d["first_ms"], d["gun_damage"], d["other_damage"]), (20,7,9))
        self.assertEqual((d["gun_lost"], d["finished"], d["tracked_ms"]), (1,0,60000))
        self.assertEqual(c.first_charge(trace, 2, actions, 400)["losses"], 0)
        self.assertIsNone(c.first_charge(trace, 2, c.counters([wave], 2), 500))

    def test_follow_only_named_riders(self):
        wave = START.split("respond")[0] + "wave target=21 pool=2 ready=2 elapsed=0 members="
        d = c.counters([wave+"12,14", ATTACK, NEW], 2)
        self.assertEqual(d["wave"][0]["members"], (12, 14))
        for ids in ("12", "12,13", "14,14", "-7,14", "14,12,15"):
            with self.subTest(ids=ids), self.assertRaisesRegex(ValueError, "roster"):
                c.counters([wave+ids, ATTACK, NEW], 2)

    def test_a_wave_is_not_an_accepted_attack(self):
        wait = START.split("respond")[0] + "wait target=21 pool=1 ready=0 elapsed=0"
        release = wait.replace("wait", "wave").replace("pool=1", "pool=4")
        a = c.timings(c.counters([wait, release], 2))
        self.assertEqual((a["solo_checks"], a["no_receipt"], a["release_four"]), (1, 1, 0))
        b = c.timings(c.counters([release, ATTACK, NEW], 2))
        self.assertEqual((b["first_release"], b["release_single"], b["no_receipt"]), (1, 1, 0))
        d = c.timings(c.counters([release.replace("target=21", "target=22"), ATTACK, NEW], 2))
        self.assertEqual(d["first_release"], 0)
        for line in (wait.replace("=1 ", "=0 "), wait.replace("ready=0", "ready=2"),
                     wait.replace("elapsed=0", "elapsed=301")):
            with self.assertRaises(ValueError):
                c.counters([line], 2)

    def test_exact_simulation_and_other_lines(self):
        with TemporaryDirectory() as old, TemporaryDirectory() as new:
            a, b = Path(old), Path(new)
            for root, line in ((a, OLD), (b, NEW)):
                (root/"game.log").write_text(ATTACK + "\n" + line + " | f=10\n")
                (root/"ticks").write_bytes(b"abc")
            self.assertEqual(c.verify_trace(a, b, 2)["accepted"], 1)
            with self.assertRaises(ValueError):
                c.verify_trace(a, b, 1)
            (b/"game.log").write_text(ATTACK + "\n" + NEW + " | f=12\n")
            with self.assertRaises(ValueError):
                c.verify_trace(a, b, 2)
            (b/"ticks").write_bytes(b"abd")
            with self.assertRaisesRegex(ValueError, "ticks"):
                c.verify_trace(a, b, 2)

    def test_repeated_orders_and_old_syntax(self):
        lines = [ATTACK, OLD, "debugstring "+ATTACK.replace("300", "400"), NEW.replace("300", "400")]
        a, b = list(c.orders(lines, 2))
        self.assertEqual((a["selected"], a["accepted"], a["continuing"]), (2,1,None))
        self.assertEqual((b["selected"], b["accepted"], b["continuing"]), (2,1,1))
        self.assertEqual(c.counts([a,b]), dict(responses=2,targets=1,selected=4,selected_one=0,accepted=2,
                                             unique_selected_one=0,joining=1,
                                             single=2,unique_single=1,first_ms=300,first_order=1))
        self.assertEqual(list(c.orders(lines, 1)), [])

    def test_match_only_admitted_orders(self):
        for bad in (ATTACK.replace("ok","blocked"), ATTACK.replace("a=21","a=12"),
                    ATTACK.replace("300","299"), ATTACK.replace("attack","move"), ATTACK.replace("p2","p1")):
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                list(c.orders([bad, NEW], 2))
        for notice in (NEW.replace("1 cavalry","2 cavalry"), NEW.replace("eligible=4","eligible=1"),
                       NEW.replace("continuing=1","continuing=2"), NEW.replace("selected=2",""),
                       OLD.replace("cavalry=2","cavalry=3")):
            with self.subTest(notice=notice), self.assertRaises(ValueError):
                list(c.orders([ATTACK, notice], 2))
        with self.assertRaises(ValueError):
            list(c.orders([ATTACK, NEW, NEW], 2))


if __name__ == "__main__":
    unittest.main()
