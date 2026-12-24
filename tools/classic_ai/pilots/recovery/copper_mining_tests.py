"""Mining research and deposit accounting checks at shared sample boundaries."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_mining as study
import copper_mining_replay as replay


def sample(ms, iron=0, seat=1):
    return f"EE-GAME {ms} p{seat} sample epoch=3 gather=1/0/0/2/{iron}"


def order(ms, ok="ok", tech=4091):
    return (f"EE-AI {ms} p1 next next.cmd research n=1 a={tech} b=1 first=7 result={ok} reason=none "
            "| f=180 w=99 s=8 g=5 i=0")


def request(ms, tech=4091):
    return (f"EE-AI {ms} p1 {study.TRIAL}id={tech} workers=12 | f=330 w=199 s=8 g=5 i=0")


def payment(ms, *, kind=6, worker=7, store=9, load=15, extra=1):
    return (f"EE-AI {ms} p1 - deposit unit={worker} cls=32 res={kind} carried={load} amount={load+extra} "
            f"bonus=0.100 store={store} t={ms} | f=180 w=99 s=8 g=5 i=0")


class Mining(unittest.TestCase):
    def test_hand_axe_tracks_cutters_and_separates_other_technology(self):
        accepted = request(10, 3061).replace(study.TRIAL, study.AXE).replace("workers=12", "workers=16")
        lines = [sample(0).replace("1/0/0", "1/16/0"), accepted, order(11, tech=3061), order(12),
                 payment(20, kind=3), payment(25, kind=5), sample(100)]
        h = study.history(lines, 1, 100, wood=True)
        self.assertEqual([t for _, t, _ in h.payments], [3061])
        self.assertEqual(next(study.ledger(h))["material"], "wood")
        self.assertEqual(study.rate(h, 3, 0, 100)["worker_ms"], 1600)
        self.assertEqual(study.rate(h, 3, 0, 100)["carried"], 15)
        self.assertEqual([t for _, t, _ in study.history(lines, 1, 100).payments], [4091])
        with self.assertRaisesRegex(ValueError, "Hand Axe"):
            study.history([accepted.replace("workers=16", "workers=15")], 1, 100, wood=True)

    def test_replay_allows_only_the_expected_renaming(self):
        old = [request(4), order(6)]
        new = [old[0].replace(study.TRIAL, study.REQUEST), old[1]]
        self.assertEqual(list(replay.canonical(old, 1, False)), new)
        self.assertEqual(list(replay.canonical(new, 1, True)), new)
        h = study.history([sample(1), *new, sample(10)], 1, 10)
        item, = study.ledger(h)
        self.assertEqual((item["request_ms"], item["waited_ms"]), (4, 2))
        for lines, seat, named in ((old, 2, False), (new, 2, True), (old, 1, True), (new, 1, False)):
            with self.assertRaises(ValueError):
                list(replay.canonical(lines, seat, named))

    def test_selections_are_not_purchases(self):
        h = study.history([sample(1), order(5), request(8), order(10, "failed"), request(18, 4092),
                           order(20, tech=4092), sample(21), order(21)], 1, 21)
        old, iron, pending = study.ledger(h)
        self.assertEqual((old["request_ms"], old["paid_ms"]), (None, 5))
        self.assertEqual((iron["request_ms"], iron["paid_ms"], iron["waited_ms"]), (18, 20, 2))
        self.assertEqual((iron["metal"], iron["below_margin"]), ("iron", 1))
        self.assertEqual((pending["request_ms"], pending["paid_ms"], h.refused[4091]), (8, None, 1))

    def test_demand_minimum_and_receipts(self):
        for line in (request(8, 1234), request(8).replace("workers=12", "workers=7"),
                     order(8).split("|")[0], payment(8, kind=7), payment(8).replace("t=8 ", "t=7 ")):
            with self.subTest(line=line), self.assertRaises(ValueError):
                study.history([sample(1), line, sample(12)], 1, 12)

    def test_match_the_player_and_stop_at_the_sample(self):
        h = study.history([sample(1), payment(2), sample(2, seat=2), payment(2, worker=8),
                           payment(2).replace("p1 ", "p2 "), sample(2), payment(2)], 1, 2)
        self.assertEqual(len(h.loads), 2)
        for logs in ([sample(1)], [sample(1), sample(1), sample(2)], [sample(1), payment(3), sample(2)]):
            with self.assertRaises(ValueError):
                study.history(logs, 1, 2)

    def test_count_exposure_and_carried_amount_separately(self):
        h = study.history([sample(1), payment(4), sample(5, 3), payment(6), payment(9), sample(10)], 1, 10)
        values = study.rate(h, 6, 4, 9)
        self.assertEqual((values["worker_ms"], values["carried"], values["credit"]), (12, 30, 32))
        self.assertEqual((values["cycles"], values["median_ms"]), (1, 2))
        self.assertIsNone(study.rate(h, 6, 1, 5)["per_minute"])

    def test_cycles_must_be_consecutive_loads_at_the_same_site(self):
        for other in (payment(3, kind=2), payment(3, load=14), payment(3, store=12)):
            h = study.history([sample(1, 6), payment(2), other, payment(4), sample(6)], 1, 6)
            self.assertEqual(study.rate(h, 6, 1, 6)["cycles"], 0)
        h = study.history([sample(1, 6), payment(2), payment(3, worker=8), payment(4), sample(6)], 1, 6)
        self.assertEqual(study.rate(h, 6, 1, 6)["median_ms"], 2)
        self.assertEqual(study.rate(h, 6, 3, 6)["cycles"], 0)

    def test_control_uses_same_interval_and_short_games_do_not_disappear(self):
        end = 900000
        a = study.history([sample(2), sample(end)], 1, end)
        b = study.history([sample(2), order(700000), sample(end)], 1, end)
        rows = list(study.intervals({"home": a, "ore": b}, "ore"))
        self.assertEqual([r["complete"] for r in rows], [1, 1, 0, 0])
        self.assertEqual([r["start_ms"] for r in rows], [100000, 100000, 820000, 820000])
        self.assertIsNone(rows[0]["own_ms"])


if __name__ == "__main__":
    unittest.main()
