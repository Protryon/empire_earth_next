"""Check that a denied request is not counted as an eligible substitute."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_guard_choices as guard

ROW = dict(ms=50, epoch=3, size=0, strength=0, threat=10, land=1, waiting=5, other=1, later=0,
           actual=(16000, 8000, 10, 33, 670), goal=(3100, 0, 0, 1600, 1600), rate=(180, 90, 0, 0, 12),
           heads="", share=1000)
PHALANX = dict(name="inf04_phalanx", requests=4, free=1, production=1, cash=1, budget=0, cost=(30, 0, 0, 0, 30))
BOW = dict(name="bow", requests=30, free=1, production=1, cash=1, budget=0, cost=(0, 40, 0, 30, 0))


class Availability(unittest.TestCase):
    def test_unfilled_request_and_idle_alternative(self):
        shot = PHALANX | dict(budget=1, requests=0)
        r = guard.observe(ROW, [BOW, shot])
        self.assertEqual((r["blocked"], r["opportunity"], r["parallel"], r["allowed"]), (1, 1, 1, 0))
        self.assertEqual(r["available"], "inf04_phalanx")
        self.assertEqual(guard.observe(ROW | dict(land=0), [BOW, shot])["parallel"], 0)
        self.assertEqual(guard.observe(ROW | dict(size=4), [BOW, shot])["opportunity"], 0)
        self.assertEqual(guard.observe(ROW, [shot])["opportunity"], 0)
        self.assertEqual(guard.observe(ROW, [BOW | dict(budget=1), shot])["opportunity"], 0)
        self.assertEqual(guard.observe(ROW, [BOW, shot | dict(free=0)])["opportunity"], 0)

    def test_only_requests_with_cash_count_as_budget_holds(self):
        r = guard.observe(ROW, [PHALANX])
        self.assertEqual((r["budget_hold"], r["full_reserve"], r["budget_phalanx"], r["parallel"]), (1, 1, 1, 0))
        no_cash = ROW | dict(actual=(5000, 2000, 0, 100, 20))
        self.assertFalse(guard.observe(no_cash, [PHALANX])["budget_hold"])
        self.assertFalse(guard.observe(ROW, [BOW | dict(budget=1), PHALANX])["budget_hold"])
        self.assertFalse(guard.observe(ROW, [PHALANX | dict(requests=0)])["budget_hold"])
        self.assertFalse(guard.observe(ROW | dict(share=500), [PHALANX])["full_reserve"])
        self.assertFalse(guard.observe(ROW | dict(threat=0), [PHALANX])["full_reserve"])

    def test_use_earlier_force_of_matching_seat_only(self):
        data = [f"EE-AI {ms} p{p} next next.view epoch=3 sol=0 army={n}/81 threat=55 sites=1"
                for ms, p, n in [(10, 2, 5), (20, 1, 40), (40, 2, 2)]]
        self.assertEqual(guard.strength(data, 2, 40)["soldiers"], 5)
        with self.assertRaises(ValueError):
            guard.strength(data, 2, 10)


if __name__ == "__main__":
    unittest.main()
