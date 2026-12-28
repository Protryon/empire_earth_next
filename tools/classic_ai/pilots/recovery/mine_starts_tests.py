import sys
from pathlib import Path
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import mine_starts as starts


def order(t, u=1, patch=5):
    return f"EE-AI {t} p1 next next.cmd gather n=1 a={patch} first={u} result=ok"


def drop(t, u, resource=6):
    return f"EE-AI {t} p1 - deposit unit={u} amount=15 res={resource}"


def death(t, u, age=1):
    return (f"EE-AI {t} p1 next next.death unit=citizen x=20 y=8 d=13 killer=2:archer:s "
            f"hit={age} doing=iron id={u}")


def cases(lines, end=400000):
    sites = {5: ("iron", 26, 20), 6: ("iron", 35, 20), 7: ("gold", 36, 20)}
    return list(starts.windows(lines, 1, {"2"}, sites, (10, 20), end))


class MiningStarts(unittest.TestCase):
    def test_nearest_separate_patch_and_different_worker_in_same_game(self):
        def job(t, worker, patch=6, loss=0, kind="iron", seat=1, complete=True):
            return dict(seat=seat, worker=worker, patch=patch, kind=kind, band="core", complete=complete,
                        start=t, risk="clear", paid=15 * (1-loss), unpaid_loss=loss)

        issue = dict(job(100, 1, 5, 1), risk="pair")
        rows = [issue, job(100, 1), job(100, 2, 5), job(100, 3, kind="gold"),
                job(100, 4, seat=2), job(100, 5, complete=False), job(91, 6), job(109, 7, loss=1), job(112, 8)]
        self.assertFalse(list(starts.alternatives(rows, 8)))
        v, = starts.alternatives(rows, 12)
        self.assertEqual((v["lag"], v["matches"], v["other_loss"], v["other_paid"]), (9, 2, 0.5, 7.5))
        self.assertEqual((v["unpaid_loss"], v["paid"]), (1, 0))
        self.assertEqual(list(starts.alternatives(rows, 9)), [v])

    def test_include_all_solo_starts_and_censor_the_last_window(self):
        rows = cases([order(1, patch=44), order(2), order(3), order(4, patch=7),
                      drop(50, 1, 5), order(180002, patch=6), drop(180002, 1), order(360002, patch=7)])
        self.assertEqual([(r["patch"], r["band"]) for r in rows], [(5, "core"), (6, "near"), (7, "remote")])
        self.assertEqual([(r["paid"], r["all_paid"]) for r in rows], [(0, 15), (15, 15), (None, None)])
        self.assertEqual([r["switched"] for r in rows], [1, 0, None])
        self.assertIsNone(rows[-1]["unpaid_loss"])

    def test_previous_order_in_a_closed_window_still_counts_as_a_repeat(self):
        rows = cases([order(1), order(2, 2), death(5, 2), order(23), order(180001),
                      order(180002, patch=6), order(360001)], end=600000)
        jobs = [r for r in rows if r["worker"] == 1]
        self.assertEqual([r["same_recent_order"] for r in jobs], [0, 1, 0])
        self.assertEqual([r["since_loss_ms"] for r in jobs], [None, 179996, 359996])

    def test_only_past_deaths_and_credits_on_the_same_mine_inform_the_order(self):
        lines = [order(1), order(2, 2), order(3, 3), death(50, 1), drop(51, 3),
                 order(55, 4), death(60, 2), order(60, 5), order(61, 6), order(62, 7, 6), death(90, 6)]
        rows = {r["worker"]: r for r in cases(lines)}
        self.assertEqual((rows[4]["risk"], rows[4]["paying"]), ("recent", 1))
        self.assertEqual((rows[5]["risk"], rows[5]["since_loss_ms"]), ("recent", 10))
        self.assertEqual((rows[6]["risk"], rows[6]["paying"], rows[6]["unpaid_loss"]), ("pair", 1, 1))
        self.assertEqual((rows[7]["risk"], rows[7]["paying"]), ("clear", 0))
        self.assertEqual(starts.risk([1, 90001], 690000), "pair")
        self.assertEqual(starts.risk([1, 90001], 690001), "clear")
        self.assertEqual(starts.risk([1, 90002], 100000), "recent")

    def test_do_not_blame_wrong_kind_or_garrison(self):
        lines = [order(55, 1, 7), order(56, 2), death(60, 1), drop(61, 2, 5),
                 death(62, 2).replace("x=20 y=8", "x=-10000 y=-10000"),
                 order(65, 3, 7), order(66, 4), death(80, 4, 35)]
        rows = {r["worker"]: r for r in cases(lines)}
        self.assertEqual(rows[3]["risk"], "clear")
        self.assertEqual(rows[4]["risk"], "clear")
        self.assertEqual(rows[4]["hit_before"], 1)
        self.assertEqual((rows[2]["killed"], rows[2]["paid"], rows[4]["paying"]), (0, 0, 0))

    def test_exclude_groups_refusals_and_other_players(self):
        self.assertFalse(cases([order(1).replace("n=1", "n=2"), order(1).replace("ok", "failed"),
                                order(2).replace("p1", "p2"), order(100, patch=23)]))


if __name__ == "__main__":
    unittest.main()
