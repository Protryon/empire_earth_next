"""Check group receipts, upgrade aliases and the observation window."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_tower_orders as watch
from copper_battle_losses_tests import death

ORDER = "EE-AI 5 p1 next next.print classic_lua company.sent source=fight id=8 role=army task=attack " \
        "state=fighting mission=2 at=2,3 size=8 aim=tower "


def command(ids, result="ok", time=5):
    return (f"EE-AI {time} p1 next next.cmd attack n={len(ids)} a=7 b=0 "
            f"ids={watch.fingerprint(ids)} first={ids[0]} result={result} reason=none")


def read(lines):
    return list(watch.observe(lines, 1, 8, 12, {"horse": 90, "priest": 70}))


class TowerOrdersTest(unittest.TestCase):
    def test_bind_multiple_chunks(self):
        data = [ORDER+"start=1 n=3 ids=22,40", ORDER+"start=3 n=3 ids=9",
                command([22, 40, 9]), death(7), death(8), death(9, name="priest"),
                death(10, killer="2:ship:n"), death(12, actor=99), death(13)]
        first, last = read(data)
        self.assertEqual((first["age_ms"], first["role"], first["same_tower"]), (3, "army", 1))
        self.assertEqual((last["age_ms"], last["same_tower"], last["intervening_uncertain"]), (7, 0, 0))

    def test_admitted_single_id_and_refusal(self):
        one = ORDER+"start=1 n=1 ids=72"
        a, b = read([one, command([9]), one, command([72], "refused"), death(9), death(10, victim=72)])
        self.assertEqual(a["sent_ms"], 5)
        self.assertIsNone(b["sent_ms"])

    def test_partial_and_other_module(self):
        one = ORDER+"start=1 n=1 ids=9"
        two = ORDER+"start=1 n=2 ids=22,9"
        a, b = read([one, command([9]), two, command([22, 39]), death(9),
                     command([9], time=10), death(11)])
        self.assertEqual(a["intervening_uncertain"], 1)
        self.assertIsNone(b["sent_ms"])

    def test_request_cannot_claim_later_receipt(self):
        missing = []
        lines = [ORDER+"start=1 n=1 ids=9", command([9], time=6), death(8)]
        row, = watch.observe(lines, 1, 8, 12, {"horse": 90}, missing)
        self.assertIsNone(row["sent_ms"])
        self.assertEqual(missing[0]["ms"], 5)

    def test_reject_bad_receipts(self):
        one = ORDER+"start=1 n=1 ids=9"
        for data in ([one], [one, command([9, 22])],
                     [one, command([9]).replace("ids=", "ids=1")],
                     [one.replace("start=1", "start=2"), command([9])]):
            with self.assertRaises(ValueError):
                read(data)


if __name__ == "__main__":
    unittest.main()
