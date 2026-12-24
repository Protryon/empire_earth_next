"""Only verified checkpoint logging may differ between otherwise identical full games."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_fields as plots


def fields(time, ready, plots, staffed, p=1, unfinished=0):
    return (f"EE-GAME {time} p{p} fields granaries={ready} built={plots} "
            f"unfinished={unfinished} staffed={staffed}")


class Fields(unittest.TestCase):
    def test_counts_keep_unfinished_and_staffed_separate(self):
        data = [fields(1, 1, 0, 0), fields(2, 1, 0, 0, unfinished=5), fields(3, 1, 3, 0),
                fields(4, 1, 5, 4), fields(5, 1, 2, 1)]
        info = plots.activity(data, 1)
        self.assertEqual(1, info["empty_granary_samples"])
        self.assertEqual([info["first_"+k+"_ms"] for k in ("granaries", "unfinished", "built", "staffed")],
                         [1, 2, 3, 4])
        self.assertEqual(info["peak_staffed"], 4)
        self.assertIsNone(plots.activity(data, 2)["first_built_ms"])

    def test_reject_invalid_reports(self):
        for data in ([fields(1, 1, 1, 2)], [fields(2, 1, 2, 1)]*2, ["EE-GAME 2 p1 fields bad"]):
            with self.assertRaises(ValueError):
                plots.activity(data, 1)

    def test_require_two_saves_at_each_verified_checkpoint(self):
        first = "EE-AI 200 p1 next next.save bytes=80 memory=64 hash=100d39aa | f=0"
        second = first.replace("p1", "p2")
        note = "EE-AI 200 p2 next next.print next.save | f=0"
        self.assertEqual(list(plots.gameplay([first, note, second], [200])), [note])
        for lines in ([first], [first]*2, [first, second, second], [first.replace("200", "201"), second]):
            with self.assertRaises(ValueError):
                list(plots.gameplay(lines, [200]))


if __name__ == "__main__":
    unittest.main()
