"""The map, starting privileges and controllers must match after exchanging seats."""
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import classic_generations as g


class Generations(unittest.TestCase):
    def setUp(self):
        tmp = TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.games = []
        for seat in (1, 2):
            folder = self.root / "7" / f"{seat}-now"
            self.games.append(folder)
            scripts = folder / "scripts"
            scripts.mkdir(parents=True)
            (folder / "config.json").write_text(json.dumps(dict(seeds=[7], seconds=10800, candidate_seat=seat)))
            self.meta = dict(local_civ="left", enemy_civ="right", upgrades="fish", enemy_upgrades="mining",
                             last_seconds=9900)
            (folder / "economy.json").write_text(json.dumps(self.meta))
            (folder / "opening").write_text("STATE rng=def\nphysics 0\nUPDATE 1\nU 2\nREGION 0\nTOWN 1\nTOWN 2\n")
            (scripts / "ais.json").write_text("{}")
            hashes = {e+"/main.lua": "now" if i == seat else "then"
                      for i, e in enumerate(g.panel.duel.ENGINES, 1)}
            (scripts / "sources.json").write_text(json.dumps(dict(hashes=hashes)))

    def test_verify_controller_swap_and_player_settings(self):
        self.assertEqual(g.pair_settings(self.games, 7), "low")
        a, b = self.games
        for name, content in (("config.json", (a / "config.json").read_text()),
                              ("scripts/sources.json", (a / "scripts/sources.json").read_text()),
                              ("economy.json", json.dumps(dict(self.meta, upgrades="other"))),
                              ("opening", (a / "opening").read_text().replace("rng=def", "rng=aa1"))):
            before = (b / name).read_text()
            (b / name).write_text(content)
            with self.assertRaises(ValueError):
                g.pair_settings(self.games, 7)
            (b / name).write_text(before)

    def test_fixed_clock_and_separate_actual_results(self):
        with patch.object(g.dispatch_followup, "outcome", side_effect=[("win", 9920000), ("cap", 10800020)]), \
                patch.object(g.panel.local_bank, "row", return_value={}) as row, \
                patch.object(g.panel, "full_game", return_value=({"result":"win", "end_ms":9920000}, {})) as score:
            games = list(g.duel(self.root, 7, "now", {}, 3600))
        self.assertEqual([c.args[3] for c in row.call_args_list], [120, 120])
        self.assertEqual([c.args[2] for c in score.call_args_list], [1, 2])
        self.assertEqual([r["original_result"] for r in games], ["win", "cap"])
        self.assertEqual([r["result_at_cutoff"] for r in games], ["cap", "cap"])

    def test_extend_only_unfinished_game_with_matching_prefix(self):
        extension = self.root / "7" / "2-long"
        extension.mkdir()
        (extension / "config.json").write_text(json.dumps(dict(seconds=14400)))
        (extension / "economy.json").write_text(json.dumps(dict(self.meta, last_seconds=11010)))
        with patch.object(g.dispatch_followup, "outcome", side_effect=[("loss", 9920000), ("cap", 10800020)]), \
                patch.object(g.dispatch_followup, "same_replay", return_value=1210) as check, \
                patch.object(g.panel.local_bank, "row", return_value={}) as row, \
                patch.object(g.panel, "full_game", side_effect=[({"result":"loss"}, {}), ({"result":"win"}, {})]):
            games = list(g.duel(self.root, 7, "now", {}, longer="long"))
        check.assert_called_once_with(self.games[1], extension, 7, 10800, 14400, 10800020)
        self.assertEqual([c.args[3] for c in row.call_args_list], [330, 367])
        self.assertEqual([r["matched_checks"] for r in games], [0, 1210])
        self.assertEqual([r["result_at_cutoff"] for r in games], ["loss", "win"])


if __name__ == "__main__":
    unittest.main()
