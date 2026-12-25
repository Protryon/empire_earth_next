"""Reconcile active parties, roster swaps, releases and the remaining military bill."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import decision_forces as ledger
import party_exit as exit_log


def note(ms, text):
    return f"EE-AI {ms} p1 next next.print classic_lua {text} | f=3 w=5"


def death(ms, uid, killer="2:guard:t"):
    return (f"EE-AI {ms} p1 cp unit.death unit=horse x=3 y=6 d=12 goal=attack "
            f"killer={killer} kd=3 id={uid} last=88 | f=3 w=5")


def stop(ms, ids):
    return (f"EE-AI {ms} p1 next next.cmd stop n={len(ids)} a=0 b=0 ids={exit_log.fingerprint(ids)} "
            f"first={ids[0]} result=ok reason=none | f=3 w=5")


def party():
    return [note(2, "party.sent id=3 n=3 phase=4 members=7,8,9"),
            death(3, 8), note(4, "party.swap id=3 old=7 new=17"),
            note(5, "army.raid done ms=3 sent=3 back=2 why=nowhere task=raid"), stop(5, [17, 9])]


def march(ms, group, uid, name):
    return [note(ms, f"army.march id={group} n=1 at=1 ids={uid}:{name}"),
            note(ms, f"army.roster id={group} lost=0 at=2,2 units={uid}")]


class Losses(unittest.TestCase):
    prices = {"horse": 80}

    def test_separate_after_release_from_the_party_and_cut_off_after_five_minutes(self):
        lines = party()+[death(6, 17), death(300005, 9)]
        stats = ledger.released(lines, 1, 2, 300005, self.prices)
        self.assertEqual((stats["raid"], stats["after_raid"], stats["first_minute"]), (80, 160, 80))
        rows = list(exit_log.loss_rows(lines, 1, 2, 300005, self.prices))
        self.assertEqual([(x["uid"], x["elapsed"], x["stop"]) for x in rows],
                         [("17", 1, "confirmed"), ("9", 300000, "confirmed")])
        self.assertEqual(list(exit_log.loss_rows(party()+[death(300006, 9)], 1, 2, 300006, self.prices)), [])

    def test_later_dispatch_takes_precedence(self):
        lines = party()+[note(6, "push.sent id=4 n=1 phase=4 members=17"), death(7, 17),
                         *march(8, 9, 9, "horse"), death(12, 9)]
        self.assertFalse(list(exit_log.loss_rows(lines, 1, 2, 15, self.prices)))
        [entry] = ledger.describe(lines, 1, 2, 15, self.prices, set(), -240)
        self.assertEqual((entry["push_tower"], entry["departed_tower"], entry["after_raid"]), (80, 80, 0))
        with self.assertRaises(ValueError):
            list(ledger.describe(lines, 1, 2, 15, self.prices, set(), -160))

    def test_no_false_credit_for_stops_with_different_members(self):
        for order, label in ((stop(5, [17, 11]), "size"), (stop(5, [17]), "none"),
                             (stop(6, [17, 9]), "none"), (stop(5, [17, 9]).replace("ok", "refused"), "none")):
            lines = party()[:-1]+[order, death(7, 17)]
            [r] = exit_log.loss_rows(lines, 1, 2, 7, self.prices)
            self.assertEqual(r["stop"], label)

    def test_late_march_and_early_exit_do_not_double_count(self):
        lines = [*march(2, 1, 3, "gun_siege04_catapult"), *march(9, 9, 3, "horse"),
                 *march(10, 10, 4, "gun_siege04_catapult"), death(12, 3), death(300010, 4)]
        self.assertEqual(ledger.tower_charges(lines, 1, 2, 300010, self.prices), dict(alone=80, other=80))
        first = ledger.tower_charges(march(8, 3, 7, "gun_siege04_catapult")+[death(9, 7)], 1, 1, 10, self.prices)
        self.assertEqual(first, dict(guns=80))
        with self.assertRaises(ValueError):
            ledger.tower_charges(march(2, 1, 7, "horse")+march(2, 2, 7, "horse")+[death(3, 7)], 1, 1, 5, self.prices)


if __name__ == "__main__":
    unittest.main()
