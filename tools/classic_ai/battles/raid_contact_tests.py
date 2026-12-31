"""Test the open-raid fixture and its interpretation of early recalls."""

from dataclasses import replace
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import raid_contact as r

PREFIX = "debugstring EE-AI 100 p1 next next.print classic_lua "
START = [PREFIX + "party.sent id=1 n=4 phase=5 members=8,3",
         PREFIX + "party.sent id=1 n=4 phase=5 members=7,5",
         PREFIX + "army.raid sent=4 enemy=2 town=65,58 pool=0 guns=0"]
DEATH = "debugstring EE-AI 200 p1 cp unit.death unit=inf06_pikeman id=3"
BREAK = PREFIX.replace("100", "200") + "raid.break id=1 sent=4 left=3"
FLEE = "debugstring EE-AI 200 p1 next next.print group flee id=1 enemy=5 own=2"
IDS = r.game_log.selection_hash([8, 7, 5])
MOVE = f"debugstring EE-AI 200 p1 next next.cmd move n=3 first=8 ids={IDS} a=4 b=1 result=ok"
DONE = PREFIX.replace("100", "500") + "army.raid done ms=400 sent=4 back=2 why=fled task=retreat"


class ContactTests(unittest.TestCase):
    def test_holding_against_a_different_battery(self):
        panel = r.schedule(remote=True, artillery=True)
        self.assertEqual(144, len(panel))
        self.assertEqual(len(panel), len(set(b.encounter() for b in panel)))
        self.assertFalse({b.seed for b in panel} & {b.seed for b in r.schedule()})
        for original, trial in zip(panel[::2], panel[1::2], strict=True):
            self.assertEqual(replace(original, order="groups"), trial)
            self.assertEqual(original.retreat_tiles, 18)
            self.assertEqual(original.defense[-6:], ("citizen",) * 6)
            self.assertEqual(original, r.s.Battle.read(original.record()))
            self.assertLessEqual(original.minimum_epoch, original.epoch)

    def test_pairs_change_one_policy(self):
        games = r.schedule()
        self.assertEqual(144, len(games))
        self.assertEqual(len(games), len({x.encounter() for x in games}))
        for before, after in zip(games[::2], games[1::2], strict=True):
            self.assertEqual(replace(before, order="groups"), after)
            self.assertEqual(before.defense.count("citizen"), 6)
            self.assertEqual(1, before.settings()["raid"])
            self.assertEqual(after, r.s.Battle.read(after.record()))

    def test_ordinary_orders_keep_previous_settings(self):
        raid = next(r.panel())
        simple = replace(raid, defense=(r.P,))
        attack = replace(simple, raid=False)
        self.assertNotIn("raid", attack.settings())
        self.assertNotIn("raid", attack.record())
        self.assertNotEqual(attack.encounter(), simple.encounter())
        self.assertNotEqual(attack.settings()["token"], simple.settings()["token"])

    def test_cannot_mix_an_open_raid_with_another_trial(self):
        raid = next(r.panel())
        for changes in [dict(response="trial"), dict(order="pilot"), dict(repair=True),
                        dict(defense=("citizen",)), dict(defense=(r.s.TOWER, r.P)),
                        dict(raid=1), dict(raid=False)]:
            with self.subTest(changes=changes), self.assertRaises(ValueError):
                replace(raid, **changes)

    def test_three_parties(self):
        self.assertEqual([36, 15, 34], [len(p) for p in r.PARTIES.values()])
        self.assertEqual(14, r.PARTIES["mounted"].count(r.C))
        self.assertEqual(5, r.PARTIES["battery"].count(r.T))

    def test_return_lane_changes_only_home_and_required_ground(self):
        for local, far in zip(r.schedule(), r.schedule(True), strict=True):
            self.assertEqual(local, replace(far, retreat_tiles=0))
            self.assertEqual(tuple(local.deployment()), tuple(far.deployment()))
            self.assertEqual(far, r.s.Battle.read(far.record()))
            self.assertNotIn("retreat_tiles", local.record())
            self.assertEqual(18, far.settings()["retreat_tiles"])
            self.assertNotEqual(local.encounter(), far.encounter())
        for distance in (-1, 25, True, 3.5):
            with self.subTest(distance=distance), self.assertRaises(ValueError):
                replace(local, retreat_tiles=distance)
        with self.assertRaises(ValueError):
            replace(far, defense=(r.P,), raid=False)

    def test_separate_raw_flight_from_changed_decision(self):
        original = r.withdrawal(START + [DEATH, FLEE, MOVE, DONE], 1, 4)
        self.assertEqual((200, None, None, 2), tuple(original.values()))
        new = r.withdrawal(START + [DEATH, BREAK, FLEE, MOVE, DONE], 1, 4)
        self.assertEqual((200, 200, 3, 2), tuple(new.values()))

    def test_exact_party_moves_once(self):
        for move in [MOVE.replace("p1", "p2"), MOVE.replace("ok", "blocked"), MOVE.replace("200", "201"),
                     MOVE.replace("n=3", "n=2"), MOVE.replace(IDS, r.game_log.selection_hash([8, 5, 7])),
                     MOVE.replace("first=8", "first=5"), MOVE + "\n" + MOVE, ""]:
            with self.subTest(receipt=move), self.assertRaises(ValueError):
                r.withdrawal(START + [DEATH, BREAK, FLEE] + move.splitlines(), 1, 4)

    def test_require_flight_and_complete_roster(self):
        for log in [START[1:], START * 2, START + [START[0]], START + [BREAK, MOVE],
                    START + [DEATH, BREAK, FLEE, FLEE, MOVE]]:
            with self.assertRaises(ValueError):
                r.withdrawal(log, 1, 4)

    def test_measuring_omitted_withdrawal(self):
        base = dict(initial="deployment", **r.withdrawal(START + [DEATH, FLEE, MOVE], 1, 4))
        held = dict(initial="deployment", **r.withdrawal(START + [DEATH], 1, 4))
        r.validate_change(base, held, 200, hold=True)
        r.validate_change(held, held, None, hold=True)
        for after, ms in [(base, 200), (held, None), (held, 199), (dict(held, initial="other"), 200)]:
            with self.subTest(after=after, ms=ms), self.assertRaises(ValueError):
                r.validate_change(base, after, ms, hold=True)
        with self.assertRaises(ValueError):
            r.validate_change(base, held, 200, hold=False)

    def test_original_withdrawal_also_requires_one_move(self):
        for log in [[], [MOVE, MOVE], [MOVE.replace("ok", "blocked")]]:
            with self.subTest(moves=log), self.assertRaises(ValueError):
                r.withdrawal(START + [DEATH, FLEE] + log, 1, 4)

    def test_delayed_withdrawal_can_still_retreat_later(self):
        note = PREFIX + "raid.hold id=1 left=4 foes=5 power=1300 threat=1400"
        self.assertEqual(r.delayed([note], 1), 100)
        self.assertIsNone(r.delayed([note], 2))
        with self.assertRaises(ValueError):
            r.delayed([note, note], 1)
        old = dict(initial="same", fled_ms=100, recalled_ms=None, deferred_ms=None)
        after = dict(old, fled_ms=1200, deferred_ms=100)
        r.validate_change(old, after, 100, defer=True)
        r.validate_change(old, dict(after, fled_ms=None), 100, defer=True)
        r.validate_change(old, old, None, defer=True)
        for changed in (dict(after, fled_ms=100), dict(after, deferred_ms=900), dict(after, recalled_ms=1200)):
            with self.subTest(record=changed), self.assertRaises(ValueError):
                r.validate_change(old, changed, 100, defer=True)
