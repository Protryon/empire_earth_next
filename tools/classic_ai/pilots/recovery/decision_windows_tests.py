import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import decision_windows


class DecisionWindowsTests(unittest.TestCase):
    def test_receipts_and_opposing_losses_in_the_open_closed_interval(self):
        result = decision_windows.impacts([
            "EE-AI 100 p1 - deposit amount=10",
            "EE-AI 101 p1 - deposit amount=18",
            "EE-AI 101 p2 - deposit amount=11",
            "EE-AI 102 p1 next next.death unit=citizen x=8 y=9 killer=2:bow:s",
            "EE-AI 103 p1 next next.death unit=citizen x=-10000 y=-10000 killer=2:bow:s",
            "EE-AI 104 p1 next next.death unit=citizen killer=0:lion:s",
            "EE-AI 105 p2 next next.death unit=citizen killer=1:bow:s",
            "EE-AI 106 p1 - building.lost last_owner=1",
            "EE-AI 107 p1 - building.lost last_owner=2",
            "EE-AI 108 p1 - deposit amount=50",
        ], 1, 100, 107)
        self.assertEqual(result, {"combat": 1, "deposited": 18, "destroyed": 1})

    def test_only_complete_windows(self):
        with tempfile.TemporaryDirectory() as work:
            root = Path(work)
            old, new = root / "before", root / "after"
            for folder, amount in ((old, 8), (new, 10)):
                (folder / "7").mkdir(parents=True)
                (folder / "7/game.log").write_text(f"EE-AI 60050 p2 - deposit amount={amount}\n")
            scores, audit = root / "scores", root / "evidence"
            scores.write_text("seed,seat,policy,last_sample_ms,first_changed_tick_ms\n"
                              "7,2,control,300049,56\n7,2,tower,300049,56\n")
            head = "seed,seat,policy,decision_ms,end_ms,side\n7,2,tower,,300049,from\n"
            audit.write_text(head + "7,2,tower,50,300049,to\n")
            rows = list(decision_windows.pairs(scores, audit, old, new))
            self.assertEqual([(r["side"], r["seconds"], r["deposited"]) for r in rows],
                             [("from", 60, 8), ("to", 60, 10)])
            for changed in ("", "7,2,tower,50,300050,to\n", "8,2,tower,50,300049,to\n",
                            "7,2,wrong,50,300049,to\n", "7,2,tower,50,300049,from\n"):
                audit.write_text(head + changed)
                with self.subTest(changed=changed), self.assertRaises(ValueError):
                    list(decision_windows.pairs(scores, audit, old, new))


if __name__ == "__main__":
    unittest.main()
