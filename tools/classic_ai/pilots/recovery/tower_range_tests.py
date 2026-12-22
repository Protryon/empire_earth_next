"""Regression checks for tower range and stone paid in a paired game."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import tower_range


class TowerRangeTests(unittest.TestCase):
    def setUp(self):
        tower = "class=b_guard_tower_paleo id=71"
        self.lines = [
            f"EE-AI 310438 p2 next next.print classic_lua tower.stats {tower} range=400 level=1 max=1 | s=482",
            f"EE-AI 310438 p2 next next.print classic_lua tower.range {tower} level=1 price=0/0/149/0/0 | s=334",
            "EE-AI 330000 p1 cp spend improve=0/0/0/0/0",
            "EE-AI 330500 p2 cp spend improve=0/0/148/0/0",
            f"EE-AI 370773 p2 next next.print classic_lua tower.stats {tower} range=500 level=2 max=1 | s=334",
            "EE-AI 380000 p1 cp unit.death unit=inf02_spearman killer=2:b_guard_tower_paleo:t kd=5",
            "EE-AI 399000 p2 next next.print classic_lua tower.stats class=b_guard_tower_copper id=89 "
            "range=500 level=2 max=1 | s=355",
            "EE-AI 400001 p1 cp unit.death unit=inf02_spearman killer=2:b_guard_tower_paleo:t kd=6",
        ]

    def read(self, verify=True):
        return tower_range.read(self.lines, 2, 400000, candidate=True, verify_spending=verify)

    def test_debit_progress_and_cutoff(self):
        r = self.read()
        self.assertEqual((r["stone_quote"], r["stone_debited"], r["stone_reported"]), (149, 148, 148))
        self.assertEqual((r["unit_kills"], r["at_least_five_tiles"]), (1, 1))
        self.assertEqual(r["ranges"], "paleo=500/copper=500")

    def test_missing_reported_improvements_in_older_builds(self):
        self.lines[3] = self.lines[3].replace("148", "0")
        with self.assertRaisesRegex(ValueError, "recorded 0"):
            self.read()
        self.assertEqual(self.read(False)["stone_reported"], 0)

    def test_funding_can_change_before_purchase_but_both_towers_must_improve(self):
        fields = dict(seat="2", seed="604", last_sample_ms="400000", first_changed_tick_ms="150000")
        pair = [(dict(fields, policy=p), Path(p)) for p in ("control", "trial")]
        with patch.object(tower_range.granary_pairs, "score_pairs", return_value=[pair]), \
                patch.object(tower_range.game_log, "path_lines", return_value=self.lines) as lines:
            records = list(tower_range.compare([], True, both_upgrade=True))
            self.assertEqual([r["stone_reported"] for r in records], [148, 148])
            for games in ([[], self.lines], [self.lines, []]):
                lines.side_effect = games
                with self.assertRaisesRegex(ValueError, "gain range"):
                    list(tower_range.compare([], True, both_upgrade=True))

    def test_earlier_change_requires_a_matching_placement_run(self):
        pair = (({"seed": "596"}, Path("old/game.log")),
                ({"first_changed_tick_ms": "1000"}, Path("new/game.log")))
        self.assertEqual(tower_range.purchase_tick(pair, 2000, None), "1000")
        self.assertEqual(tower_range.purchase_tick(pair, 950, Path("extra")), "1000")

        def rows(ms):
            return [None, ({"first_changed_tick_ms": ms}, [])]

        with patch.object(tower_range.granary_pairs.bank.exchange, "prices", return_value={}), \
                patch.object(tower_range.granary_pairs, "compare", side_effect=[rows(999), rows(1000), rows(2010)]):
            with self.assertRaisesRegex(ValueError, "placement alone"):
                tower_range.purchase_tick(pair, 2000, Path("extra"))
            self.assertEqual(tower_range.purchase_tick(pair, 2000, Path("extra")), 2010)

    def test_losses_separate_foundations_from_completed_towers_and_walls(self):
        def event(t, name, built, owner=1):
            return f"EE-AI {t} p2 cp building.lost unit=b_{name} x=6 y=11 built={built} last_owner={owner}"

        lines = [event(10, "guard_tower_paleo", 1), event(20, "wall", 1, -1),
                 event(30, "farm", 0), event(40, "farm", 0), event(50, "farm", 1)]
        lost = tower_range.building_losses(lines, 2, 40, 4)
        self.assertEqual((lost["finished"], lost["finished_tower"], lost["finished_wall"]), (2, 1, 1))
        self.assertEqual((lost["unfinished_farm"], lost["repeat_farm_site"]), (2, 1))
        self.assertEqual(lost["repeat_farm_under_fire"], 1)
        later = tower_range.building_losses([lines[2], event(125000, "farm", 0)], 2, 130000, 2)
        self.assertEqual((later["repeat_farm_site"], later["repeat_farm_under_fire"]), (1, 0))
        self.assertEqual((lost["finished_enemy"], lost["unfinished_enemy"]), (1, 2))
        with self.assertRaisesRegex(ValueError, "incomplete"):
            tower_range.building_losses(lines, 2, 40, 5)

    def test_payment_after_waiting_for_stone(self):
        self.lines[0] = self.lines[0].replace("310438", "10200").replace("s=482", "s=10")
        with self.assertRaisesRegex(ValueError, "missing recent stone"):
            self.read()
        self.lines.insert(1, "EE-AI 309980 p2 - deposit res=5 | f=3 w=1 s=482 g=1 i=2")
        self.lines.insert(2, "EE-AI 310000 p1 - deposit res=5 | s=45")
        self.assertEqual(self.read()["stone_debited"], 148)
        self.lines[1] = self.lines[1].replace("s=482", "s=417")
        with self.assertRaisesRegex(ValueError, "unexpected tower debit"):
            self.read()

    def test_queue_does_not_prove_range_changed(self):
        self.lines[4] = self.lines[4].replace("range=500", "range=400")
        with self.assertRaisesRegex(ValueError, "gain range"):
            self.read()

    def test_promotion_while_queued(self):
        copper = self.lines[6].replace("399000", "370773")
        self.lines[4] = copper
        with self.assertRaisesRegex(ValueError, "gain range"):
            self.read()  # A change of class alone proves nothing.
        self.lines.insert(4, copper.replace("370773", "325000").replace("range=500", "range=400"))
        self.assertEqual(self.read()["increase_seen_ms"], 370773)

    def test_duplicate_order_or_unpaid_class(self):
        self.lines.insert(2, self.lines[1])
        with self.assertRaisesRegex(ValueError, "unexpected purchase"):
            self.read()
        self.lines.pop(2)
        self.lines[6] = self.lines[6].replace("level=2", "level=1")
        with self.assertRaisesRegex(ValueError, "unpaid class"):
            self.read()


if __name__ == "__main__":
    unittest.main()
