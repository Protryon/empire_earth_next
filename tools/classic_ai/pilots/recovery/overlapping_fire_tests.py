"""An order from a different tower cannot count twice or absorb another group's losses."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import overlapping_fire as fire


def marker(ms, body):
    return f"EE-AI {ms} p1 next next.print classic_lua {body} | f=2 w=0"


def withdraw(ms, unit, target, gun=11, group=5):
    return [
        f"EE-AI {ms} p1 next next.cmd move n=1 a=22 b=27 first={unit} result=ok",
        marker(ms, f"fort.withdraw group={group} gun={gun} hit={unit} target={target} n=1 at=22,27"),
    ]


class Crossfire(unittest.TestCase):
    initial = withdraw(5000, 13, 32)
    second = withdraw(12000, 14, 33)
    sent = [marker(1100, "party.sent id=5 n=3 phase=4 members=11,12"),
            marker(1100, "party.sent id=5 n=3 phase=4 members=14"),
            marker(4100, "party.swap id=5 old=12 new=13")]

    def trace(self, extra):
        return fire.retreat.trace(self.initial + extra, 1, 60000)

    def test_single_receipt_is_explicit_and_must_be_unambiguous(self):
        first = self.trace([])
        for states in ([first], [first, first]):
            event = fire.contact(states, 12999, allow_single=True)
            self.assertEqual(event["first_escort"], "13")
            self.assertIsNone(event["second_ms"])
            self.assertIsNone(event["second_tower"])
            self.assertIsNone(event["second_escort"])
        with self.assertRaises(ValueError):
            fire.contact([first], 13000, allow_single=True)
        with self.assertRaises(ValueError):
            fire.contact([self.trace(withdraw(5500, 14, 32))], 6000, allow_single=True)

    def test_window_and_clock(self):
        cases = list(fire.switches(self.trace(self.second+withdraw(15000, 15, 32)), 16000))
        self.assertEqual([e["first_escort"] for e in cases], ["13", "14"])
        self.assertEqual([e["observed_ms"] for e in cases], [4000, 1000])
        for other in (withdraw(13000, 14, 33), withdraw(12000, 13, 33), withdraw(12000, 14, 32),
                      withdraw(12000, 14, 33, gun=10), withdraw(12000, 14, 33, group=6),
                      ["EE-AI 8800 p1 cp unit.death id=13 killer=2:bow:s"] + self.second):
            self.assertEqual(list(fire.switches(self.trace(other), 15000)), [])
        with self.assertRaisesRegex(ValueError, "no accepted move"):
            self.trace(self.second[1:])

    def test_only_orders_at_or_before_current_decision(self):
        states = [self.trace(self.second)]
        case = fire.contact(states, 12000)
        self.assertEqual((case["first_tower"], case["second_tower"], case["named"]), ("32", "33", 1))
        for at in (11999, 13000):
            with self.assertRaises(ValueError):
                fire.contact(states, at)
        simultaneous = fire.contact([self.trace(withdraw(5000, 14, 33))], 5000)
        self.assertEqual(simultaneous["simultaneous"], 1)

    def test_same_party_including_upgrades(self):
        for role in ("party", "push"):
            lines = [line.replace("party.", role+".") for line in self.sent]
            lines.append(marker(15000, role+".swap id=5 old=13 new=25"))
            dispatch, ids = fire.roster(lines, 1, 5, 12000, 16000)
            self.assertEqual(dispatch[:3], (role, 1100, 3))
            self.assertEqual(dispatch[3]["13"], "12")
            self.assertNotIn("25", dispatch[3])
            self.assertEqual(ids["25"], "12")
        for bad in (self.sent[:1], self.sent + [self.sent[0]],
                    self.sent + [marker(16000, "party.swap id=5 old=12 new=25")]):
            with self.assertRaises(ValueError):
                fire.roster(bad, 1, 5, 12000, 17000)

    def test_regular_army_has_its_own_roster_and_swaps(self):
        lines = [marker(1000, "army.march id=5 n=3 at=1 ids=11:gun_siege04_catapult,12:pike,14:pike"),
                 marker(1000, "army.roster id=5 units=11,12,14"),
                 marker(4100, "army.swap id=5 old=12 new=13 type=regular")]
        dispatch, ids = fire.roster(lines, 1, 5, 12000, 15000)
        self.assertEqual(dispatch[:3], ("army", 1000, 3))
        self.assertEqual(ids["13"], "12")

    def test_hit_after_upgrade_and_shared_clock(self):
        state = self.trace(self.second + [
            "EE-AI 13000 p2 combat hit source=32 victim=13 owner=1 hp=10",
            "EE-AI 15001 p2 combat hit source=32 victim=25 owner=1 hp=25",
            "EE-AI 15002 p2 combat hit source=33 victim=25 owner=1 hp=70",
            "EE-AI 15003 p1 cp unit.death id=25 killer=2:bow:s",
        ])
        ids = {"13":"12", "25":"12", "11":"11"}
        event = fire.contact([state], 12000)
        z = fire.following(state, event, 12000, 15003, ids)
        self.assertEqual((z["first_damage"], z["first_dead"], z["lead_dead"]), (35, 0, 0))
        z = fire.following(state, event, 12000, 15004, ids)
        self.assertEqual((z["first_damage"], z["first_dead"], z["first_killer"]), (35, 1, "2:bow:s"))


if __name__ == "__main__":
    unittest.main()
