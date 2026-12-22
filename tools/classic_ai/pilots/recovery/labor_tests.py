from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import labor


class Labor(unittest.TestCase):
    def test_receipts_and_refusals(self):
        lines = [
            "EE-AI 1 p1 next next.cmd train n=2 a=1074 result=ok | f=0",
            "EE-AI 2 p2 next next.cmd train n=2 a=1074 result=ok | f=15",
            "EE-AI 2 p1 next next.cmd train n=1 a=1074 result=ok | f=42",
            "EE-AI 2 p1 next next.cmd train n=1 a=1074 result=ok | f=20",
            "EE-AI 2 p1 next next.cmd train n=0 a=4023 result=refused reason=cannot_afford",
            "EE-AI 2 p1 next next.cmd train n=0 a=4038 result=refused reason=cannot_afford",
            "EE-AI 3 p1 next next.cmd train n=0 a=4023 result=refused reason=cannot_afford",
            "EE-AI 3 p1 next next.cmd cancel n=1 a=1074 result=ok",
            "EE-AI 3 p1 next next.print classic_lua labor.trim pending=3 cut=3",
            "EE-AI 4 p1 next next.cmd train n=2 a=1074 result=ok | f=96",
        ]
        data = labor.measure(lines, 1, 2, 3)
        self.assertEqual((data["orders"], data["under_30"], data["cancels"], data["unpaid_trimmed"]), (2, 1, 1, 3))
        self.assertEqual((data["short_steps"], data["short_orders"]), (1, 2))

    def test_deletion_needs_confirmation(self):
        lines = [
            "EE-AI 1 p2 next next.cmd delete n=2 a=0 result=ok",
            "EE-AI 1 p2 next next.print classic_lua army.kill citizens=2 surplus=2",
            "EE-AI 1 p2 cp stats cap=540 pop=301",
            "EE-AI 2 p2 next next.print classic_lua t=1 cit=50/80 gat=5/20/38/5/5/4 want=25/15/6/6/6 stock=5/612/7/8/9",
        ]
        data = labor.measure(lines, 2, 0, None)
        self.assertEqual((data["delete_steps"], data["workers_deleted"], data["room_above_50"]), (1, 2, 1))
        self.assertEqual((data["excess_wood"], data["last_target"]), (1, 80))
        with self.assertRaisesRegex(ValueError, "unmatched worker deletion"):
            labor.measure(lines[1:], 2, 0, None)


if __name__ == "__main__":
    unittest.main()
