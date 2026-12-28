"""Verify food thresholds, matching clocks and the cost of losing citizens."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_food_losses as study


def sample(t, **change):
    return dict(dict(ms=t, age=2, workers=50, staffed=8, stock=200, food_5=600, metal_5=50, wood_5=200), **change)


def stream(stop=25):
    return [sample(30_000*i) for i in range(stop)]


class Food(unittest.TestCase):
    def test_same_map_in_both_seats_and_legacy_control(self):
        game = dict(seed="123", seat="1", offset="5", policy="home", sample_ms=900000)
        for seat, legacy, expected in (("1", None, "a/rnghome05"), ("2", None, "b/rnghome05"),
                                       ("2", "old", "b/old")):
            row = game | dict(seat=seat, policy="control" if legacy else "home")
            with patch.object(study.LOG, "path_lines", side_effect=FileNotFoundError) as read:
                with self.assertRaises(FileNotFoundError):
                    study.analyze(Path("a"), row, legacy, second=Path("b"))
                read.assert_called_once_with(Path(expected)/"123"/"game.log")

    def test_thresholds(self):
        s = [sample(0), sample(1, staffed=7), sample(2, age=1), sample(3, food_5=599),
             sample(4, age=3, stock=199), sample(5, staffed=16, food_5=800)]
        study.supply(s, 40)
        tags = [study.classify(t, 40) for t in s]
        self.assertEqual([t["rich"] for t in s], [True, False, False, False, True, True])
        self.assertIn("rich_cash", tags[0])
        self.assertEqual(tags[1], ["copper_thin", "rich_4plots"])
        self.assertEqual(tags[2], ["pre"])
        self.assertEqual(tags[3], ["copper_thin", "rich_2"])
        self.assertIn("later_rich", tags[4])
        self.assertNotIn("rich_cash", tags[4])
        self.assertIn("rich_4", tags[5])
        self.assertIn("rich_16plots", tags[5])
        study.supply(s, 50)
        self.assertFalse(s[0]["rich"])

    def test_rolling_deposits_and_accepted_orders(self):
        lines = ["EE-GAME 0 p2 sample epoch=1 stock=9/2/1/0/0 citizens=5 boats=1"]
        for t in range(30_000, 330_001, 30_000):
            lines.append(f"EE-GAME {t} p2 sample epoch=2 stock=99/2/1/0/0 citizens=12 boats=3")
        lines += ["EE-GAME 330000 p2 fields staffed=8", "EE-GAME 330000 p1 fields staffed=57"]
        for ms, seat, res in ((29999, 2, 2), (30000, 2, 2), (31000, 2, 4), (32000, 2, 3), (33000, 2, 5),
                              (33001, 2, 6), (49000, 1, 2), (329999, 2, 2), (330000, 2, 2)):
            lines.append(f"EE-AI {ms} p{seat} - deposit res={res} carried=15 amount=18 t={ms}")
        for ms, tech, ok in ((700, 1074, "fail"), (800, 998, "ok"), (900, 1074, "ok")):
            lines.append(f"EE-AI {ms} p2 next next.cmd train n=1 a={tech} b=1 result={ok} reason=none")
        samples, paid = study.ledger(lines, 2, 330000)
        last = samples[-1]
        self.assertEqual((last["food_5"], last["wood_5"], last["metal_5"]), (36, 18, 36))
        self.assertEqual((last["staffed"], last["workers"], last["stock"]), (8, 9, 99))
        self.assertEqual(samples[1]["staffed"], 0)
        self.assertEqual(paid, [900])
        with self.assertRaises(ValueError):
            study.ledger(lines[1:], 2, 330000)

    def test_before_loss_and_follow_up(self):
        samples = stream(46)
        samples[1].update(staffed=1, workers=45)
        samples[21].update(workers=48, metal_5=25, food_5=601)
        deaths = [30_000, 30_000, 30_001, 31_000, 610_000, 630_000, 630_001, 1_300_000]
        paid = [29_999, 30_000, 31_111, 630_000, 630_002]
        row, episodes = study.measure(samples, 40, deaths, paid, {})
        self.assertEqual((row["copper_rich"], row["copper_thin"]), (6, 2))
        self.assertEqual(row["citizen_ms"]-row["rich_citizen_ms"], 45*30000)
        a, b = episodes
        self.assertEqual((a["killed"], a["ordered"], a["after"], a["change"]), (6, 2, 48, -2))
        self.assertEqual((a["paid_by_stock"], a["after_metal_5"], a["lowest"]), (0, 25, 45))
        self.assertEqual((b["killed"], b["ordered"], b["at_least_as_many"]), (1, 1, 1))
        self.assertEqual(b["until_ms"], 1_260_000)
        self.assertEqual(row["deaths"], 8)  # Late, incomplete windows still count.

    def test_staffing_distinguishes_boats_and_available_room(self):
        lines = []
        for ms, target, citizens, pop, stock in ((1000, 8, 8, 14, 50), (61000, 8, 7, 15, 50),
                                                  (121000, 8, 7, 13, 20), (181000, 7, 7, 13, 100)):
            head = f"EE-AI {ms} p2 next next.print classic_lua "
            lines += [head + f"labor.jobs patches=2 fields={target-5} hunt=0 wood=3 boats=2 land_target={target}",
                      head + f"t={ms//1000} e=3 cit={citizens}/{target+2} pop={pop}/15 stock={stock}/0/0/0/0"]
        ep = dict(ms=1300, until_ms=200000)
        study.staffing(lines, 2, 200000, [ep], 50)
        self.assertEqual((ep["views"], ep["below"], ep["below_and_room"], ep["below_room_food"]), (3, 2, 1, 0))
        self.assertEqual((ep["land_target_delta"], ep["fields_delta"], ep["last_missing"]), (-1, -1, 0))
        original = lines[-1]
        lines[-1] = original.replace("cit=7/9", "cit=7/7") + " boats=2"
        same = dict(ms=1300, until_ms=200000)
        study.staffing(lines, 2, 200000, [same], 50)
        self.assertEqual(same, ep)
        lines[-1] = original.replace("cit=7/9", "cit=7/10")
        with self.assertRaises(ValueError):
            study.staffing(lines, 2, 200000, [ep], 50)

    def test_each_map_has_one_vote_and_all_deaths_still_count(self):
        results, pairs = [], []
        for n, i, delta in ((1, 0, 25), (1, 1, -5), (2, 0, 40), (3, 0, -2)):
            key = dict(seed=n, seat=1, offset=i, sample_ms=30_000)
            a, b = stream(2), stream(2)
            if n == 2:
                b[0]["age"] = 1
            def entry(samples, policy, lead, losses):
                row, events = study.measure(samples, 40, losses, [], dict(key, policy=policy))
                row.update(dict.fromkeys(study.SCORE, 0), deposit_net_advantage=lead)
                results.append(row)
                return row, events, samples, losses
            pairs.append(study.paired(entry(a, "base", 12, []), entry(b, "trial", 12+delta, [100])))
        totals, = study.review(results, pairs, "base")
        self.assertEqual((totals["pairs"], totals["maps"], totals["lead_mean"], totals["lead_median"]),
                         (4, 3, 16, 10))
        self.assertEqual((totals["deaths"], totals["rich"], totals["outside"], totals["mixed"]), (4, 3, 1, 1))
        pairs[0]["trial_both"] = 0
        with self.assertRaises(ValueError):
            study.review(results, pairs, "base")

    def test_shared_supply(self):
        def entry(samples, lost, price=40):
            result, events = study.measure(samples, price, lost, [],
                                           dict(seed=1, seat=2, offset=0, policy="arm", sample_ms=90_000))
            return result, events, samples, lost
        a, b = stream(4), stream(4)
        a[1]["staffed"] = a[2]["staffed"] = b[2]["staffed"] = 0
        left, right = entry(a, [1, 60_000]), entry(b, [30_000, 30_001, 60_001])
        row = study.paired(left, right)
        self.assertEqual((row["base_both"], row["base_mixed"], row["base_neither"]), (1, 1, 0))
        self.assertEqual((row["trial_both"], row["trial_mixed"], row["trial_neither"]), (1, 1, 1))
        with self.assertRaises(ValueError):
            study.paired(left, entry(stream(4), [], 50))
        with self.assertRaises(ValueError):
            study.paired(left, entry(stream(3), []))
        for lost in ([0], [90_001], [20, 10]):
            with self.assertRaises(ValueError):
                entry(stream(4), lost)


if __name__ == "__main__":
    unittest.main()
