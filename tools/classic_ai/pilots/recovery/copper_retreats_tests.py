"""Check paired citizen selections and the two-minute observation window."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_retreats as replay


def notice(**changes):
    return dict(n=5, moving=4, close=3, same=2, kept=2, x=10, y=20) | changes


def report(workers, deaths=()):
    row = dict(ms=100, x=10, y=20, pulled=len(workers), workers=workers, result="ok" if workers else None,
               identified=True, same_destination=len(workers), redirected=0, turnbacks=[])
    return dict(evacuations=[row], casualties=[dict(worker=w, ms=ms) for w, ms in deaths])


class Retreats(unittest.TestCase):
    def test_verifies_the_last_two_distinct_retreat_destinations(self):
        a = dict(ms=1000, withdrawal="militia", a=24, b=13)
        b = dict(a, ms=5000, a=8)
        orders = [a, b, dict(b, ms=9000)]
        self.assertTrue(replay.returning(orders, 10000, (24, 13)))
        self.assertFalse(replay.returning(orders, 10000, (10, 13)))
        self.assertFalse(replay.returning(orders, 21000, (24, 13)))
        self.assertFalse(replay.returning([a, dict(ms=3000), b], 10000, (24, 13)))
        self.assertFalse(replay.returning([a, dict(b, a=12)], 10000, (24, 13)))

    def test_return_policy_can_reject_repeats_separately(self):
        replay.verify_counts("course", notice(turns=2))
        replay.verify_counts("holdcourse", notice(turns=1))
        with self.assertRaises(ValueError):
            replay.verify_counts("course", notice(turns=1))
        with self.assertRaises(ValueError):
            replay.verify_counts("holdcourse", notice(turns=3))

    def test_last_command_must_be_a_recent_withdrawal_to_the_group_tile(self):
        move = dict(ms=1500, action="move", withdrawal="militia", a=10, b=20)
        histories = {1: [move], 2: [move, dict(move, ms=2000, a=12)],
                     3: [move, dict(ms=3000, action="gather")], 4: [dict(move, ms=1000)],
                     5: [], 6: [move, dict(ms=13000, action="gather")]}
        data = {k: dict(orders=orders) for k, orders in histories.items()}
        self.assertEqual(replay.preceding(data, set(data), 13000, (10, 20)),
                         dict(prior_same=2, prior_different=1, prior_other=3))

    def test_all_workers_including_survivors(self):
        data = report([1, 2, 3, 4])
        first = data["evacuations"][0]
        first.update(same_destination=2, redirected=1, turnbacks=[dict(worker=3)])
        data["evacuations"].extend([dict(first, ms=200), dict(first, result="refused")])
        self.assertEqual(replay.pressure(data, 100, 199),
                         dict(orders=1, selections=4, repeated=2, redirected=1, turnbacks=1))
        self.assertEqual(replay.pressure(data, 100, 200)["selections"], 8)
        for change in (dict(identified=False), dict(workers=[1, 2, 3, 1]), dict(redirected=3), dict(redirected=0)):
            with self.assertRaises(ValueError):
                replay.pressure(dict(evacuations=[first | change]), 100, 200)

    def test_kept_counts_match_the_actual_rule(self):
        replay.verify_counts("precise", notice())
        replay.verify_counts("closeby", notice(kept=3))
        replay.verify_counts("remember", notice(kept=4))
        for arm, data in (("precise", notice(kept=3)), ("closeby", notice(close=5, kept=5)),
                          ("remember", notice(kept=5)), ("attending", notice())):
            with self.assertRaises(ValueError):
                replay.verify_counts(arm, data)

    def test_passive_trace_only_removes_the_observers_own_lines(self):
        with TemporaryDirectory() as name:
            games = []
            for key in ("home", "attending"):
                folder = Path(name)/key
                folder.mkdir()
                (folder/"ticks").write_bytes(b"tick")
                (folder/"game.log").write_text("EE-GAME start\n")
                games.append(SimpleNamespace(path=folder, seat=1))
            log = folder/"game.log"
            for source in ("next", "-"):
                log.write_text(f"EE-GAME start\nEE-AI 1 p1 {source} next.print classic_lua militia.keep x=1\n")
                replay.check_passive(*games)
            log.write_text(log.read_text().replace(" p1 ", " p2 "))
            with self.assertRaisesRegex(ValueError, "observer"):
                replay.check_passive(*games)
            log.write_text("EE-GAME start\n")
            (folder/"ticks").write_bytes(b"changed")
            with self.assertRaisesRegex(ValueError, "observer"):
                replay.check_passive(*games)

    def test_follow_only_skipped_ids_through_the_shared_sample(self):
        changed = SimpleNamespace(arm="ironprecise", path=None, seat=1)
        row = dict(sample_ms=200000, order_ms=100, tick_ms=110)
        control = report([1, 2, 3, 4, 5], [(3, 120), (5, 120101), (1, 120100)])
        trial = report([1, 2, 4], [(3, 125000), (5, 120100)])
        loads = [(101, 1, 100), (120100, 3, 12), (120101, 3, 300)]
        with (patch.object(replay.retreats, "observe", return_value=(trial, [(100, notice())], loads)),
              patch.object(replay, "origin", return_value={})):
            def compare(**edits):
                return replay.matched(None, changed, row | edits, (control, loads))
            pair = compare()
            self.assertEqual((pair["workers"], pair["elapsed_ms"]), ("3/5", 120000))
            self.assertEqual((pair["before_dead"], pair["after_dead"], pair["before_dead_30s"]), (1, 1, 1))
            self.assertEqual(pair["after_delivered"], 12)
            self.assertEqual((pair["before_repeated"], pair["after_repeated"]), (5, 3))
            short = compare(sample_ms=20000)
            self.assertEqual((short["elapsed_ms"], short["after_dead"], short["before_dead_30s"]), (19900, 0, None))
            for edits in (dict(order_ms=101), dict(opponent_ms=50), dict(tick_ms=90)):
                with self.assertRaises(ValueError):
                    compare(**edits)
            trial["evacuations"][0]["workers"] = [1, 2, 6]
            with self.assertRaisesRegex(ValueError, "unexpected change"):
                compare()


if __name__ == "__main__":
    unittest.main()
