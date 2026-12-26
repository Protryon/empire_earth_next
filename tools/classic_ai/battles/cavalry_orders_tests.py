"""Check trial coverage, source identity and matched replays."""
import hashlib
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cavalry_orders as o


class Variants(unittest.TestCase):
    def test_every_script_has_a_trial_and_a_parent(self):
        self.assertEqual(set(o.TRIALS), set(o.contacts.PANELS))
        self.assertEqual({k for names in o.TRIALS.values() for k in names.split()}, set(o.PREVIOUS))
        done = {"base"}
        for name, parent in o.PREVIOUS.items():
            self.assertIn(parent, done)
            self.assertTrue((o.HERE / "cavalry_trials" / (name+".patch")).is_file())
            done.add(name)
        for names in o.TRIALS.values():
            self.assertEqual(len(names.split()), len(set(names.split())))

    def test_wrong_game_version(self):
        with self.assertRaisesRegex(ValueError, "expected lib/groups.lua"):
            o.build(b"unknown")

    def test_field_controls_are_reused_within_the_same_seat(self):
        self.assertLessEqual(set(o.FIELD), set(o.PREVIOUS))
        seats = set(o.FIELD["cutOff"])
        self.assertEqual((len(seats), len({n for n, _ in seats})), (16, 16))
        for cohort in o.FIELD.values():
            self.assertTrue(cohort)
            self.assertEqual(len(cohort), len(set(cohort)))
            self.assertLessEqual(set(cohort), seats)

    def test_field_checks_the_actual_script(self):
        with TemporaryDirectory() as d:
            root = Path(d)
            folder = root / "duel1/rngcutOff00/1/scripts/classic_alt"
            folder.mkdir(parents=True)
            (folder / "trial_groups.lua").write_bytes(b"other")
            (root / "cutOff.lua").write_bytes(b"expected")
            with patch.object(o, "FIELD", {"cutOff": [(1, 1)]}), self.assertRaisesRegex(ValueError, "controller"):
                o.field(root / "duel", root)

    def test_branching_trials_and_safe_export(self):
        with TemporaryDirectory() as d:
            root = Path(d)
            patches = root / "cavalry_trials"
            patches.mkdir()
            parents = {"first": "base", "sibling": "base", "follow": "first"}
            for name, parent in parents.items():
                (patches / (name+".patch")).write_text(f"@@ -1 +1 @@\n-{parent}\n+{name}\n")
            raw = b"base\n"
            with patch.multiple(o, HERE=root, BASE=hashlib.sha256(raw).hexdigest(), PREVIOUS=parents):
                scripts = o.build(raw)
            self.assertEqual(scripts, {n: (n+"\n").encode() for n in parents})
            o.export(scripts, root)
            with self.assertRaises(FileExistsError):
                o.export(scripts, root)
            self.assertEqual((root / "follow.lua").read_bytes(), b"follow\n")

    def test_require_the_same_simulator_before_reading_trial_outcomes(self):
        with patch.object(o.contacts.orders, "source", side_effect=[{"exe":"a"}, {"exe":"b"}]), \
                patch.object(o.contacts.orders.scout.score, "score") as score:
            with self.assertRaisesRegex(ValueError, "different simulator"):
                o.review("close", Path("/tmp"), Path("/scripts"))
            self.assertEqual(score.call_count, 1)


if __name__ == "__main__":
    unittest.main()
