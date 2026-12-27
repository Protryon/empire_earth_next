from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import center_forecast as forecast
from arrivals_tests import receipt


def marker(ms, delay=0, sites="1:1/2:0", count=1):
    return (f"EE-AI {ms} p1 next next.print classic_lua labor.outlook "
            f"check=1 count={count} after={delay} sites={sites} | f=230")


class ForecastTests(unittest.TestCase):
    def test_compare_both_exits_in_original_order(self):
        rows = [receipt(2000, 1), marker(2000), marker(2000).replace("p1", "p2"),
                marker(28390, 26, "1:2/2:1"), marker(62001, 60, "1:4/2:0")]
        a, b = forecast.readings(rows, 1, 62001)
        self.assertEqual((a["building"], a["selected"], a["signal"], a["signal26"], a["signal60"]),
                         (1, 1, 1, 2, 4))
        self.assertEqual((b["building"], b["selected"], b["signal"], b["ms26"], b["ms60"]),
                         (2, 0, 0, 26390, 60001))
        partial = list(forecast.readings(rows, 1, 62000))
        self.assertIsNone(partial[0]["signal60"])
        self.assertIsNone(partial[1]["ms60"])

    def test_confirm_the_paid_batch(self):
        paid = [receipt(2, 1), receipt(2, 2), marker(2, 0, "1:2/2:1/3:0", 2)]
        self.assertEqual([r["selected"] for r in forecast.readings(paid, 1, 2)], [1, 1, 0])
        for wrong in (paid[1:], paid + paid, [receipt(1, 1), marker(2)],
                      [receipt(2, 1), marker(2, 0, "1:1/1:2")], [receipt(2, 1), marker(2, 0, "1:4/2:0")]):
            with self.assertRaises(ValueError):
                list(forecast.readings(wrong, 1, 2))

    def test_revisits_require_the_same_sites_and_elapsed_time(self):
        for tail in ([marker(26000, 26)], [marker(60001, 60)], [marker(26001, 26, "1:0/3:1")],
                     [marker(26001, 26), marker(27001, 26)]):
            with self.assertRaises(ValueError):
                list(forecast.readings([receipt(1, 1), marker(1)]+tail, 1, 62000))

    def test_unambiguous_injection(self):
        src = (Path(__file__).resolve().parents[4] / "data/ai/classic_lua/purchasing.lua").read_text()
        observed = forecast.observe(src).decode()
        self.assertEqual(observed.count("classic_lua labor.outlook"), 1)
        with self.assertRaises(ValueError):
            forecast.observe(observed)
        with self.assertRaises(ValueError):
            forecast.observe(src+src)

    def test_tie_breaks_use_current_signals_in_reverse_selection_order(self):
        rows = [receipt(2, 1), receipt(2, 2), marker(2, 0, "1:3/2:2/3:1/4:0", 2),
                marker(26330, 26, "1:0/2:1/3:3/4:4", 2)]
        choices = list(forecast.switches(dict(seed=42, seat=1, policy="home") | item
                                        for item in forecast.readings(rows, 1, 26330)))
        self.assertEqual([(x["trial"], x["from_building"], x["to_building"]) for x in choices],
                         [("visible", 2, 3), ("visible", 1, 4), ("either", 2, 4), ("recent", 1, 4)])
        self.assertEqual(choices[0]["to_signal26"], 3)
        self.assertIsNone(choices[0]["to_signal60"])


if __name__ == "__main__":
    unittest.main()
