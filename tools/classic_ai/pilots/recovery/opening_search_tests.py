"""Opening movement markers count only when a matching order actually succeeded."""
from pathlib import Path
import sys
import unittest
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parent))
import opening_search as study


def event(ms, body, seat=1):
    return f"EE-AI {ms} p{seat} {body} | f=0 w=450 s=100 g=100 i=0"


def move(ms, who=27, result="ok"):
    return event(ms, f"next next.cmd move n=1 a=13 b=31 first={who} result={result}")


def scout(ms, seat=1):
    return event(ms, "next next.print classic_lua home.scout x=13 y=31", seat)


def death(ms, who):
    return event(ms, f"next next.death unit=citizen x=1 y=20 id={who} killer=2:inf02_spearman:s")


def credit(ms, resource=2, who=27):
    return event(ms, f"- deposit unit={who} res={resource} amount=12")


class OpeningSearch(unittest.TestCase):
    def test_move_needs_the_right_clock_destination_and_seat(self):
        for order in [move(500000, result="no"), move(500001), move(500000).replace("a=13", "a=1"),
                      move(500000).replace("p1", "p2"), move(500000).replace("n=1 ", "n=2 ")]:
            self.assertRaises(ValueError, study.trips, [order, scout(500000)], 1, 800000)
        self.assertRaises(ValueError, study.trips, [move(500000), scout(500000), scout(500000)], 1, 800000)

    def test_one_worker_can_scout_twice(self):
        lines = [scout(479999), scout(500000, 2), credit(480000), move(500000), scout(500000),
                 credit(500010, 3), move(550000), scout(550000), credit(550010, who=17),
                 credit(611000), death(800000, 27), scout(800001)]
        self.assertEqual(study.trips(lines, 1, 800000), dict(
            first_trip=500000, trips=2, scouts=1, deposited_after=1, scout_food=12, scouts_lost=1))
        self.assertEqual(study.trips(lines, 1, 799999)["scouts_lost"], 0)

    def test_opening_scouts_and_first_credit(self):
        lines = [move(10000), scout(10000), move(10000, 28), scout(10000),
                 move(30000), scout(30000), credit(36000, 3), credit(38000, who=50),
                 credit(40000, who=28), credit(60000)]
        result = study.trips(lines, 1, 50000, opening=True)
        self.assertEqual((result["first_wave"], result["scouts"], result["trips"]), (2, 2, 3))
        self.assertEqual((result["first_food_ms"], result["scout_food"]), (38000, 12))
        with self.assertRaisesRegex(ValueError, "duplicate"):
            study.trips(lines[:2] * 2, 1, 50000, opening=True)

    def test_first_assignment_is_separate_from_deposit(self):
        samples = {i: dict(ms=30000*i, gather_food=int(i >= 3), food=20*i) for i in range(1, 61)}
        self.assertEqual(study.startup(samples), dict(first_assignment_ms=90000, food_6=240))
        del samples[1]
        self.assertRaises(ValueError, study.startup, samples)

    def test_repeats_need_the_original_scout_clock_and_tick_prefix(self):
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            for tag in ("ref", "one", "four"):
                path = root / "9" / f"1-{tag}"
                path.mkdir(parents=True)
                (path / "ticks").write_bytes(b"CT 1 ms=10 x\nCT 2 ms=20 y\n")
                logs = [move(17), scout(17)] if tag == "ref" else [
                    event(17, "next next.print classic_lua decision.roll draws=18")]
                (path / "game.log").write_text("\n".join(logs))
            a = dict(first_trip=17, seed=9, seat=1, policy="one")
            b = dict(a, policy="four")
            self.assertEqual(study.replay(root, "ref", 1, a, b), dict(count=1, draws="18"))
            self.assertRaises(ValueError, study.replay, root, "ref", 1, a, dict(b, first_trip=20))
            ref = root / "9/1-ref"
            (ref / "game.log").write_text("\n".join([move(15), scout(15)]))
            self.assertRaisesRegex(ValueError, "unperturbed", study.replay, root, "ref", 1, a, b)
            (ref / "ticks").write_bytes(b"CT 1 ms=10 z\nCT 2 ms=20 y\n")
            self.assertRaisesRegex(ValueError, "differ", study.replay, root, "ref", 1, a, b)

    def test_split_deliveries_at_the_sample(self):
        sample = dict(army=2, workers=10, boats=1, gold=20, iron=90)
        snapshots = {2: dict(sample, ms=60001, food=25), 4: dict(sample, ms=120002, food=40)}
        entries = [
            event(10, "- deposit cls=3 res=2 amount=15", 2),
            event(20, "- deposit cls=4 res=6 amount=5"),
            event(1500, "- deposit cls=32 res=2 amount=12"),
            event(59999, "- deposit cls=6 res=2 amount=10"),
            "EE-GAME 60001 p1 sample epoch=1",
            event(60001, "- deposit cls=7 res=2 amount=15"),
            "EE-GAME 120002 p1 sample epoch=1",
        ]
        def totals(lines, cutoff=120002):
            return study.deliveries(lines, 1, snapshots, cutoff, ({"6", "7"}, {"32"}), minutes=(1, 2))
        result = totals(entries)
        self.assertEqual((result["land_1"], result["fish_1"], result["other_food_1"]), (12, 10, 3))
        self.assertEqual((result["land_2"], result["fish_2"], result["other_food_2"]), (12, 25, 3))
        with self.assertRaises(ValueError):
            totals(entries, 120001)
        shorter = totals(entries, 119999)
        self.assertEqual(set(shorter), set(result))
        self.assertEqual(shorter["fish_1"], 10)
        self.assertTrue(all(v is None for k, v in shorter.items() if k.endswith("_2")))
        self.assertEqual(shorter, totals(entries[:-1], 119999))
        for lines in (entries[:-1], [event(12, "- deposit res=2 amount=5")] + entries, entries[:3] + entries):
            with self.assertRaises(ValueError):
                totals(lines)

    def test_schedule(self):
        samples = {i: dict(ms=i * 30000 + 35, gather_food=12 if i < 28 else 13,
                           food=i*16, stock_wood=500, workers=29, army=3, boats=0)
                   for i in range(16, 61)}
        d = study.supply(samples)
        self.assertEqual((d["more_than_twelve"], d["food_30"], d["gather_food_10"]), (840035, 960, 12))
        del samples[44]
        self.assertRaises(ValueError, study.supply, samples)


if __name__ == "__main__":
    unittest.main()
