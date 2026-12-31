"""Test training building identities, receipts and censored losses."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import factory_sites as sites

BUILD = "EE-AI 101 p1 next next.cmd build n=2 a=64 b=19 first=2 result=ok"
TRAIN = "EE-AI 201 p1 next next.cmd train n=2 a=4036 first=19 result=ok"
LOSS = "EE-AI 251 p1 cp building.lost unit=b_stable id=19 cls=64 x=7 y=9 built=0"


class SiteTests(unittest.TestCase):
    NOTE = "EE-AI 101 p1 next next.print classic_lua trainer.site id=19 class=b_stable at=7,9 home=8,27 worker=2"
    BACK = "EE-AI 122 p1 next next.print classic_lua builder.recall worker=2 kind=b_stable at=7,9"

    def placements(self, lines, stop=350):
        return list(sites.placements(lines, 1, stop, sites.factories()))

    def test_keep_first_recall_and_paid_count(self):
        row, = self.placements([BUILD, self.NOTE, self.BACK, self.BACK.replace("122", "149"), TRAIN])
        self.assertEqual((row["recall_ms"], row["orders"], row["observed_ms"]), (122, 2, 249))
        self.assertEqual((row["worker"], row["site_x"], row["home_y"]), (2, 7, 27))
        self.assertIsNone(row["built_at_loss"])

    def test_worker_and_site_must_match(self):
        for old, replacement in [("worker=2", "worker=3"), ("7,9", "7,8"), ("stable", "barracks"), ("p1", "p2")]:
            row, = self.placements([BUILD, self.NOTE, self.BACK.replace(old, replacement)])
            self.assertIsNone(row["recall_ms"])
        self.assertEqual(self.placements([BUILD, TRAIN, self.BACK]), [])
        row, = self.placements([BUILD, self.NOTE, self.BACK], 119)
        self.assertIsNone(row["recall_ms"])

    def test_same_builder_reuses_the_tile_after_cancellation(self):
        rows = self.placements([BUILD, self.NOTE, LOSS + " last_owner=2",
                                "EE-AI 251 p1 next next.cmd delete n=1 first=19 result=ok",
                                BUILD.replace("101", "255").replace("b=19", "b=20"),
                                self.NOTE.replace("101", "255").replace("id=19", "id=20"),
                                self.BACK.replace("122", "300")])
        self.assertEqual([(x["canceled"], x["recall_ms"], x["last_owner"]) for x in rows],
                         [(1, None, "2"), (0, 300, None)])

    def test_unmatched_placement(self):
        for lines in [[self.NOTE], [BUILD, self.NOTE, self.NOTE], [BUILD, self.NOTE.replace("101", "111")]]:
            with self.assertRaisesRegex(ValueError, "unmatched placement"):
                self.placements(lines)

    def test_class_id_and_producer_id_have_different_roles(self):
        rows = sites.history([BUILD, BUILD.replace("b=19", "b=20"), BUILD.replace("a=64", "a=45"),
                              TRAIN.replace("ok", "refused"), TRAIN.replace("p1", "p2"),
                              TRAIN.replace("first=19", "first=2"), TRAIN, TRAIN.replace("201", "204"),
                              LOSS.replace("id=19", "id=20"), LOSS.replace("built=0", "built=1")],
                             1, 251, sites.factories())
        self.assertEqual(len(rows), 2)
        a, b = rows
        self.assertEqual((a["id"], a["building"], a["orders"], a["delay_ms"]), (19, "b_stable", 4, 100))
        self.assertEqual((a["x"], a["y"], a["lost_ms"], a["built_at_loss"]), (7, 9, 251, 1))
        self.assertEqual((b["id"], b["orders"], b["delay_ms"], b["built_at_loss"]), (20, 0, None, 0))

    def test_absent_receipts_leave_opening_unknown(self):
        row, = sites.history([BUILD, TRAIN, LOSS], 1, 200, sites.factories())
        self.assertIsNone(row["first_ms"])
        self.assertIsNone(row["lost_ms"])
        self.assertIsNone(row["built_at_loss"])

    def test_reject_inconsistent_events(self):
        for rows in ([BUILD, BUILD], [BUILD, TRAIN, LOSS], [BUILD, LOSS, LOSS],
                     [BUILD, LOSS, TRAIN.replace("201", "301")], [BUILD, LOSS.replace("stable", "temple")]):
            with self.subTest(rows=rows), self.assertRaises(ValueError):
                sites.history(rows, 1, 400, sites.factories())

    def test_reject_mismatched_seats_before_loading_files(self):
        row = dict(seed="123", seat="2", offset="0", order_ms="", sample_ms="321", policy="a")
        with self.assertRaises(ValueError):
            list(sites.study([], [row, row | dict(seat="1", policy="b")]))


if __name__ == "__main__":
    unittest.main()
