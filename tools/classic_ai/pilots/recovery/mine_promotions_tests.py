"""Check paired promotion sites, garrison receipts and metal deposits."""
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import mine_promotions as m
from dark_mines_tests import trip


def select(store=73, miners=6):
    return f"EE-AI 900000 p1 next next.print classic_lua trial.mine store={store} workers={miners} | i=20"


def order(store, outcome="ok"):
    return f"EE-AI 900000 p1 next next.cmd garrison n=1 a={store} b=0 first=9 result={outcome} reason=none"


class Promotions(unittest.TestCase):
    def test_match_only_the_changed_site(self):
        base = [order(4), order(5), order(5)]
        trial = [select(), order(73), order(4), order(73)]
        self.assertEqual(m.destinations(base, trial, 1), (900000, 5, 73, 6))
        self.assertIsNone(m.destinations(base, trial, 2))
        with self.assertRaisesRegex(ValueError, "control"):
            m.destinations(trial, base, 1)
        for invalid in ([select(), order(4), order(73, "blocked")],
                        [select(), order(73)], [select(44), order(73), order(4)],
                        [select(), order(4), order(73).replace("900000", "900001")]):
            with self.assertRaisesRegex(ValueError, "unique"):
                m.destinations(base, invalid, 1)

    def test_credited_amount_includes_rounding_and_partial_bonus(self):
        lines = [trip(2), trip(3, store=99), trip(4, resource=6), trip(5, resource=2),
                 trip(6).replace("p1", "p2"), trip(7), trip(8, resource=6)]
        lines[2] = lines[2].replace("amount=19 bonus=0.250", "amount=16 bonus=0.050")
        counts = m.deliveries(lines, 1, 3, 8, 8)
        self.assertEqual(counts["all_credited"], 54)
        self.assertEqual(counts["all_premium"], 9)
        self.assertEqual(counts["gold_credited"], 38)
        self.assertEqual(counts["iron_credited"], 16)
        self.assertEqual(counts["site_loads"], 2)
        self.assertEqual(counts["site_bonus_loads"], 2)
        self.assertEqual(counts["site_premium"], 5)

    def test_temporal_cutoff_and_the_same_starting_town(self):
        games = [dict(seed="40", offset="0", seat="1", sample_ms="1230000",
                      end_ms=str(stop), policy=k, order_ms="900000" if k == "oreTown" else "")
                 for k, stop in [("home", 2000000), ("oreTown", 1250000)]]
        with tempfile.TemporaryDirectory() as name:
            prefix = Path(name)/"games"
            folders = [Path(name)/"games1"/f"rng{r['policy']}00"/"40" for r in games]
            for path in folders:
                path.mkdir(parents=True)
            start = trip(899999, store=73)
            for path, rows in zip(folders, [[order(7)], [select(), order(73)]], strict=True):
                (path/"game.log").write_text("\n".join([start, *rows, trip(900000), trip(1250000)])+"\n")
            def audit():
                return list(m.collect(prefix, games, "oreTown"))
            report = audit()
            self.assertEqual([x["site_loads"] for x in report[:2]], [0, 1])
            self.assertEqual([x["all_loads"] for x in report[2:]], [1]*6)
            self.assertEqual([x["full"] for x in report[::2]], [1, 1, 0, 0])
            self.assertEqual(report[-1]["span_ms"], 350000)
            games[1]["order_ms"] = "800000"
            with self.assertRaisesRegex(ValueError, "promotion tick"):
                audit()
            games[1]["order_ms"] = "900000"
            with (folders[1]/"game.log").open("a") as out:
                out.write(trip(899998)+"\n")
            with self.assertRaisesRegex(ValueError, "before"):
                audit()
            for path in folders:
                for part in ("ticks", "economy.csv", "game.log"):
                    (path/part).write_text("identical")
            self.assertEqual(audit(), [])
            (folders[1]/"ticks").write_text("different")
            with self.assertRaisesRegex(ValueError, "unexplained"):
                audit()


if __name__ == "__main__":
    unittest.main()
