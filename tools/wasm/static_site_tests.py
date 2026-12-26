"""Exercise deployment validation without a game installation or cloud credentials."""
import contextlib
import hashlib
import io
import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import static_site as site  # noqa: E402


class StaticSite(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name) / "site"
        self.assets = self.root / "assets"
        self.assets.mkdir(parents=True)
        for name in site.SHELL:
            (self.root / name).write_bytes(b"ok")
        self.current = self.publish(b"current", "pack")
        self.start = self.publish(b"scripts", "pack")
        self.match = {"parts": [{"name": self.current.name, "bytes": 7}, {"name": self.start.name}], "setup": {"snapshot": {}}}
        (self.root / "media.json").write_text(json.dumps({"images": {}, "objects": {}}), encoding="utf-8")
        self.write_match()

    def write_match(self):
        (self.root / "match.json").write_text(json.dumps(self.match), encoding="utf-8")
        site.seal(self.root)

    def publish(self, blob, suffix):
        path = self.assets / f"{hashlib.sha256(blob).hexdigest()}.{suffix}"
        path.write_bytes(blob)
        return path

    def check(self, archive=True):
        with contextlib.redirect_stdout(io.StringIO()):
            site.verify(self.root, archive=archive)

    def test_rebuild_preserves_previous_assets_outside_the_served_directory(self):
        old = self.publish(b"earlier", "pack")
        with self.assertRaisesRegex(SystemExit, "unreferenced"):
            self.check(False)
        self.assertTrue(old.is_file())
        self.check()
        self.check(False)
        self.assertFalse(old.exists())
        copies = list((self.root.parent / "retired").rglob(old.name))
        self.assertEqual([p.read_bytes() for p in copies], [b"earlier"])
        self.assertEqual(self.current.read_bytes(), b"current")

    def test_missing_or_invalid_file_prevents_all_moves(self):
        old = self.publish(b"earlier", "pack")
        self.start.unlink()
        with self.assertRaisesRegex(SystemExit, "Missing asset"):
            self.check()
        self.assertTrue(old.exists())
        self.start.write_bytes(b"wrong")
        with self.assertRaisesRegex(SystemExit, "Checksum"):
            self.check()
        self.assertTrue(old.exists())

    def test_foreign_files_and_invalid_objects_are_preserved(self):
        extra = self.root / "private.ees"
        extra.write_bytes(b"not a build output")
        with self.assertRaisesRegex(SystemExit, "Unexpected file"):
            self.check()
        self.assertEqual(extra.read_bytes(), b"not a build output")
        extra.unlink()
        invalid = self.publish(b"previous", "ees")
        invalid.write_bytes(b"unrecognized")
        with self.assertRaisesRegex(SystemExit, "Checksum"):
            self.check()
        self.assertTrue(invalid.exists())

    def test_translations_and_fonts_are_required_but_not_simulation_files(self):
        text = self.publish(b"localized", "pack")
        face = self.publish(b"font face", "pack")
        self.match["languages"] = {
            "translations": {"ko": {"name": text.name, "bytes": 9}},
            "fonts": {"NotoSansKR-Regular.otf": {"name": face.name, "bytes": 9}},
        }
        self.write_match()
        self.check(False)
        face.unlink()
        with self.assertRaisesRegex(SystemExit, "Missing asset"):
            self.check()
        self.assertTrue(text.is_file())

    def test_manifest_lengths_match_uploaded_objects(self):
        self.match["parts"][0]["bytes"] += 1
        self.write_match()
        with self.assertRaisesRegex(SystemExit, "Wrong byte length"):
            self.check()

    def test_changed_wasm_requires_an_updated_manifest(self):
        (self.root / "ee_web_sim.pack").write_bytes(b"updated")
        with self.assertRaisesRegex(SystemExit, "different builds"):
            self.check()
        site.seal(self.root)
        self.check(False)

    def test_no_saved_games_in_deployment(self):
        old = self.publish(b"legacy opening", "ees")
        with self.assertRaisesRegex(SystemExit, "unreferenced"):
            self.check(False)
        self.check()
        self.assertFalse(old.exists())
        self.match["maps"] = [{"name": old.name}]
        self.write_match()
        with self.assertRaisesRegex(SystemExit, "no saved openings"):
            self.check()

    def test_linked_directories_are_refused(self):
        other = self.root.parent / "elsewhere"
        other.mkdir()
        link = self.assets / "original"
        try:
            link.symlink_to(other, target_is_directory=True)
        except OSError as e:
            self.skipTest(f"Directory links unavailable: {e}")
        with self.assertRaisesRegex(SystemExit, "Unexpected link"):
            self.check()


if __name__ == "__main__":
    unittest.main()
