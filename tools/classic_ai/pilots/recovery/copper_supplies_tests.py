"""Economy summaries must share the score's last report and keep age windows separate."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_supplies as supplies


def sample(t, age=2, workers=15):
    return (f"EE-GAME {t} p1 sample epoch={age} citizens={workers} "
            "gather=10/17/0/5/0 stock=300/20/0/10/20")


def deposit(t):
    return f"EE-AI {t} p1 - deposit res=3 amount=16 t={t}"


class Supplies(unittest.TestCase):
    def test_full_wood_crews_before_and_after_payment(self):
        lines = [sample(1).replace("/17/", "/15/"), sample(2).replace("/17/", "/16/"),
                 "EE-AI 3 p1 next next.cmd research a=3061 result=ok",
                 sample(4).replace("/20/", "/100/"), sample(5), sample(6, 3).replace("/17/", "/13/")]
        _, ages = supplies.measure(lines, 1, 6, crews=True)
        fields = ("crew_samples", "crew_under_100", "crew_after", "crew_after_under_100")
        self.assertEqual([ages[2][k] for k in fields], [3, 2, 2, 1])
        self.assertEqual([ages[3].get(k) for k in fields], [0, 0, 0, 0])
        _, old = supplies.measure(lines, 1, 6)
        self.assertTrue(set(fields).isdisjoint(old[2]))

    def test_spending_intervals_match_within_each_seat(self):
        a = dict(seed="5", seat="1", policy="home", offset="0", sample_ms="60000")
        b = dict(a, policy="mining", offset="1")
        c = dict(a, seat="2")
        left, right = Path("one"), Path("two")
        self.assertEqual(supplies.panel.folder_for(left, a, right), left/"rnghome00"/"5")
        self.assertEqual(supplies.panel.folder_for(left, c, right), right/"rnghome00"/"5")
        with patch.object(supplies.LOG, "path_lines", return_value=[]), \
                patch.object(supplies.matched_spending, "spending") as read:
            read.side_effect = [([1, 31001], {}), ([1, 31001], {}), ([2, 31002], {})]
            self.assertEqual(len(list(supplies.payments(left, [a, b, c], right))), 3)
            read.side_effect = [([1, 31001], {}), ([2, 31002], {})]
            with self.assertRaisesRegex(ValueError, "spending clocks"):
                list(supplies.payments(left, [a, b]))
            read.side_effect = None
            read.return_value = ([1, 31001], {})
            with self.assertRaisesRegex(ValueError, "duplicate"):
                list(supplies.payments(left, [a, a]))
            with self.assertRaisesRegex(ValueError, "spending clocks"):
                list(supplies.payments(left, [a, dict(b, sample_ms="61000")]))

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
        start = "EE-AI 1000 p1 - next.print classic_lua field.loss site=14 sent=3"
        rest = "EE-AI 2000 p1 next next.print classic_lua field.pause site=16 source=14 until_ms=121000"
        stats, _ = supplies.measure([start, rest, sample(3000)], 1, 3000)
        self.assertEqual((stats["alerts"], stats["pauses"], stats["neighboring"]), (1, 1, 1))
        with self.assertRaisesRegex(ValueError, "live warning"):
            supplies.measure([start, rest.replace("2000 ", "121000 "), sample(122000)], 1, 122000)


if __name__ == "__main__":
    unittest.main()
