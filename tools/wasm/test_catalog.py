"""Run with python -I tools/wasm/test_catalog.py. No installed media needed."""
from contextlib import redirect_stdout
import hashlib
import importlib.util
import io
import json
from pathlib import Path
import struct
import tempfile
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location("probe", Path(__file__).with_name("probe.py"))
probe = importlib.util.module_from_spec(spec)
spec.loader.exec_module(probe)


class CatalogTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.original = self.root / "Textures"
        self.high = self.root / "Textures-4x"
        self.original.mkdir()
        self.high.mkdir()
        probe.OUT = self.root / "output"

    def picture(self, directory, name, side):
        # Inventory examines only the PNG signature and IHDR dimensions.
        header = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR" + struct.pack(">II", side, side)
        (directory / (name + ".png")).write_bytes(header)

    def catalog(self):
        with redirect_stdout(io.StringIO()):
            probe.inventory(self.root, True)
        folder = probe.OUT / "catalog"
        index = json.loads((folder / "index.json").read_bytes())
        self.assertEqual(index.pop("schema"), 1)
        result = {}
        for tier, meta in index.items():
            raw = (folder / (meta["sha256"] + ".json")).read_bytes()
            self.assertEqual(meta, {"bytes": len(raw), "sha256": hashlib.sha256(raw).hexdigest()})
            result[tier] = json.loads(raw)
            self.assertEqual(result[tier]["tier"], tier)
        return result

    def test_animation_upgrades_only_when_complete_in_numeric_order(self):
        names = ["tile"] + [f"tile@{n}" for n in range(1, 12)]
        self.picture(self.original, "other", 2)
        self.picture(self.high, "other", 8)
        for i, name in enumerate(names):
            self.picture(self.original, name, i + 1)
            if i != 2:
                self.picture(self.high, name, 4 * (i + 1))
        incomplete = self.catalog()
        self.assertEqual(incomplete["original"]["animations"], {"tile": names})
        self.assertEqual(incomplete["4x"]["animations"], {})
        self.assertEqual(list(incomplete["4x"]["files"]), ["other"])
        self.picture(self.high, "tile@2", 12)
        complete = self.catalog()
        self.assertEqual(complete["4x"]["animations"], {"tile": names})
        self.assertEqual(complete["4x"]["files"]["tile@2"]["width"], 12)
        self.assertEqual(complete["original"], incomplete["original"])
        self.assertEqual(complete, self.catalog())

    def test_data_pictures_stay_original_even_with_a_matching_upgrade(self):
        for name in ("colorpalette", "waterpalette", "volcano"):
            self.picture(self.original, name, 1)
            self.picture(self.high, name, 4)
            staged = probe.stage_texture(self.root, name)
            self.assertNotIn("upscale", json.loads(staged["/manifest.json"]))
        self.assertEqual(set(self.catalog()), {"original"})

    def test_reject_gaps_in_originals_and_incorrect_scale(self):
        self.picture(self.original, "unit", 3)
        self.picture(self.original, "unit@2", 3)
        with self.assertRaisesRegex(SystemExit, "original frame"):
            self.catalog()
        self.picture(self.original, "unit@1", 3)
        self.picture(self.high, "unit", 6)
        with self.assertRaisesRegex(SystemExit, "dimensions"):
            self.catalog()


class MatchInputTests(unittest.TestCase):
    def test_stage_copies_and_hashes_native_line_endings(self):
        # Native packages copy the checkout's files. Crossplay checks both
        # the size and the full bytes of each staged file against that copy.
        spec = importlib.util.spec_from_file_location("open_data", probe.ROOT / "tools/open_data.py")
        data = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(data)
        with tempfile.TemporaryDirectory() as folder:
            source = Path(folder) / "checkout"
            stage = Path(folder) / "stage"
            for directory, file, key, refresh, digest in [
                ("ai", "bot/main.lua", "AI_SCRIPTS", data.refresh_scripts, data.scripts_hash),
                ("db", "rules.yaml", "DB_TEXT", data.refresh_db, data.db_hash),
            ]:
                with self.subTest(directory=directory), patch.object(data, key, source / directory):
                    original = source / directory / file
                    original.parent.mkdir(parents=True)
                    original.write_bytes(b"first\r\nsecond\n")
                    stamp = refresh(stage)
                    installed = stage / "Data" / directory / file
                    self.assertEqual(installed.read_bytes(), original.read_bytes())
                    original.write_bytes(b"first\nsecond\n")
                    self.assertNotEqual(stamp, digest())
                    refresh(stage)
                    self.assertEqual(installed.read_bytes(), original.read_bytes())

    def test_only_the_selected_recording_and_simulation_data_reach_the_worker(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder) / "Data"
            files = ["ai/ais.json", "ai/lib/unit.lua", "db/dbobjects.csv", "db/gameoptions.yaml",
                     "Models/unit.gltf", "Models/unit.bin", "Unit AI Scripts/unit.tai",
                     "lang/en/language.yaml", "lang/en/strings.csv", "lang/en/lobby.csv",
                     "Civilizations/Default.civ", "Civilizations/Game.scc", "Random Map Scripts/map.rmv",
                     "Random Map Scripts/planets/planet.rmv", "Textures/colorpalette.png", "Textures/waterpalette.png"]
            for name in files + ["ai/notes.md", "Textures/unit.png", "db/old.csv.bak", "Saved Games/other.ees"]:
                path = root / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(name.encode())
            save, tape = Path(folder) / "test.ees", Path(folder) / "inputs.eeib"
            save.write_bytes(b"save")
            tape.write_bytes(b"tape")
            index, pack = probe.match_inputs(root, save, tape)
            expected = {"/Data/" + name: name.encode() for name in files}
            expected.update({"/game.ees": b"save", "/input.eeib": b"tape"})
            self.assertEqual(index, [[name, len(expected[name])] for name in sorted(expected)])
            self.assertEqual(pack, b"".join(expected[name] for name, _ in index))


if __name__ == "__main__":
    unittest.main()
