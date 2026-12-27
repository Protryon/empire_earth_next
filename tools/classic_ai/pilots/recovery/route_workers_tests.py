import csv
from io import StringIO
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import route_workers as routes


ORDER = "gather n=1 a=498 first=24 result=ok reason=none"
RECEIPT = f"EE-AI 5000 p2 next next.cmd {ORDER} | f=1"
HIT = "p1 combat hit source=42 victim=24 owner=2 x=77 y=51 hp=8"
LOAD = "p2 - deposit unit=24 res=3 amount=15"
DEATH = "p2 next next.death unit=citizen id=24 killer=1:bow:s now=farm"
INCOME = ("seat,ms,wood,food,iron,stone,gold\n"
          "opponent,4200,7,1,0,51,0\n"
          "local,4200,1,1,1,1,1\n"
          "opponent,304200,8,3,0,55,3\n")


def watch(lines):
    return routes.follow(lines, 2, 5000, ORDER, 300000)


class RouteWorkers(unittest.TestCase):
    def test_hits_deliveries_and_deaths_use_exact_boundaries(self):
        row = watch([RECEIPT, f"EE-AI 5000 {HIT}", f"EE-AI 5000 {LOAD}",
                     f"EE-AI 5500 {HIT.replace('hp=8', 'hp=0')}",
                     f"EE-AI 5500 {HIT.replace('p1', 'p2')}",
                     f"EE-AI 6000 {HIT}", f"EE-AI 7000 {HIT}", f"EE-AI 8000 {LOAD}",
                     f"EE-AI 305000 {DEATH}", f"EE-AI 305001 {LOAD}"])
        self.assertEqual((row["first_hit_ms"], row["hit_x"], row["hit_y"]), (1000, "77", "51"))
        self.assertEqual((row["amount"], row["death_ms"], row["enemy_kill"], row["activity"]),
                         (15, 300000, 1, "farm"))
        row = watch([RECEIPT, f"EE-AI 305000 {LOAD}", f"EE-AI 305001 {DEATH}"])
        self.assertEqual((row["amount"], row["death_ms"], row["first_hit_ms"]), (15, "", ""))
        lost = watch([RECEIPT, f"EE-AI 6000 {DEATH} x=-10000 y=-10000 kd=3"])
        self.assertEqual((lost["death_ms"], lost["enemy_kill"]), (1000, 0))

    def test_displaced_worker_sent_to_explore_still_counts(self):
        order = "explore n=1 a=0 b=0 first=24 result=ok reason=none"
        lines = [RECEIPT.replace(ORDER, order), f"EE-AI 9390 {DEATH}"]
        with self.assertRaises(ValueError):
            routes.follow(lines, 2, 5000, order, 300000)
        row = routes.follow(lines, 2, 5000, order, 300000, allow_explore=True)
        self.assertEqual((row["target"], row["death_ms"], row["enemy_kill"]), ("explore", 4390, 1))
        with self.assertRaises(ValueError):
            routes.follow([RECEIPT], 2, 5000, order, 300000, allow_explore=True)

    def test_reject_missing_changed_and_duplicate_orders(self):
        for lines in ([], [RECEIPT.replace("a=498", "a=499")], [RECEIPT, RECEIPT]):
            with self.assertRaises(ValueError):
                watch(lines)

    def test_check_the_resource_mix(self):
        samples = dict(before_ms="4200", after_ms="304200", income="10")
        self.assertEqual(routes.mix(StringIO(INCOME), 2, samples),
                         dict(food=2, wood=1, iron=0, stone=4, gold=3))
        for key in samples:
            with self.assertRaises(ValueError):
                routes.mix(StringIO(INCOME), 2, dict(samples, **{key:"12"}))

    def test_pair_the_same_worker_on_a_matched_draw(self):
        with TemporaryDirectory() as d:
            root = Path(d)/"mine"
            table = Path(d)/"windows.csv"
            before = ORDER
            after = ORDER.replace("498", "499")
            common = dict(seed=6, seat=2, order_ms=5000, seconds=300, count=1, draws=1,
                          before=before, after=after, income=10, before_ms=4200, after_ms=304200,
                          exchange=20, workers_lost=2)
            with table.open("w") as f:
                writer = csv.DictWriter(f, [*common, "policy"])
                writer.writeheader()
                for policy, order in (("base", before), ("side", after)):
                    writer.writerow(dict(common, policy=policy))
                    game = Path(f"{root}2") / f"rng{policy}At5000R100" / "6"
                    game.mkdir(parents=True)
                    (game/"game.log").write_text(RECEIPT.replace(ORDER, order) + "\n")
                    (game/"economy.csv").write_text(INCOME)
            a, b = routes.rows(root, table)
            self.assertEqual((a["target"], b["target"], b["gold"]), ("498", "499", 3))
            table.write_text(table.read_text().replace("a=499 first=24", "a=499 first=25"))
            with self.assertRaisesRegex(ValueError, "same worker"):
                list(routes.rows(root, table))


if __name__ == "__main__":
    unittest.main()
