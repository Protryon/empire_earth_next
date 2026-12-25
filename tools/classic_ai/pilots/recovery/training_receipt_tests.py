"""Read successful partial batches the same way across the campaign reports."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_after as after
import training_receipt as receipt


class AcceptedBatch(unittest.TestCase):
    def test_quantity_is_the_paid_count(self):
        for requested in range(1, 6):
            for made in range(1, requested+1):
                self.assertEqual(receipt.accepted(str(made), str(requested)), made)
        for made, requested in ((0, 1), (-1, 1), (2, 1), (1, 6), (1, 0), ("x", 3)):
            with self.assertRaises(ValueError):
                receipt.accepted(made, requested)

    def test_a_single_longsword_and_partial_citizen_training(self):
        def train(ms, tech, paid, asked, status):
            return (f"EE-AI {ms} p2 next next.cmd train n={paid} a={tech} b={asked} ids=74 first=22 "
                    f"result={status} reason=none")
        lines = [train(10, 6016, 1, 2, "ok"), train(11, 1074, 2, 4, "ok"),
                 train(12, 6016, 0, 2, "refused"), train(20, 6016, 2, 2, "ok")]
        counts = after.amounts(lines, 2, 10, 20, {"6016": "inf06_longsword", "1074": "citizen"})
        self.assertEqual((counts["trained_other"], counts["trained_citizens"]), (1, 2))


if __name__ == "__main__":
    unittest.main()
