"""Offline integrity checks for the head-to-head benchmark."""
import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import duel
import pair


class DuelTests(unittest.TestCase):
    def test_control_is_identical_except_for_module_paths(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp) / "pair"
            pair.prepare(out, None)
            self.assertFalse(json.loads((out / "sources.json").read_text())["changed"])
            for src in (out / "classic_lua").glob("*.lua"):
                copy = (out / "classic_alt" / src.name).read_bytes()
                self.assertNotIn(b"classic_lua.", copy)
                self.assertEqual(src.read_bytes(), copy.replace(b"classic_alt.", b"classic_lua."))
            original, candidate = json.loads((out / "ais.json").read_text())["ais"][-2:]
            for k in ("sees_all", "fills_garrison", "lobby_difficulties", "random", "classic"):
                self.assertEqual(original[k], candidate[k])

    def test_change_cannot_overwrite_incumbent(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp) / "pair"
            src = Path(tmp) / "candidate"
            src.mkdir()
            (src / "main.lua").write_bytes(b'return require("classic_lua.army")')
            pair.prepare(out, src)
            self.assertEqual(json.loads((out / "sources.json").read_text())["changed"], ["main.lua"])
            self.assertEqual((out / "classic_alt/main.lua").read_bytes(), b'return require("classic_alt.army")')
            self.assertEqual((out / "classic_lua/main.lua").read_bytes(),
                             (pair.AI / "classic_lua/main.lua").read_bytes().replace(b"\r\n", b"\n"))

    def test_wrong_seats_and_unequal_privileges_fail(self):
        fields = dict(difficulty="2", personality="balanced", cheats="none", cheating="0",
                      cost100="100", sees_all="1", fills_garrison="1")
        seats = {"2": dict(fields, engine="classic_lua"), "3": dict(fields, engine="classic_alt")}
        duel.check_seats(seats, "classic_lua,classic_alt")
        with self.assertRaises(ValueError):
            duel.check_seats(seats, "classic_alt,classic_lua")
        seats["3"]["sees_all"] = "0"
        with self.assertRaises(ValueError):
            duel.check_seats(seats, "classic_lua,classic_alt")


if __name__ == "__main__":
    unittest.main()
