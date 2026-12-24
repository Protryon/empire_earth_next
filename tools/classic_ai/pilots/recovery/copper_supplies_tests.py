"""Economy summaries must share the score's last report and keep age windows separate."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_supplies as supplies


def sample(t, age=2, workers=15):
    return (f"EE-GAME {t} p1 sample epoch={age} citizens={workers} "
            "gather=10/17/0/5/0 stock=300/20/0/10/20")


def deposit(t):
    return f"EE-AI {t} p1 - deposit res=3 amount=16 t={t}"


class Supplies(unittest.TestCase):
    def test_copper_exposure_and_receipt_boundary(self):
        lines = [sample(0, 1), sample(2, workers=14), sample(3), deposit(4), sample(4),
                 deposit(4), "EE-AI 5 p1 next next.cmd research a=3061 result=ok", sample(6, 3)]
        stats, ages = supplies.measure(lines, 1, 4)
        self.assertEqual(stats["wood"], 16)
        self.assertEqual(list(ages), [2])
        self.assertEqual(ages[2]["samples"], 2)
        self.assertEqual(ages[2]["pressure"], 2)
        stats, ages = supplies.measure(lines, 1, 6)
        self.assertEqual(ages[3]["pressure"], 0)
        self.assertEqual(ages[3]["paid_axe"], 1)
        self.assertEqual(stats["wood"], 32)
        self.assertEqual(stats["axe_ms"], 5)

    def test_late_field_and_invalid_coverage(self):
        report = "EE-GAME 3 p1 fields granaries=1 built=4 unfinished=3 staffed=2"
        stats, _ = supplies.measure([sample(1), sample(3), report], 1, 3)
        self.assertEqual((stats["fields_samples"], stats["fields_staffed"]), (1, 2))
        with self.assertRaises(ValueError):
            supplies.measure([sample(3), report.replace("staffed=2", "staffed=5")], 1, 3)
        with self.assertRaises(ValueError):
            supplies.measure([sample(3)], 1, 5)

    def test_an_expired_warning_cannot_protect_another_plot(self):
        start = "EE-AI 1000 p1 next next.print classic_lua field.loss site=14 sent=3"
        rest = "EE-AI 2000 p1 next next.print classic_lua field.pause site=16 source=14 until_ms=121000"
        stats, _ = supplies.measure([start, rest, sample(3000)], 1, 3000)
        self.assertEqual((stats["alerts"], stats["pauses"], stats["neighboring"]), (1, 1, 1))
        with self.assertRaisesRegex(ValueError, "live warning"):
            supplies.measure([start, rest.replace("2000 ", "121000 "), sample(122000)], 1, 122000)


if __name__ == "__main__":
    unittest.main()
