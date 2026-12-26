"""Protect direct order comparisons from shifts in the RNG stream and sampling clocks."""
from collections import Counter
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import tower_orders as t


class TowerOrders(unittest.TestCase):
    attack = "attack n=3 a=123 result=ok"
    gather = "gather n=1 a=10 result=ok"

    def test_timing_only_change(self):
        # Both streams may contain the attack, on different turns.
        self.assertEqual(t.difference(([self.gather], [self.gather, self.attack])),
                         dict(before="", after=self.attack, shared_orders=1))
        self.assertEqual(t.difference(([self.attack], []))["before"], self.attack)

    def test_reject_an_unrelated_or_failed_order(self):
        for turns in (([], [self.gather]), ([self.attack], [self.attack]), (["stop n=3 result=no"], [])):
            with self.assertRaises(ValueError):
                t.difference(turns)

    def test_retarget_requires_same_worker_on_another_resource(self):
        a = "gather n=1 first=54 a=316 result=ok"
        b = "gather n=1 first=54 a=528 result=ok"
        self.assertEqual(t.difference(([a], [b]), decision="retarget")["after"], b)
        for bad in ("", self.attack, self.gather, a + " b=1", b.replace("54", "55"),
                    b.replace("ok", "no"), b.replace("n=1", "n=2"), b.replace("528", "0")):
            with self.assertRaises(ValueError):
                t.difference(([a], [bad]), decision="retarget")

    def test_recall_must_issue_an_accepted_move_in_the_trial(self):
        move = "move n=2 a=39 b=74 result=ok"
        self.assertEqual(t.difference(([], [move]), decision="flee")["after"], move)
        for bad in ("", self.attack, move.replace("ok", "no")):
            with self.assertRaises(ValueError):
                t.difference(([move], [bad]), decision="flee")

    def test_removed_repair_needs_a_successful_control_receipt(self):
        repair = "repair n=1 a=55 result=ok"
        for phase in ("development", "build", "allocation"):
            self.assertEqual(t.difference(([self.gather, repair], [self.gather]), decision=phase),
                             dict(before=repair, after="", shared_orders=1))
            for bad in ("", repair.replace("ok", "no"), repair.replace("n=1", "n=10"), self.attack):
                with self.assertRaisesRegex(ValueError, "worker order"):
                    t.difference(([bad], [repair]), decision=phase)
        with self.assertRaisesRegex(ValueError, "group order"):
            t.difference(([repair], []))

    def test_only_allocation_can_skip_an_individual_stop(self):
        stop = "stop n=1 a=0 result=ok"
        self.assertEqual(t.difference(([stop], [self.gather]), decision="allocation")["before"], stop)
        for phase in ("development", "build"):
            with self.assertRaisesRegex(ValueError, "worker order"):
                t.difference(([stop], [self.gather]), decision=phase)

    def test_reject_different_anchor_outcome_or_changed_turn(self):
        team = [("old", object(), ()), ("new", object(), ())]
        anchor = {key: "0" for key in t.support.FINAL}
        scores = [dict(anchor), dict(anchor)]
        first = ([self.attack], [])
        with patch.object(t.rolls, "load_pairs", return_value={0: team, 1: team}), \
                patch.object(t.rolls.cf, "opening_rows", return_value=scores), \
                patch.object(t.rolls, "first_change"), patch.object(t.rolls, "turn_orders") as turns:
            turns.side_effect = [first, ([], [self.attack])]
            with self.assertRaisesRegex(ValueError, "changed the decision"):
                list(t.checked_pairs(None, 1, 2, 90, anchor, anchor, [0, 1]))
            turns.side_effect = [first]
            scores[1]["result"] = "changed"
            with self.assertRaisesRegex(ValueError, "anchor outcome"):
                list(t.checked_pairs(None, 1, 2, 90, anchor, anchor, [0, 1]))

    def test_own_and_enemy_credits_are_separate(self):
        ledger = [(7, True, Counter(tower=45, military=45)), (8, False, Counter(military=60)),
                  (8, True, Counter(workers_lost=1)), (9, True, Counter(military=30))]
        self.assertEqual(t.window(ledger, 7)["exchange"], -45)
        cut = t.window(ledger, 8)
        self.assertEqual((cut["tower"], cut["enemy_tower"], cut["exchange"]), (45, 0, 15))
        self.assertEqual((cut["workers_lost"], cut["enemy_workers_lost"]), (1, 0))

    def test_account_for_both_sides_before_clipping_to_the_decision(self):
        score = dict(sample_ms=20, lost_army=0, enemy_lost_army=0, military_cost=0, enemy_military_cost=0,
                     land_combat_deaths=2, enemy_land_combat_deaths=1)
        def line(ms, player, other):
            return (f"EE-AI {ms} p{player} cp unit.death unit=citizen x=7 y=9 d=1 goal=idle "
                    f"killer={other}:archer:s id=10 | f=0")
        lines = [line(2, 1, 2), line(9, 2, 1), line(10, 1, 2), line(18, 1, 0), line(21, 1, 2)]
        with patch.object(t.losses, "observe", return_value=[]):
            actual = t.window(t.costs(lines, 1, 8, score, {}, set()), 20)
            self.assertEqual((actual["workers_lost"], actual["enemy_workers_lost"]), (1, 1))
            with self.assertRaisesRegex(ValueError, "worker losses"):
                t.costs(lines, 1, 8, dict(score, land_combat_deaths=3), {}, set())


if __name__ == "__main__":
    unittest.main()
