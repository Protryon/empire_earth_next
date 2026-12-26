"""Check the paid and deployed counts in the response to an army shortage."""
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_standing as s


def note(t, message):
    return f"EE-AI {t} p1 next next.print classic_lua {message}"


class Responses(unittest.TestCase):
    def test_a_reinforcement_can_use_exclusively_existing_troops(self):
        with tempfile.TemporaryDirectory() as folder:
            out = Path(folder)/"response.csv"
            s.write(out, [], [dict(period="5m", refills=0, march_sent=12)])
            self.assertEqual(out.read_text().splitlines()[-1], "5m,0,12")
            purchases = out.with_suffix(".orders.csv").read_text().splitlines()
            self.assertEqual(len(purchases), 1)
            self.assertIn("ms,name,tech", purchases[0])
            s.write(out, [], [])
            self.assertEqual(len(out.read_text().splitlines()), 1)
            self.assertIn("march_sent,march_guns", out.read_text())

    names = {"9018": "inf09_grenadier", "4028": "gun_siege04_catapult"}
    receipt = "EE-AI 100 p1 next next.cmd train n=1 a=9018 b=1 first=5 result=ok reason=none"
    order = note(100, "army.refill name=inf09_grenadier tech=9018 age=8 have=3 want=32 "
                      "army=24 field=26 target=42 cap=360 requested=1")

    def test_skips_and_replacements_start_at_the_first_real_difference(self):
        first, later = dict(ms=10, name="pike"), dict(ms=12, name="pike")
        self.assertIsNone(s.first_different([first], [first]))
        self.assertEqual(s.first_different([first,later], [first]),12)
        self.assertEqual(s.first_different([first], [later]),10)
        self.assertEqual(s.first_different([later], [first]),10)
        self.assertEqual(s.first_different([first], [dict(first, name="gun")]),10)

    def test_one_member_one_receipt(self):
        self.assertEqual([100], [r["ms"] for r in s.purchases([self.receipt, self.order], 1, self.names)])
        for commands in ([self.order], [self.receipt, self.order, self.order], [self.receipt.replace("ok", "refused"), self.order],
                         [self.receipt.replace("n=1", "n=0"), self.order],
                         [self.receipt, self.order.replace("100 ", "101 ")],
                         [self.receipt, self.order.replace("have=3 ", "have=32 ")],
                         [self.receipt, self.order.replace("field=26 ", "field=23 ")],
                         [self.receipt, self.order.replace("field=26 ", "field=42 ")]):
            with self.assertRaises(ValueError):
                list(s.purchases(commands, 1, self.names, maintain_guns=True))

    def test_joint_panel_tracks_the_first_confirmed_rider_or_purchase(self):
        move = "EE-AI 50 p1 next next.cmd move n=1 first=4 a=31 b=35 result=ok"
        records = [move, note(50, "siege.form enemy=3 guard=7 sent=1")]
        self.assertEqual(s.first_joint(60, records, 1), 50)
        self.assertEqual(s.first_joint(30, records, 1), 30)
        self.assertEqual(s.first_joint(None, records, 1), 50)
        self.assertIsNone(s.first_joint(None, records, 2))
        with self.assertRaises(ValueError):
            s.first_joint(30, records[1:], 1)

    def test_guns_above_the_combined_target_require_the_specific_trial(self):
        records = [line.replace("9018", "4028").replace("inf09_grenadier", "gun_siege04_catapult")
                   .replace("want=32", "want=4").replace("field=26", "field=56") for line in (self.receipt, self.order)]
        with self.assertRaises(ValueError):
            list(s.purchases(records, 1, self.names))
        self.assertEqual(len(list(s.purchases(records, 1, self.names, maintain_guns=True))), 1)
        with self.assertRaises(ValueError):
            list(s.purchases([records[0], records[1].replace("army=24", "army=23")], 1,
                             self.names, maintain_guns=True))

    def test_regular_requests_need_a_real_collapse(self):
        buy = note(100, "field.replace name=inf09_grenadier tech=9018 start=64 army=24 field=31")
        self.assertEqual(len(list(s.purchases([self.receipt, buy], 1, self.names))), 1)
        with self.assertRaises(ValueError):
            list(s.purchases([self.receipt, buy.replace("field=31", "field=32")], 1, self.names))

    def test_both_branches_stop_at_the_first_payment(self):
        goal = dict(target=9, request_ms=20, paid_ms=501)
        self.assertEqual(list(s.periods(50, 500001, [goal, dict(goal, paid_ms=None)])),
                         [("saving", 501), ("5m", 300050), ("15m", 500001)])
        none = dict(target=None, request_ms=None, paid_ms=None)
        self.assertEqual(list(s.periods(50, 300, [none, none])), [("5m", 300), ("15m", 300)])
        with self.assertRaises(ValueError):
            list(s.periods(50, 500, [goal, none]))

    def test_orders_are_counted_once_when_rosters_are_split(self):
        events = [note(1, "army.raid sent=3"), note(2, "army.raid sent=8"), note(3, "army.push sent=9"),
                  note(4, "army.march id=6 n=2 at=1 ids=71:inf09_grenadier"),
                  note(4, "army.march id=6 n=2 at=2 ids=72:gun_siege04_catapult"),
                  note(4, "army.roster id=6 units=71,72"), note(5, "army.raid sent=7")]
        self.assertEqual(s.dispatched(events, 1, 2, 5), dict(raid_sent=8, push_sent=9, march_sent=2, march_guns=1))

    def test_one_pair_per_game(self):
        a = dict(seed="17", seat="2", offset="5", policy="home", sample_ms="120")
        b = dict(a, policy="standing")
        self.assertEqual(list(s.pairs([b, a], "home", "standing")), [((17, 2, 5), [a, b])])
        for rows in ([a, a], [a], [a, dict(b, sample_ms="121")]):
            with self.assertRaises(ValueError):
                list(s.pairs(rows, "home", "standing"))


if __name__ == "__main__":
    unittest.main()
