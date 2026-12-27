"""Both policies must play the same map for the same duration when scores move."""
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import dispatch_followup as review


class Followup(unittest.TestCase):
    labels = ("old", "new")
    longer = ("old2", "new2")

    def setUp(self):
        tree = TemporaryDirectory()
        self.addCleanup(tree.cleanup)
        self.root = Path(tree.name)
        self.rows = [dict(seed="3", seat="2", policy=p, sample_ms="1000", end_ms="1050", result="cap")
                     for p in self.labels]
        for p in self.labels + self.longer:
            self.game(p, 1 if p in self.labels else 2)

    def game(self, policy, seconds, *, end=None, winner=None, resources="low"):
        path = self.root / "3" / f"2-{policy}"
        path.mkdir(parents=True, exist_ok=True)
        (path / "config.json").write_text(json.dumps(dict(seeds=[3], resources=resources, seconds=seconds)))
        report = dict(exit_code=0, game_ms=end or (seconds*1000+50), winners=[] if winner is None else [winner],
                      outcome="time-cap" if winner is None else "game-end")
        (path / "report.json").write_text(json.dumps(report))
        (path / "ticks").write_text("".join(f"CT {i} ms={i*1000+50} rng=123\n" for i in range(1, seconds+1)))
        (path / "log").touch()
        return path

    def follow(self):
        return review.follow(self.root, 3, self.rows, self.longer, 1, 2, {})

    def test_reject_missing_duplicate_or_unpaired_inputs(self):
        a, b = self.rows
        for bad in ([a], [a, a, b], [a, dict(b, seat="1")], [a, dict(b, sample_ms="500")]):
            with self.assertRaises(ValueError):
                list(review.pairs(bad, self.labels))
        self.assertEqual(list(review.pairs([b, a], self.labels)), [(3, (a, b))])

    def test_freeze_earlier_sample_and_orient_winner(self):
        self.game("old", 1, winner=1)
        self.rows[0]["result"] = "loss"
        self.game("new2", 2, end=1900, winner=2)
        a, b = self.follow()
        self.assertEqual((a["result"], a["matched_checks"], b["result"], b["matched_checks"]), ("loss", 0, "win", 1))
        self.assertEqual((a["sample_ms"], b["sample_ms"], b["end_ms"]), ("1000", "1000", 1900))

    def test_score_two_extensions_together(self):
        scores = [dict(result="cap", end_ms=2050, sample_ms=2000, policy=p, stock_wood=3000) for p in self.longer]
        with patch.object(review.panel, "score", return_value=scores) as score:
            a, b = self.follow()
        score.assert_called_once_with(self.root, self.longer, 3, {})
        self.assertEqual((a["sample_ms"], b["sample_ms"]), (2000, 2000))
        self.assertEqual((a["policy"], b["policy"]), self.labels)
        self.assertNotIn("stock_wood", a)
        self.assertNotIn("stock_wood", b)

    def test_mismatched_settings_or_early_limit(self):
        self.game("new2", 2, resources="high")
        with self.assertRaisesRegex(ValueError, "changed setup"):
            self.follow()
        self.game("new2", 2, end=1800)
        with self.assertRaisesRegex(ValueError, "wrong follow-up"):
            self.follow()

    def test_keep_last_check_and_reject_changed_or_empty_prefix(self):
        for changed in ("CT 1 ms=1050 rng=456\n", "", "CT 1 ms=900 rng=123\n"):
            (self.root / "3/2-new2/ticks").write_text(changed)
            with self.assertRaisesRegex(ValueError, "prefix"):
                self.follow()
        (self.root / "3/2-new/ticks").write_bytes(b"")
        with self.assertRaisesRegex(ValueError, "prefix"):
            self.follow()


if __name__ == "__main__":
    unittest.main()
