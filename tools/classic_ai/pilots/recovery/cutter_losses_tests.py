from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cutter_losses as cutters


def gather(t, worker=8, tree=61, result="ok"):
    return (f"EE-AI {t} p1 next next.cmd gather n=1 a={tree} b=0 ids=abc first={worker} "
            f"result={result} reason=none | f=0")


def died(t, worker, age=10):
    return (f"EE-AI {t} p1 next next.death unit=citizen id={worker} x=3 y=4 d=12 "
            f"epoch=2 killer=2:spear:s now=move hit={age} | f=0")


def deposit(t, worker=8, res=3):
    return f"EE-AI {t} p1 - deposit unit={worker} cls=32 res={res} amount=15 | f=0"


def warning(t, worker, deadline=0, step="-"):
    return (f"EE-AI {t} p1 {step} next.print classic_lua cutters.loss worker={worker} "
            f"tree=60 order=5 until_ms={deadline} | f=0")


class CutterTests(unittest.TestCase):
    offer = "EE-AI 100 p1 next next.print classic_lua cutters.offer worker=8 tree=60 dest=61 start=1,4 site=5,8"

    def test_off_map_warning_and_order_need_the_same_worker_and_player(self):
        removed = died(10, 1).replace("x=3 y=4", "x=-10000 y=-10000")
        log = [removed, warning(12, 1), died(40, 2), warning(50, 2, 120050, "next"), self.offer, gather(100)]
        self.assertEqual(cutters.warnings(log, 1, 100),
                         dict(removals=2, off_map=1, off_map_enemy=1, cutter_losses=2, off_map_cutters=1,
                              warnings=1, extended_by_removal=1, redirects=1, without_combat_pair=1))
        self.assertFalse(any(cutters.warnings(log, 2, 100).values()))
        self.assertEqual(cutters.warnings(log, 1, 99)["redirects"], 0)
        for receipt in (gather(100, result="refused"), gather(100, tree=60)):
            self.assertEqual(cutters.warnings([*log[:-1], receipt], 1, 100)["redirects"], 0)
        with self.assertRaisesRegex(ValueError, "no matching removal"):
            cutters.warnings([removed, warning(12, 2)], 1, 100)
        with self.assertRaisesRegex(ValueError, "no active warning"):
            cutters.warnings(log[-2:], 1, 100)

    def test_warning_without_removed_worker_stays_active_until_the_deadline(self):
        removed = died(25, 3).replace("x=3 y=4", "x=-10000 y=-10000")
        log = [died(10, 1), warning(20, 1), removed, warning(30, 3, 120030),
               died(90000, 2), warning(90020, 2, 210020)]
        for t in (120030, 210019):
            lines = [*log, self.offer.replace("100 p1", f"{t} p1"), gather(t)]
            counts = cutters.warnings(lines, 1, t)
            self.assertEqual(counts["extended_by_removal"], 1)
            self.assertEqual(counts["without_combat_pair"], 0)
        with self.assertRaisesRegex(ValueError, "no active warning"):
            cutters.warnings([*log, self.offer.replace("100 p1", "210020 p1"), gather(210020)], 1, 210020)

    def test_previous_losses_measured_at_dispatch(self):
        # Death at 100 counts at the boundary. The two workers already
        # dispatched before it are not replacements for that first loss.
        log = [gather(10, 1), gather(11, 2), gather(12, 3), died(100, 1),
               gather(100, 4), died(120, 2), died(150, 3), died(180, 4),
               gather(180100, 8), deposit(180100), deposit(180101, res=2),
               deposit(180110, 9), deposit(180120), died(180130, 8)]
        rows = list(cutters.destinations(log, 1, 0))
        self.assertEqual([r[1] for r in rows], [0, 0, 0, 0, 4])
        self.assertEqual(list(cutters.destinations(log, 1, 180100)), [(61, 4, 15, 12, 20)])
        by_target = cutters.summarize(rows)[61]
        self.assertEqual([by_target[k] for k in ("deaths", "home", "three", "three_unpaid", "deposited")],
                         [5, 5, 1, 0, 15])
        self.assertEqual(list(cutters.destinations(log, 2, 0)), [])

    def test_other_targets_expiry_and_failed_commands(self):
        log = [gather(10, 1), died(100, 1), gather(200, 2, 62), gather(210, 2, result="failed"),
               died(300, 2), gather(180101), died(180200, 8)]
        rows = list(cutters.destinations(log, 1, 0))
        self.assertEqual([(r[0], r[1]) for r in rows], [(61, 0), (62, 0), (61, 0)])

    def test_trials_and_command_receipts(self):
        for target in (60, 61):
            for result in ("ok", "failed"):
                log = [self.offer, gather(100, tree=target, result=result)]
                self.assertEqual(list(cutters.decisions(log, 1, 100)), [(100, 8, 60, 61, result == "ok", target)])
                self.assertEqual(list(cutters.decisions(log, 2, 100)), [])
                self.assertEqual(list(cutters.decisions(log, 1, 99)), [])
        for rest in ([], [self.offer], [gather(101)], [gather(100, 9)], [gather(100, tree=59)],
                     [gather(100).replace("n=1", "n=2")]):
            with self.assertRaises(ValueError):
                list(cutters.decisions([self.offer, *rest], 1, 200))
        for target in (0, 60):
            with self.assertRaises(ValueError):
                list(cutters.decisions([self.offer.replace("dest=61", f"dest={target}"),
                                        gather(100, tree=target)], 1, 200))

    def test_only_accepted_with_alternative_and_full_followup(self):
        log = [self.offer.replace("dest=61", "dest=0"), gather(100, tree=60),
               self.offer.replace("AI 100", "AI 200"), gather(200), deposit(250),
               self.offer.replace("AI 100", "AI 300"), gather(300), deposit(350), died(3200, 8)]
        with TemporaryDirectory() as t:
            f = Path(t)
            (f / "game.log").write_text("\n".join(log))
            row = cutters.read(f, 1, 300200)
            short = cutters.read(f, 1, 300199)
        self.assertEqual([row[k] for k in ("offers", "no_alternative", "accepted", "changed")], [3, 1, 2, 2])
        self.assertEqual([row[k] for k in ("followed_5m", "returned_5m", "wood_5m", "lost_5m")], [1, 1, 15, 1])
        self.assertEqual([short[k] for k in ("followed_2m", "followed_5m")], [1, 0])

    def test_check_order_before_checksum_and_both_players(self):
        before = [gather(100, tree=60)]
        after = [gather(100)]
        old, new = [(100, 8, 60, 61, True, target) for target in (60, 61)]
        cuts = ([old], [new])
        cutters.check_dispatch(before, after, 1, 2000, *cuts, 1240)
        cutters.check_dispatch(before, before, 1, 2000, [], [], None)
        for changed, at in ((before, 200), ([], 200), (after, 99), (after, 2100), (after, None),
                            ([gather(100, 7)], 300), ([gather(90).replace("p1", "p2"), *after], 300)):
            with self.assertRaises(ValueError):
                cutters.check_dispatch(before, changed, 1, 2000, *cuts, at)
        with self.assertRaises(ValueError):
            cutters.check_dispatch(before, after, 1, 2000, [], [], None)

    def test_same_workers_on_first_divergent_dispatch(self):
        common = [(10, 4, 60, 0, True, 60)]
        before = [(20, w, 60, 62, True, 60) for w in (5, 7)]
        after = [(20, w, 60, 62, True, 62) for w in (5, 7)]
        later = [(30, 8, 71, 75, True, 75)]
        self.assertEqual(cutters.first_batch(common + before, common + after + later), (20, before, after))
        self.assertEqual(cutters.first_batch(common, common), (None, [], []))
        for a, b in ((before[:1], after), (before[::-1], after), (after, after),
                     (before * 2, after * 2), (common, [])):
            with self.assertRaises(ValueError):
                cutters.first_batch(a, b)


if __name__ == "__main__":
    unittest.main()
