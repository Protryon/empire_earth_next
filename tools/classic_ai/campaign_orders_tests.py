"""Checks for siege attribution on matched Classic screens."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import campaign_orders as orders


def note(body, ms=500):
    return f"EE-AI {ms} p1 next next.print classic_lua {body} | f=10"


def lost(name, seat=2, built=1, last=1):
    return f"EE-AI 600 p{seat} cp building.lost unit={name} built={built} last_owner={last} | f=10"


DONE = ["EE-GAME 600 p1 sample", "EE-GAME 600 p2 sample"]
AUDIT = "battery.audit kind=push n=30 sent=2 free=0 total=3 pending=1 paid=0"
PUSH = "army.push sent=30 towers=4600"


class Campaign(unittest.TestCase):
    def test_counts_only_completions_attributed_to_our_seat_before_sample(self):
        lines = [lost("b_guard_tower_bronze"), lost("b_wall_bronze"), lost("b_gate_bronze"),
                 lost("b_guard_tower_bronze", built=0), lost("b_guard_tower_bronze", last=-1),
                 lost("b_wall_bronze", seat=1), DONE[1], lost("b_wall_bronze"), DONE[0]]
        r = orders.measure(lines, 1, 600)
        self.assertEqual((r["towers"], r["walls_gates"], r["buildings"]), (1, 2, 3))

    def test_review_is_not_a_departure(self):
        lines = [note("pressure.armed n=24 guns=2"), note(AUDIT), note(PUSH),
                 note("army.raid sent=14 guns=0"), note("army.raid sent=24"), *DONE]
        r = orders.measure(lines, 1, 600)
        self.assertEqual((r["push"], r["push_observed"], r["push_guns"], r["push_pair"]), (1, 1, 2, 1))
        self.assertEqual((r["push_owned"], r["push_free"], r["push_queued"]), (1, 0, 1))
        self.assertEqual((r["observed_fortified"], r["fortified_armed"]), (1, 1))
        self.assertEqual((r["raid"], r["raid_observed"], r["raid_armed"]), (2, 1, 0))

    def test_decline_incomplete_or_inconsistent_launch(self):
        for notes in ([note(AUDIT)], [note(AUDIT), note(PUSH, 550)], [note(AUDIT), note(AUDIT)],
                      [note(AUDIT), note("army.raid sent=30")], [note(PUSH + " guns=31")],
                      [note(AUDIT), note("army.push sent=25")]):
            with self.assertRaises(ValueError):
                orders.measure(notes + DONE, 1, 600)
        with self.assertRaises(ValueError):
            orders.measure(DONE[:1], 1, 600)

    def test_use_actual_power_and_the_same_instant_for_the_price(self):
        quote = "army.push look n=80 send=30 power=150 margin=150 slow=iron"
        push = "army.push sent=30 own=150 army=50 towers=50"
        lines = [note(quote, 400), note(push, 460), note(quote), note(push),
                 note(quote, 520), note(push.replace("own=150", "own=120"), 520),
                 note(quote.replace("iron", "off"), 540), note(push, 540), *DONE]
        r = orders.measure(lines, 1, 600)
        self.assertEqual((r["push_troops"], r["measured"], r["priced"]), (120, 4, 2))
        self.assertEqual((r["margin_150"], r["changed_roster"]), (2, 1))
        self.assertEqual((r["below_125"], r["below_150"], r["below_200"]), (1, 1, 4))

    def test_audit_must_replay_both_ticks_and_economy(self):
        with TemporaryDirectory() as temp:
            a, b = Path(temp) / "original", Path(temp) / "audit"
            for root in (a, b):
                root.mkdir()
                for name in ("ticks", "economy.csv"):
                    (root / name).write_bytes(b"t")
            orders.same_recording(a, b)
            (b / "economy.csv").write_bytes(b"u")
            with self.assertRaisesRegex(ValueError, "economy"):
                orders.same_recording(a, b)


if __name__ == "__main__":
    unittest.main()
