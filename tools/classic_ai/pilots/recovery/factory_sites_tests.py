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
