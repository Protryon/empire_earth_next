"""Keep the same troops, same targets and same terrain in a pursuit comparison."""
import hashlib
import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import contact_orders as contact
from sighted_escorts_tests import march

s = contact.scout.s


class Targeting(unittest.TestCase):
    def test_no_extra_recruits(self):
        small = march(seed=2812)
        other = march(seed=2811)
        for pilot in (True, False):
            entries = list(contact.contacts([small, other], pilot))
            self.assertEqual(len(entries), 4)
            self.assertEqual({x["seed"] for x, _ in entries}, {2812 if pilot else 2811})
            for meta, case in entries:
                self.assertEqual(case.attack, (s.GUN, s.PIKE))
                self.assertEqual(case.defense[3:], (s.BOW,)*3)
                self.assertEqual(case.order, "classic")
            control, trial = [contact.schedule(entries, flag) for flag in (False, True)]
            for a, b in zip(control, trial, strict=True):
                self.assertEqual(a, contact.replace(b, order="classic"))
                self.assertEqual(b.order, "groups")

    def test_both_positions_and_unique_departures(self):
        row = dict(seed="55", seat="2", offset="0", group="4", epoch="3", guns="1", size="2",
                   troops=f"{s.GUN} {s.PIKE}")
        entries = list(contact.strongholds([row]))
        self.assertEqual({(b.seat, b.defense.count(s.WALL)) for _, b in entries},
                         {(1, 0), (1, 9), (2, 0), (2, 9)})
        self.assertTrue(all(b.attack == (s.GUN, s.PIKE) for _, b in entries))
        with self.assertRaisesRegex(ValueError, "duplicate"):
            list(contact.strongholds([row, row]))

    def test_orders_match_the_manifest_and_source(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            script = root/"trial_groups.lua"
            source = root/"candidate"
            script.write_bytes(b"orders")
            source.write_bytes(script.read_bytes())
            trial = contact.schedule(list(contact.contacts([march()], False)), True)
            (root/"cases.json").write_text(json.dumps([b.record() for b in trial]))
            digest = hashlib.sha256(script.read_bytes()).hexdigest()
            (root/"setup.json").write_text(json.dumps(dict(seconds=420, jobs=1, harness={script.name:digest})))
            self.assertEqual(contact.source(root, trial, source), dict(seconds=420, harness={}))
            with self.assertRaisesRegex(ValueError, "combat window"):
                contact.source(root, trial, source, seconds=600)
            for cases, module in ((trial[:-1], source), (trial, None), (trial[::-1], source)):
                with self.assertRaises(ValueError):
                    contact.source(root, cases, module)
            script.write_bytes(b"edited")
            with self.assertRaisesRegex(ValueError, "group orders"):
                contact.source(root, trial, source)
            source.write_bytes(script.read_bytes())
            with self.assertRaisesRegex(ValueError, "group orders"):
                contact.source(root, trial, source)

    def test_siege_is_the_only_changed_controller(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            trial = contact.schedule(list(contact.contacts([march()], False)), True, order="pilot")
            source, script = root/"selected", root/"trial_siege.lua"
            source.write_bytes(b"siege")
            script.write_bytes(source.read_bytes())
            setup = {"seconds": 420, "harness": {script.name: hashlib.sha256(source.read_bytes()).hexdigest()}}
            (root/"cases.json").write_text(json.dumps([b.record() for b in trial]))
            (root/"setup.json").write_text(json.dumps(setup))
            self.assertEqual(contact.source(root, trial, source), dict(seconds=420, harness={}))
            for file in ("trial_militia.lua", "trial_groups.lua"):
                (root/file).write_bytes(source.read_bytes())
                with self.assertRaisesRegex(ValueError, "unexpected pilot"):
                    contact.source(root, trial, source)
                (root/file).unlink()
            script.write_bytes(b"stale")
            with self.assertRaisesRegex(ValueError, "siege orders"):
                contact.source(root, trial, source)
            trial[-1] = contact.replace(trial[-1], order="groups")
            (root/"cases.json").write_text(json.dumps([b.record() for b in trial]))
            with self.assertRaisesRegex(ValueError, "different controllers"):
                contact.source(root, trial, source)

    def test_no_pilot_in_control(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            cases = contact.schedule(list(contact.contacts([march()], False)), False)
            (root/"cases.json").write_text(json.dumps([b.record() for b in cases]))
            for file in ("trial_siege.lua", "trial_militia.lua", "trial_groups.lua"):
                setup = {"seconds": 420, "harness": {file: "stale"}}
                (root/"setup.json").write_text(json.dumps(setup))
                with self.assertRaisesRegex(ValueError, "unexpected pilot"):
                    contact.source(root, cases)

    def test_walls_are_the_only_change_in_the_pair(self):
        games = list(contact.wall_pair(3, 3, (s.GUN, s.PIKE, s.BOW)))
        self.assertEqual(len(games), 4)
        for open_site, walled in zip(games[::2], games[1::2], strict=True):
            self.assertEqual(open_site.footprint, walled.footprint)
            self.assertEqual(walled.defense.count(s.WALL), 9)
            self.assertEqual(list(open_site.slots()),
                             [slot for slot in walled.slots() if slot[1] != s.WALL])

    def test_independent_replay_checks(self):
        entries = list(contact.contacts([march()], False))[:1]
        a = dict.fromkeys(contact.MEASURES, 1) | dict(site="x", attacking="a", defending="b", epoch=3, seat=1)
        row, = contact.compare(entries, [a], [a | dict(lost=4)])
        self.assertEqual((row["lost"], row["new_lost"]), (1, 4))
        for k in ("site", "attacking", "defending", "epoch", "seat", "start", "defense"):
            with self.assertRaisesRegex(ValueError, "unmatched"):
                list(contact.compare(entries, [a], [a | {k:"changed"}]))
        with self.assertRaises(ValueError):
            list(contact.compare(entries, [a], []))

    def test_walls_cannot_move_the_site_in_both_replays(self):
        entries = [({}, b) for b in contact.wall_pair(3, 3, (s.PIKE, s.GUN))][:2]
        a = dict.fromkeys(contact.MEASURES, 1) | dict(site="x", attacking="a", defending="b", epoch=3, seat=1)
        same = [a, a | dict(walls=9)]
        self.assertEqual(len(list(contact.compare(entries, same, same))), 2)
        other = [a, a | dict(walls=9, site="y")]
        with self.assertRaisesRegex(ValueError, "wall displaced"):
            list(contact.compare(entries, other, other))


if __name__ == "__main__":
    unittest.main()
