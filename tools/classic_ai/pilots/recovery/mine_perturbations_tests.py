"""A comparison changes only the RNG draw count at a real withdrawal."""
from hashlib import sha256
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import mine_perturbations as study


def scenario(root, name, draws):
    d = root / "9" / f"1-{name}"
    folder = d / "scripts" / study.rolls.cf.audit.bank.duel.ENGINES[0]
    folder.mkdir(parents=True)
    file, hook = study.rolls.HOOKS["flee"]
    source = (hook + "end\n").encode()
    if draws:
        source = study.rolls.alter(source, hook, 20, draws)
    (folder / file).write_bytes(source)
    (d / "ticks").write_text("T ms=10 abc\nT ms=20 def\n")
    config = dict(candidate={file: sha256(source).hexdigest()}, seconds=99, common={}, exe="sim")
    (d / "config.json").write_text(json.dumps(config))
    (d / "game.log").write_text("EE-AI 20 p1 next next.print classic_lua decision.roll draws=123 | f=8\n")
    return dict(seed="9", seat="1", sample_ms="30", at_ms="20", policy=name, crew="5 6", site="8")


class TestPerturbations(unittest.TestCase):
    def setUp(self):
        workspace = TemporaryDirectory()
        self.addCleanup(workspace.cleanup)
        self.root = Path(workspace.name)
        self.original = (scenario(self.root, "before", 0), scenario(self.root, "after", 0))
        self.panel = [scenario(self.root, "first", 1), scenario(self.root, "second", 1)]

    def records(self, crew="5 6"):
        observed = dict(at_ms=20, crew=crew, site="8")
        with patch.object(study.mines, "measure", return_value=[observed, observed]):
            return list(study.rows(self.root, {("9", "1"): self.original}, self.panel, 1, {}))

    def test_matched_draw_and_same_workers(self):
        self.assertEqual([r["draws"] for r in self.records()], ["123", "123"])
        with self.assertRaisesRegex(ValueError, "crew"):
            self.records("5 7")

    def test_unequal_draws(self):
        path = self.root / "9/1-first/game.log"
        path.write_text(path.read_text().replace("123", "321"))
        with self.assertRaisesRegex(ValueError, "different draws"):
            self.records()

    def test_requires_same_prefix(self):
        path = self.root / "9/1-second/ticks"
        path.write_text(path.read_text().replace("abc", "xyz"))
        with self.assertRaisesRegex(ValueError, "before"):
            self.records()

    def test_wrong_hook_or_count(self):
        with self.assertRaisesRegex(ValueError, "draw point"):
            study.verified(self.root, self.original[0], self.panel[0], 4)
        with self.assertRaisesRegex(ValueError, "extra draw"):
            study.verified(self.root, self.original[0], self.original[0], 1)

    def test_changes_outside_candidate(self):
        path = self.root / "9/1-second/config.json"
        path.write_text(path.read_text().replace('"sim"', '"another"'))
        with self.assertRaisesRegex(ValueError, "different simulator"):
            self.records()


if __name__ == "__main__":
    unittest.main()
