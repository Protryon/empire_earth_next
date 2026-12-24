"""Receipt attribution, replacement and observation windows after a raid."""
import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_miner_return as recovery

T = 600_000
SPAN = recovery.SPAN
SITES = {14: ("gold", 8, 20), 26: ("iron", 18, 2)}


def event(t, msg, seat=1):
    return f"EE-AI {t} p{seat} {msg} | f=20"


def order(t, patch=14, unit=2, result="ok"):
    return event(t, f"next next.cmd gather n=1 a={patch} b=0 first={unit} result={result}")


def paid(t, unit=2, kind=5, amount=15):
    return event(t, f"- deposit unit={unit} res={kind} amount={amount}")


def report(t, x=8, n=6):
    return event(t, f"next next.print classic_lua supply.mines kind=gold want=6 assigned={n} "
                    f"limit=6 from=0,0 omitted=0 sites=14:{x},20:{n}:full")


def victim(t, worker, doing="gold"):
    return (t, 1, "gold", dict(id=str(worker), x="11", y="20", doing=doing))


class TestMineReturn(unittest.TestCase):
    def test_map_can_be_learned_from_another_game_but_must_match(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            scores = []
            for arm in ("home", "cluster"):
                row = dict(seed="1200", offset="0", policy=arm)
                scores.append(row)
                path = recovery.folder(root, row)
                path.mkdir(parents=True)
                (path/"economy.json").write_text(json.dumps(dict(map=dict(seed=1200))))
                (path/"game.log").write_text("" if arm == "home" else report(T))
            self.assertEqual(recovery.map_sites(root, scores)["1200"], {14: SITES[14]})
            (path/"game.log").write_text(report(T)+"\n"+report(T+5, x=9))
            with self.assertRaisesRegex(ValueError, "changed resource"):
                recovery.map_sites(root, scores)
            (path/"economy.json").write_text(json.dumps(dict(map=dict(seed=1199))))
            with self.assertRaisesRegex(ValueError, "changed map"):
                recovery.map_sites(root, scores)

    def test_active_and_recent_use_different_evidence(self):
        lines = [order(1), paid(3), order(4, unit=7), paid(T-SPAN, unit=7),
                 order(T-9, patch=26, unit=7), order(T-1, patch=26, result="refused")]
        _, orders, loads = recovery.ledger(lines, 1, T, SITES)
        rows = list(recovery.link([victim(T-1, 2), victim(T, 7, "move"), victim(T, 10)], T, 1,
                                  SITES, orders, loads))
        self.assertEqual([r["patch"] for r in rows], [14, 14, None])
        self.assertEqual([r["after_copper"] for r in rows], [0, 1, 1])
        self.assertEqual(rows[1]["distance2"], 9)
        later, = recovery.link([victim(T+1, 7, "move")], T, 1, SITES, orders, loads)
        self.assertIsNone(later["patch"])
        self.assertEqual(len(recovery.stamps(rows)), 1)
        with self.assertRaisesRegex(ValueError, "owner"):
            list(recovery.link([victim(T, 7)], T, 2, SITES, orders, loads))
        with self.assertRaisesRegex(ValueError, "repeated"):
            list(recovery.link([victim(T, 7)]*2, T, 1, SITES, orders, loads))

    def test_do_not_infer_patch_from_a_nearby_miner_or_a_mismatching_load(self):
        _, _, loads = recovery.ledger([paid(1), order(2), paid(3, kind=6), paid(4, amount=0),
                                       order(5, patch=8), paid(6), paid(T+1)], 1, T, SITES)
        self.assertEqual([r.patch for r in loads], [None, None, None])
        with self.assertRaisesRegex(ValueError, "group gathering"):
            recovery.ledger([order(1).replace("n=1", "n=2")], 1, T, SITES)

    def test_windows_do_not_overlap_on_one_patch(self):
        def death(t, patch=14):
            return dict(patch=patch, after_copper=1, killed_ms=t)
        rows = [death(T), death(T, 26), death(T+10), death(T+SPAN), death(T+SPAN+1)]
        self.assertEqual([len(g) for g in recovery.stamps(rows)], [3, 1, 1])

    def test_follow_first_paying_workers_own_order_across_five_minute_boundary(self):
        s = T+SPAN
        lines = [order(1), paid(T), order(T+1, unit=8), order(T+21, unit=6),
                 order(s, unit=6), paid(s), paid(s+1, unit=6), paid(s+2, unit=12),
                 paid(s+SPAN, unit=6), paid(s+SPAN+1, unit=8)]
        reports, orders, loads = recovery.ledger(lines, 1, s+SPAN+1, SITES)
        first = [dict(patch=14, kind="gold", killed_ms=T, current=1, distance2=0)]
        row = recovery.window(first, s+SPAN+1, reports, orders, loads)
        self.assertEqual((row["after"], row["next_five"], row["all_next_five"]), (15, 30, 45))
        self.assertEqual((row["new_orders"], row["new_first"], row["follow_orders"],
                          row["follow_first"], row["follow_twice"], row["follow_repeated"]), (2, 0, 2, 1, 1, 1))
        self.assertEqual((row["follow_order_ms"], row["paid_order_ms"], row["paid_delay_ms"]), (1, 21, SPAN-20))
        self.assertEqual((row["follow_first_ms"], row["follow_twice_ms"]), (SPAN+1, 2*SPAN))
        early = recovery.window(first, s+1, reports, orders, loads)
        self.assertEqual(early["follow_ms"], SPAN+1)
        self.assertIsNone(early["follow_twice_ms"])

    def test_require_fresh_worker_and_two_real_deliveries_on_one_assignment(self):
        lines = [order(1), paid(T-SPAN), paid(T), order(T+1), paid(T+2), paid(T+3), order(T+4, unit=9),
                 paid(T+5, unit=9), order(T+6, unit=9), paid(T+7, unit=9), report(T+8),
                 order(T+9, unit=10), paid(T+10, unit=10), paid(T+11, unit=11),
                 paid(T+12, unit=11, kind=6), paid(T+SPAN, unit=10), paid(T+SPAN+1, unit=10)]
        reports, orders, loads = recovery.ledger(lines, 1, T+SPAN+1, SITES)
        first = [dict(patch=14, kind="gold", killed_ms=T, current=1, distance2=0)]
        row = recovery.window(first, T+SPAN+1, reports, orders, loads)
        self.assertEqual((row["before"], row["after"], row["last_minute"], row["all_after"]), (15, 90, 15, 105))
        self.assertEqual((row["new_orders"], row["new_first"], row["new_twice"], row["new_workers"]), (2, 2, 2, 1))
        self.assertEqual((row["order_wait_ms"], row["first_wait_ms"], row["twice_wait_ms"]), (4, 5, 7))
        self.assertEqual((row["second_wait_ms"], row["full_wait_ms"]), (SPAN, 8))
        early = recovery.window(first, T+11, reports, orders, loads)
        self.assertEqual(early["observed_ms"], 11)
        self.assertIsNone(early["second_wait_ms"])
        self.assertIsNone(early["last_minute"])

    def test_repeat_filter_never_pools_draws_or_counts_partial_windows(self):
        row = dict(seed=1, policy="base", offset=0, follow_ms=2*SPAN, before=10, after=10, next_five=5,
                   all_before=12, all_after=12, all_next_five=9, near=0, deaths=1, follow_order_ms=500,
                   follow_first_ms=SPAN+1, follow_twice_ms=None, paid_order_ms=501, paid_delay_ms=SPAN-500)
        rows = [row, row | dict(policy="test"), row | dict(offset=1), row | dict(offset=2, after=1, follow_ms=SPAN),
                row | dict(offset=3, follow_ms=SPAN-1), row | dict(offset=4, before=0)]
        a, b = [r for r in recovery.summaries(rows) if r["sample"] == "distinct" and r["site"] == "all"]
        self.assertEqual((a["incidents"], a["restored"], a["first"]), (3, 2, 0))
        self.assertIsNone(a["median_paid_delay_ms"])
        self.assertEqual((b["incidents"], b["restored_later"], b["first"], b["twice"]), (2, 0, 2, 0))


if __name__ == "__main__":
    unittest.main()
