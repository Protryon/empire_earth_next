"""Run the queue trace checks with python3 -I from the checkout."""
import sys
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import granary_pairs as gp


def build(ms, verb="queue", seat=2):
    return f"EE-AI {ms} p{seat} next next.print classic_lua build.{verb} b_granary | f=15"


class Granaries(unittest.TestCase):
    def test_module_list_requires_every_change_and_excludes_unrelated_edits(self):
        old = {"civ.lua": "old", "build.lua": "same"}
        new = {"civ.lua": "new", "build.lua": "same"}
        gp.check_modules(old, new, ["civ.lua"])
        for expected in (["build.lua"], ["build.lua", "civ.lua"]):
            with self.assertRaisesRegex(ValueError, "expected changes"):
                gp.check_modules(old, new, expected)
        with self.assertRaisesRegex(ValueError, "expected changes"):
            gp.check_modules(old, dict(new, extra="added"), ["civ.lua"])

    def test_at_cutoff(self):
        lines = [build(10, seat=1), build(12), build(15, "start"), build(18), build(30, "start")]
        self.assertEqual(list(gp.orders(lines, 2, 25)), [(12, 15), (18, None)])

    def test_overlap(self):
        with self.assertRaisesRegex(ValueError, "overlapping"):
            list(gp.orders([build(10), build(12)], 2, 25))

    def test_missing_request(self):
        with self.assertRaisesRegex(ValueError, "missing"):
            list(gp.orders([build(12, "start")], 2, 25))

    def test_only_credit_the_verified_store(self):
        lines = [build(10), build(10, "start"), build(12),
                 "EE-AI 15 p2 next next.print classic_lua granary.site x=61 y=26 plots=4",
                 "EE-AI 15 p2 next next.cmd build n=1 a=52 b=33 result=ok",
                 build(15, "start"), "EE-GAME 16 p2 granary x=61 y=26 planted=4",
                 "EE-AI 18 p2 - deposit unit=22 res=2 amount=15 store=33",
                 "EE-AI 19 p2 - deposit unit=22 res=2 amount=15 store=34",
                 build(20), "EE-AI 30 p2 - deposit unit=23 res=2 amount=15 store=33"]
        with TemporaryDirectory() as tmp:
            log = Path(tmp) / "game.log"
            log.write_text("\n".join(lines) + "\n")
            dropped, started, pending = gp.sites(log, 2, 25)
        self.assertIsNone(dropped["store"])
        self.assertEqual(dropped["observed_wait_ms"], 0)
        self.assertEqual((started["store"], started["planted"], started["food"]), (33, 4, 15))
        self.assertEqual((started["observed_wait_ms"], started["first_ms"]), (3, 18))
        self.assertIsNone(started["food_5m"])
        self.assertIsNone(pending["dequeued_ms"])
        self.assertEqual(pending["observed_wait_ms"], 5)


if __name__ == "__main__":
    unittest.main()
