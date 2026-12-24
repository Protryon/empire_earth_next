"""Check that the queue and training trace uses real releases and balances."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_withdrawal as study

EVENT = "- next.print classic_lua militia.evacuate at=58,31 workers=27 soldiers=0 raiders=14"
GAP = study.RELEASE+"kind=iron share=1000 pending=1 gold=8 iron=0 need=740 draw=iron class=inf02_spearman n=5"
GATE = study.LINE+"kind=iron class=inf02_spearman n=5 room=0 fled=10 queue=2"
STOCK = (2000, 500, 250, 700, 580)


class Withdrawal(unittest.TestCase):
    def test_both_bowman_variants_in_spending_window(self):
        data = [(10, f"next next.cmd train n=1 a={tech} b=1 first=7 result=ok reason=none", STOCK)
                for tech in (3018, 3019)]
        result = study.window(data, 10, 30)
        self.assertEqual((result["sec30_troops"], result["sec30_bow"]), (2, 2))

    def test_match_home_alert_and_first_release(self):
        data = study.signals([(10, EVENT, STOCK), (20, GAP, STOCK), (30, GATE, STOCK), (35, GAP, STOCK)])
        self.assertEqual(data, dict(release_ms=20, kind="iron", miners_gold=8, miners_iron=0, release_gold=700,
                                    release_iron=580, fled_ms=10, pulled=27, limits=1, limit_ms=30))
        self.assertEqual(study.signals([]), dict(limits=0, limit_ms=None))
        self.assertIsNone(study.signals([(20, GAP, STOCK)])["fled_ms"])

    def test_refuse_unknown_withdrawal_or_open_producer(self):
        for ms, bad in ((60_010, GATE), (20, GATE.replace("fled=10", "fled=9")),
                        (20, GATE.replace("room=0", "room=1")), (20, GATE.replace("queue=2", "queue=0")),
                        (20, GAP.replace("iron=0", "iron=2"))):
            with self.assertRaises(ValueError):
                study.signals([(10, EVENT, STOCK), (ms, bad, STOCK)])
        with self.assertRaises(ValueError):
            study.signals([(20, GATE, STOCK)])

    def test_spending_and_income_share_half_open_window(self):
        def event(ms, body, iron):
            return f"EE-AI {ms} p1 {body} | f=2000 w=500 s=250 g=700 i={iron}"
        buy = "next next.cmd train n=2 a=2024 b=2 ids=0 first=1 result=ok reason=none"
        drop = "- deposit unit=31 cls=21 res=6 carried=15 amount=18"
        lines = [event(19, buy, 580), event(20, GAP, 580), event(20, buy, 520),
                 event(30, buy.replace("ok", "failed"), 520), event(36, drop, 538),
                 event(38, drop, 556).replace("p1", "p2"), event(30_020, buy, 478)]
        data = list(study.events(lines, 1, 30_020))
        result = study.window(data, 20, 30)
        self.assertEqual((result["sec30_iron"], result["sec30_troops"], result["sec30_spear"]), (538, 2, 2))
        self.assertEqual((result["sec30_first_iron_ms"], result["sec30_deposited_iron"]), (36, 18))
        self.assertEqual(study.window(data, 20, 120)["sec120_iron"], 478)
        with self.assertRaises(ValueError):
            study.window(data, 40000, 10)


if __name__ == "__main__":
    unittest.main()
