"""Check the Stone cutoffs and distinguish requests, receipts and relief traces."""
import csv
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import stone_profile as profile


def event(ms, text, seat=1):
    return f"EE-AI {ms} p{seat} next {text} | f=100 w=200 s=300 g=400 i=500"


def train(ms, tech=2009, n=1, batch=2, result="ok"):
    return event(ms, f"next.cmd train n={n} a={tech} b={batch} result={result}")


def observe(lines):
    return profile.observe(lines, 1, 100)


STONE = "EE-GAME 10 p1 epoch to=1"
COPPER = "EE-GAME 100 p1 epoch to=2"
ALERT = event(21, "next.print classic_lua dispatch.defend why=hit at=10,14")
CLEAR = event(61, "next.print classic_lua dispatch.clear")


class StoneProfile(unittest.TestCase):
    def test_epoch_order_and_receipts(self):
        row = observe([train(9), train(10), STONE, train(10, 2024, 2), ALERT, train(23), train(25, result="failed"),
                       event(28, "next.print classic_lua purchases deferred=[reserve_iron=2]"),
                       event(32, "next.print classic_lua relief.train class=arch02_slinger"), CLEAR,
                       event(62, "next.print classic_lua purchases deferred=[reserve_food=4]"),
                       train(65, 1073), train(72, 2009), COPPER, train(100), "EE-GAME 101 p1 epoch to=3"])
        self.assertEqual((row["stone"], row["copper"], row["bronze"]), (10, 100, None))
        self.assertEqual((row["spearmen"], row["slingers"], row["clubmen"]), (2, 2, 1))
        self.assertEqual((row["first_slingers"], row["alert_slingers"], row["alert_spearmen"]), (23, 1, 0))
        self.assertEqual((row["relief"], row["first_relief"], row["reserve_reports"]), (1, 32, 1))
        self.assertRaises(ValueError, observe, [STONE, train(55, n=3, batch=2)])
        self.assertRaises(ValueError, observe, [STONE, event(52, "next.error budget_exceeded")])

    def test_both_ages_and_civilian_losses(self):
        death = "next.death unit=citizen x=0 y=8 d=16 killer=2:inf02_spearman:s doing=fight"
        row = observe([event(1, "deposit res=6 amount=17"), event(2, "deposit res=6 amount=15", seat=2),
                       event(5, death), STONE, event(10, "deposit res=5 amount=15"), ALERT,
                       event(30, death), event(31, death.replace("x=0 y=8", "x=-10000 y=-10000")),
                       event(45, death.replace("killer=2", "killer=0")), CLEAR, event(63, death.replace("16", "30")),
                       event(101, "deposit res=5 amount=18")])
        self.assertEqual((row["credit"], row["pre_gold"], row["pre_iron"]), (32, 0, 17))
        self.assertEqual((row["first_gold"], row["first_iron"]), (10, 1))
        self.assertEqual((row["killed"], row["stone_killed"], row["alert_killed"]), (3, 2, 1))
        self.assertEqual((row["core"], row["far"], row["fighting"]), (1, 1, 2))

    def test_both_policies_on_same_opening(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "panel.csv"
            def write(stock):
                with path.open("w", newline="") as stream:
                    writer = csv.DictWriter(stream, fieldnames=["seed", "seat", "sample_ms", "policy", *profile.SCORE_KEYS])
                    writer.writeheader()
                    for label, wood in [("today", 750), ("more", stock)]:
                        writer.writerow(dict(seed=42, seat=2, sample_ms=30001, policy=label, opening_stock_wood=wood))
            with patch.object(profile, "inspect", return_value={"raids": 2}):
                write(750)
                rows = profile.compare(Path(folder), [path])
                self.assertEqual([(r["control"], r["trial"], r["raids"]) for r in rows], [("today", "more", 2)] * 2)
                self.assertRaises(ValueError, profile.compare, Path(folder), [path, path])
                write(400)
                self.assertRaises(ValueError, profile.compare, Path(folder), [path])

    def test_copper_refill_needs_a_receipt_before_the_sample(self):
        def refill(ms, age, requested):
            return event(ms, f"next.print classic_lua army.refill name=inf02_spearman tech=2024 age={age} "
                             f"have=2 want=20 army=5 field=7 target=28 cap=540 requested={requested}")

        def orders(lines):
            return profile.copper_orders(lines, 1, 65, {"2024": "inf02_spearman"})

        early = [train(62, 2024, batch=1), refill(62, 2, 0)]
        self.assertRaises(ValueError, orders, [early[1]])
        self.assertRaises(ValueError, orders, early + [early[1]])
        lines = early + [train(65, 2024, batch=1), refill(65, 2, 1), refill(80, 2, 0)]
        self.assertEqual(orders(lines), dict(first_refill=62, refills=2, requested=1,
                                             spear_refills=2, sling_refills=0, max_field=7))
        later = orders([train(63, 2024, batch=1), refill(63, 3, 1)])
        self.assertEqual((later["first_refill"], later["refills"], later["max_field"]), (None, 0, None))

    def test_copper_observations_are_separate(self):
        samples = {i: dict(ms=i, epoch=e, army=n, stock_food=130, stock_iron=m)
                   for i, (e, n, m) in enumerate([(1, 1, 30), (2, 0, 20), (2, 7, 30), (2, 8, 30), (3, 1, 30)])}
        self.assertEqual(profile.army_samples(samples, 4, 2),
                         dict(copper_samples=3, copper_below_eight=2, copper_below_two=1, copper_weak_with_stock=1))

    def test_samples_pre_post_and_at_cutoff(self):
        samples = {i: dict(ms=i, epoch=e, army=n, stock_food=f, stock_iron=m)
                   for i, (e, n, f, m) in enumerate([(0, 0, 130, 30), (1, 1, 130, 30), (1, 8, 130, 30),
                                                    (1, 2, 129, 30), (1, 7, 130, 29), (1, 0, 130, 30)])}
        self.assertEqual(profile.army_samples(samples, 4),
                         dict(stone_samples=4, below_eight=3, below_two=1, weak_with_stock=1))


if __name__ == "__main__":
    unittest.main()
