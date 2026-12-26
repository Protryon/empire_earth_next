"""Check that battery assistance is the only variable in each siege trial."""
from dataclasses import replace
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import battery_rescue as rescue


class Rescue(unittest.TestCase):
    def test_pinned_sources(self):
        with self.assertRaisesRegex(ValueError, "original siege"):
            rescue.scripts(b"altered", b"altered")

    def test_schedule_reuses_the_unchanged_ground_and_troops(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            rescue.prepare(root, {"stay": b"siege", "sightNow": b"groups"})
            self.assertEqual((root/"stay.lua").read_bytes(), b"siege")
            for name, panel in rescue.contacts.PANELS.items():
                records = json.loads((root/(name+".json")).read_text())
                self.assertEqual([rescue.contacts.s.Battle.read(r) for r in records],
                                 [replace(b, order="pilot") for _, b in panel()])
            groups = json.loads((root/"groups.json").read_text())
            self.assertEqual([rescue.contacts.s.Battle.read(r) for r in groups],
                             [replace(b, order="groups") for _, b in rescue.contacts.light()])
            with self.assertRaises(FileExistsError):
                rescue.prepare(root, {"stay": b"changed"})
            self.assertEqual((root/"stay.lua").read_bytes(), b"siege")

    def test_only_light_uses_the_group_trial(self):
        with tempfile.TemporaryDirectory() as folder, patch.object(rescue.orders, "report") as report:
            root = Path(folder)
            variants = {"stay": b"siege", "sightNow": b"groups"}
            rescue.prepare(root, variants)
            report.return_value = [dict(team=1, enemy=2, side=1, cover=0, site="5,6")]
            rows = list(rescue.verify("light", root/"old", root, variants))
            self.assertEqual([r["policy"] for r in rows], ["stay", "sightNow"])
            self.assertEqual([c.kwargs["order"] for c in report.call_args_list], ["pilot", "groups"])
            other, = rescue.verify("paired", root/"old", root, variants)
            self.assertEqual((other["policy"], other["panel"]), ("stay", "paired"))
            self.assertEqual(report.call_args.args[2:4], (root/"stay-paired", root/"stay.lua"))
            (root/"stay.lua").write_bytes(b"stale")
            with self.assertRaisesRegex(ValueError, "edited controller"):
                list(rescue.verify("paired", root/"old", root, variants))


if __name__ == "__main__":
    unittest.main()
