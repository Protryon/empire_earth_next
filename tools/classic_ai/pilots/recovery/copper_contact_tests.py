"""Verify miner history and assignments across a full attack batch."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from copper_contact import aftermath, targeting


def pay(ms, unit, resource, amount=15):
    return f"EE-AI {ms} p2 - deposit unit={unit} cls=480 res={resource} carried=15 amount={amount}"


def attack(ms, unit, n):
    return f"EE-AI {ms} p1 next next.cmd attack n={n} a={unit} b=0 first=15 result=ok reason=none"


CHOICE = "EE-AI 300002 p1 next next.print classic_lua party.mixed id=7 miners=1 workers=4 |"


class Hits(unittest.TestCase):
    def test_hits_kills_and_receipts_stop_at_two_minutes_or_the_common_cutoff(self):
        hit = "EE-AI {} p1 combat hit source=8 victim=20 owner=2 x=1 y=1 hp=1"
        kill = "EE-AI {} p2 next next.death unit=citizen id=20 killer=1:horse:a"
        lines = [hit.format(1), hit.format(3), hit.format(4).replace("p1", "p2"), pay(5, 20, 5),
                 pay(6, 20, 2), pay(7, 22, 6), hit.format(8).replace("victim=20", "victim=22"),
                 hit.format(120001), kill.format(120001), pay(120002, 20, 6), hit.format(120002)]
        a = aftermath(lines, 1, 1, 200000, "20=1/21=2")
        self.assertEqual(a, dict(follow_ms=120000, targets_hit=1, contact_hits=2,
                                 targets_killed=1, targets_metal=15))
        b = aftermath(lines, 1, 1, 4, "20=1")
        self.assertEqual((b["follow_ms"], b["contact_hits"], b["targets_metal"], b["targets_killed"]), (3, 1, 0, 0))
        self.assertFalse(any(aftermath(lines, 1, None, 4, "").values()))
        self.assertFalse(any(aftermath(lines, 1, 5, 4, "20=1").values()))

    def test_an_entire_batch_uses_the_last_positive_delivery_before_the_decision(self):
        data = [pay(1, 10, 6), pay(2, 20, 5), pay(4, 30, 6), pay(5, 30, 4), pay(15, 20, 2, 0),
                pay(20, 40, 5).replace("p2", "p1"), pay(300002, 50, 5), CHOICE,
                attack(300002, 10, 2), attack(300002, 30, 2), attack(300002, 20, 3), attack(300002, 20, 1),
                attack(300002, 40, 1), attack(300002, 50, 1), attack(300003, 20, 1)]
        r = targeting(data, 1, 300002, 400000)
        self.assertEqual((r["mixed"], r["at_change"], r["first_mixed_ms"]), (1, 1, 300002))
        self.assertEqual(r["marked"], "1/4")
        self.assertEqual((r["targets"], r["attackers"], r["on_recent"], r["recent_targets"]), (5, 10, 4, 1))
        self.assertEqual(r["split"], "10=2/20=4/30=2/40=1/50=1")

    def test_a_mixed_choice_may_have_no_effect_or_come_after_the_common_sample(self):
        r = targeting([CHOICE], 1, None, 300001)
        self.assertEqual((r["mixed"], r["at_change"], r["first_mixed_ms"]), (0, 0, 300002))
        for marked in [0, 4, 5]:
            with self.assertRaises(ValueError):
                targeting([CHOICE.replace("miners=1", f"miners={marked}")], 1, None, 500000)


if __name__ == "__main__":
    unittest.main()
