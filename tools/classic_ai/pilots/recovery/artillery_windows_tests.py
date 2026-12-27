"""Only credit accepted artillery and visible evidence of a fortification engagement."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import artillery_windows as report

GUN = "gun_siege04_catapult"
RECEIPT = "next next.cmd train n=1 a=4028 b=1 ids=abcd first=96 result=ok reason=none"
EXTRA = f"next next.print classic_lua gun.extra name={GUN} tech=4028 field=59 have=0 want=2"


def line(ms, body, player=1, gold=19):
    return f"EE-AI {ms} p{player} {body} | f=884 w=230 s=105 g={gold} i=14"


class Orders(unittest.TestCase):
    def test_one_receipt(self):
        lines = [line(5, RECEIPT), line(5, EXTRA), line(7, RECEIPT), line(8, EXTRA, 2)]
        self.assertEqual(report.receipts(lines, 1, 20, {4028: GUN}), ([5, 7], [(5, 4028, 96, 59)]))

    def test_queue_growth_counts_actual_guns(self):
        partial = RECEIPT.replace("b=1", "b=3")
        lines = [line(5, partial), line(8, partial.replace("n=1", "n=2"))]
        self.assertEqual(report.receipts(lines, 1, 20, {4028: GUN}), ([5, 8, 8], []))
        with self.assertRaisesRegex(ValueError, "matching payment"):
            report.receipts([line(5, partial), line(5, EXTRA)], 1, 20, {4028: GUN})

    def test_require_proof(self):
        for lines in ([line(5, EXTRA)], [line(5, RECEIPT), line(6, EXTRA)],
                      [line(5, RECEIPT), line(5, EXTRA, gold=18)],
                      [line(5, RECEIPT), line(5, EXTRA), line(5, EXTRA)],
                      [line(5, RECEIPT.replace("=ok", "=busy")), line(5, EXTRA)],
                      [line(5, RECEIPT), line(5, EXTRA.replace(GUN, "inf04_phalanx"))]):
            with self.subTest(lines=lines), self.assertRaisesRegex(ValueError, "matching payment"):
                report.receipts(lines, 1, 30, {4028: GUN})


class Engagement(unittest.TestCase):
    def test_armed_marches_and_completed_towers(self):
        prefix = "next next.print classic_lua "
        lost = "cp building.lost id=123 unit=b_guard_tower_copper built=1 last_owner=1 last=45"
        hit = "combat hit source=45 victim=123 owner=2 x=5 y=4 hp=99"
        lines = [line(1, hit),
                 line(2, prefix + "army.roster id=55 units=45,46"),
                 line(2, prefix + f"army.march id=55 n=2 at=1 ids=45:{GUN},46:inf04_phalanx"),
                 line(3, hit), line(4, hit.replace("owner=2", "owner=1")),
                 line(5, lost.replace("built=1", "built=0"), 2),
                 line(6, prefix + "fort.volley type=b_guard_tower_copper target=123 gun=45"),
                 line(7, lost.replace("last_owner=1", "last_owner=0"), 2),
                 line(8, lost, 2), line(9, lost.replace("b_guard_tower", "b_house"), 2)]
        fight = report.engagement(lines, 1, 10)
        payment = [1, 10], [(1, 4028, 96, 59)]
        early = report.activity(fight, payment, 1, 6)
        self.assertEqual((early["hits"], early["forts"]), (0, 0), "do not look ahead to identify a target")
        values = report.activity(fight, payment, 1, 10)
        self.assertEqual(values, dict(ordered=1, extra=1, marches=1, armed=1, guns=1, firing=1,
                                      hits=1, struck=1, forts=1, towers=1, gun_kills=1))

    def test_volley_can_identify_a_gun_outside_a_column(self):
        lines = [line(3, "next next.print classic_lua fort.volley type=b_gate_04 target=888 gun=77"),
                 line(4, "combat hit source=77 victim=888 owner=2 x=3 y=4 hp=50"),
                 line(5, "cp building.lost unit=b_gate_04 built=1 id=888 last_owner=1 last=99", 2)]
        result = report.activity(report.engagement(lines, 1, 6), ([], []), 2, 6)
        self.assertEqual([result[k] for k in ("marches", "hits", "forts", "gun_kills", "towers")],
                         [0, 1, 1, 0, 0])


if __name__ == "__main__":
    unittest.main()
