"""A shorter game in one experiment must not lose data from a longer comparison."""
from pathlib import Path
import sys
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_panel as panel


def games():
    return [SimpleNamespace(seed=14, seat=1, offset=i, arm=a, roll_ms=10, path=f"{a}{i}",
                            game=(None, None, {1: {t: {"ms": t*10} for t in range(5, stop+1)}}))
            for i in (0, 1) for a, stop in (("home", 8), ("short", 7-i), ("other", 9))]


def rows(runs, **_):
    clock = min(max(g.game[2][1]) for g in runs)*10
    for g in runs:
        r = dict.fromkeys(panel.stats.METRICS + ["buildings", "enemy_buildings"], 1)
        r.update(seed=g.seed, policy=g.arm, offset=g.offset, seat=g.seat, result="cap", roll_ms=10,
                 draws="7" if g.offset else "", sample_ms=clock, end_ms=100, order_ms=20 if g.arm == "short" else None)
        yield r


def replacements():
    return [dict(r, comparison="other") for r in rows([g for g in games() if g.arm != "short"])]


class Panel(unittest.TestCase):
    def test_shared_or_mirrored_folders(self):
        first, second = Path("first"), Path("second")
        row = dict(seed=1665, seat="2", policy="home", offset=5)
        self.assertEqual(panel.folder_for(first, row), first/"rnghome05"/"1665")
        self.assertEqual(panel.folder_for(first, row, second), second/"rnghome05"/"1665")
        self.assertEqual(panel.folder_for(first, dict(row, seat=1), second), first/"rnghome05"/"1665")
        self.assertEqual(panel.folder_for(first, row, second, tag="control"), second/"control"/"1665")
        with self.assertRaises(ValueError):
            panel.folder_for(first, dict(row, seat=3), second)

    def test_death_callback_receipt_needs_the_requested_name_and_seat(self):
        with tempfile.TemporaryDirectory() as work:
            root = Path(work)
            folders = [root/"plain", root/"extra"]
            message = "EE-AI 601 p2 - next.print classic_lua field.loss id=42\n"
            for d in folders:
                d.mkdir()
                (d/"ticks").write_bytes(b"same tick\n")
                (d/"game.log").write_text("EE-AI 600 p2 - next.event unit_lost\n")
            trial = SimpleNamespace(path=folders[1], seat=2)
            original = (folders[0]/"game.log").read_text()
            for context in ("-", "next"):
                (trial.path/"game.log").write_text(original + message.replace(" - ", f" {context} "))
                panel.audit.check_replay(trial, folders[0], observation="field.loss")
            for extra in (message.replace("p2", "p1"), message.replace("field.loss", "field.losses"),
                          message.replace("next.print", "next.cmd"), message.replace("field.loss", "field.pause")):
                (trial.path/"game.log").write_text(original + extra)
                with self.assertRaises(ValueError):
                    panel.audit.check_replay(trial, folders[0], observation="field.loss")
            (trial.path/"game.log").write_text(original + message)
            (trial.path/"ticks").write_bytes(b"different tick\n")
            with self.assertRaises(ValueError):
                panel.audit.check_replay(trial, folders[0], observation="field.loss")

    def test_distinct_clocks(self):
        self.assertEqual(panel.clocks(games(), "home"), (6, {"short": 6, "other": 8}))
        for data in ([], games()[1:], games()[:-1], games()+games()[:1], games()[3:]):
            with self.assertRaises(ValueError):
                panel.clocks(data, "home")
        data = games()
        data[3].seat = 2
        with self.assertRaises(ValueError):
            panel.clocks(data, "home")

    def test_only_unchanged_commands_need_exact_replay(self):
        with patch.object(panel.audit, "score", rows), patch.object(panel.audit, "check_replay") as check:
            common, extra = panel.score(games(), "home")
            self.assertEqual([c.args[1] for c in check.call_args_list], ["home0", "home1"])
        self.assertEqual({r["sample_ms"] for r in common}, {60})
        self.assertEqual({r["sample_ms"] for r in extra}, {80})
        self.assertEqual({r["comparison"] for r in extra}, {"other"})
        self.assertEqual(len(extra), 4)

    def test_replacements_must_cover_the_same_games(self):
        data, extra = list(rows(games())), replacements()
        later = panel.paired(data, extra, "home", "other")
        self.assertEqual(later, extra)
        self.assertEqual({r["sample_ms"] for r in panel.paired(data, extra, "home", "short")}, {60})
        for invalid in [extra[1:], extra+extra[:1], [dict(extra[0], result="win"), *extra[1:]],
                        [dict(extra[0], sample_ms=59), *extra[1:]], [dict(extra[0], seat=2), *extra[1:]]]:
            with self.assertRaises(ValueError):
                panel.paired(data, invalid, "home", "other")

    def test_repair_filter_uses_later_pairs(self):
        data, extra = list(rows(games())), replacements()
        extra[1]["holds"] = 1
        self.assertEqual(panel.repair_pairs(data, extra, "home", "other"), extra[:2])
        self.assertEqual(panel.repair_pairs(data, [], "home", "other"), [])
        data[2]["holds"] = 1
        with self.assertRaisesRegex(ValueError, "missing repair control"):
            panel.repair_pairs(data[1:], [], "home", "other")

    def test_only_extend_the_unfinished_side_of_a_decided_pair(self):
        data = [dict(r, seed=i, bronze_ms=None, three_iron_ms=None, three_gold_ms=50)
                for i in (14, 15) for r in rows(games())]
        data[1]["result"] = "loss"
        data[4]["result"] = data[5]["result"] = "win"
        entry = dict(data[0], final_ms=200, final_result="loss", verified_ticks=50, verified_events=7)
        shared = dict(entry, offset=1)
        def checked(*cases):
            return list(panel.continuations(data, cases, "home", ["short", "other"]))

        finished = checked(entry, shared)
        self.assertEqual([r["comparisons"] for r in finished], ["short", "short/other"])
        for change, results in (("short", ["loss", "loss"]), ("other", ["cap", "loss"])):
            pairs = list(panel.summary(data, finished, "home", change))
            self.assertEqual([x["before_result"] for x in pairs[:2]], results)
            self.assertEqual([x["before_result"] for x in pairs[2:]], ["cap", "cap"])
            self.assertIsNone(pairs[0]["before_gold_90"])
        for cases in [(entry,), (entry, shared, entry), (entry, dict(shared, seat=2)),
                      (dict(entry, sample_ms=1), shared), (dict(entry, final_ms=99), shared),
                      (dict(entry, verified_events=0), shared), (entry, dict(shared, final_result="unknown"))]:
            with self.assertRaises(ValueError):
                checked(*cases)

    def test_across_batches(self):
        with tempfile.TemporaryDirectory() as tmp:
            dirs = [Path(tmp)/str(k) for k in (14, 13)]
            for d in dirs:
                d.mkdir()
                panel.write(d/"games.csv", [dict(r, seed=int(d.name)) for r in rows(games())])
                panel.write(d/"later.csv", [dict(r, seed=int(d.name)) for r in replacements()])
            out = Path(tmp)/"combined"
            with patch.object(panel.stats, "summarize", lambda pairs, m: {"metric": m, "size": len(pairs)}):
                panel.combine(dirs, out, "home", ["short", "other"])
            self.assertEqual([r["seed"] for r in panel.stats.read([out/"games.csv"])], ["13"]*6+["14"]*6)
            stats = list(panel.stats.read([out/"spread.csv"]))
            self.assertEqual({r["size"] for r in stats}, {"2"})
            self.assertEqual({r["clock"] for r in stats}, {"common", "pair"})
            with self.assertRaises(ValueError):
                panel.combine(dirs, out, "home", ["other"])
            with self.assertRaises(ValueError):
                panel.combine([dirs[0], *dirs], out, "home", ["short", "other"])


if __name__ == "__main__":
    unittest.main()
