"""Keep the Classic spending boundary reviewable as new tactics arrive."""

from pathlib import Path
import re
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import purchasing_report as report


CLASSIC = Path(__file__).resolve().parents[2] / "data" / "ai" / "classic_lua"
COMMANDS = {
    "train", "cancel", "research", "improve", "build", "wall", "gate",
    "garrison", "garrison_fill", "repair", "delete",
}


def code(module):
    # A few port-history comments still use legacy character encodings.
    source = module.read_bytes().decode("latin-1")
    return re.sub(r"--[^\n]*", "", source)


class PurchasingBoundary(unittest.TestCase):
    def test_only_strategy_calls_the_purchaser(self):
        callers = [
            p.name for p in CLASSIC.glob("*.lua")
            if re.search(r"""require\s*\(?\s*['"]classic_lua\.purchasing['"]""", code(p))
        ]
        self.assertEqual(callers, ["strategy.lua"])
        strategy = code(CLASSIC / "strategy.lua")
        self.assertEqual(len(re.findall(r"\bP\.step\s*\(", strategy)), 1)

    def test_only_purchasing_issues_spending_commands(self):
        for module in CLASSIC.glob("*.lua"):
            with self.subTest(module=module.name):
                source = code(module)
                names = set(re.findall(r"""\bai\s*(?:\.\s*|\[\s*['"])(\w+)""", source))
                expected = COMMANDS if module.name == "purchasing.lua" else set()
                self.assertEqual(names & COMMANDS, expected)
                if module.name != "purchasing.lua":
                    self.assertNotRegex(source, r"\b(?:request_unit|request_building|request_research|"
                                        r"add_costs|remove_costs|can_afford|cancel_units)\s*\(")
                else:
                    self.assertFalse(names & {"attack", "move", "fight", "gather", "stop"})
                # lib.place also has a helper that pays for construction.
                # Classic may ask only for a site.
                self.assertNotIn("lib.place", source.replace('require("lib.place").spot(', ""))


def entry(ms, seat=1, reason="iron=2 wood=1"):
    return (f"debugstring EE-AI {ms} p{seat} next next.print classic_lua purchases "
            f"pending=2/0/1/0 paused=4 worker=1 refused=0 deferred=[{reason}] | f=500 w=0")


class PurchaseSamples(unittest.TestCase):
    def test_commands_are_interval_counts_and_open_orders_are_snapshots(self):
        log = [entry(900), entry(1200, 2), entry(30000), "other line", entry(60000), entry(90000)]
        meta, orders, open_units, reasons = report.summarize(report.samples(log, 1, 1000, 60000))
        self.assertEqual(meta["samples"], 2)
        self.assertEqual(orders["worker"], 2)
        self.assertEqual(open_units["paused"], 8)
        self.assertEqual(open_units["ordinary"] / meta["samples"], 2)
        self.assertEqual(reasons, {"iron": 4, "wood": 2})

    def test_missing_explanation_and_a_reload_do_not_look_like_new_work(self):
        with self.assertRaisesRegex(ValueError, "unexplained"):
            list(report.samples([entry(30000, reason="wood=1")], 1))
        with self.assertRaisesRegex(ValueError, "overlap"):
            report.summarize(report.samples([entry(60000), entry(30000)], 1))

    def test_empty_queue_and_no_reports_are_different(self):
        log = [entry(400, reason="").replace("pending=2/0/1/0", "pending=0/0/0/0")]
        meta, _, _, reasons = report.summarize(report.samples(log, 1))
        self.assertFalse(reasons)
        self.assertEqual(meta["with_orders"], 0)
        with self.assertRaisesRegex(ValueError, "no purchase samples"):
            report.summarize(report.samples(log, 3))


if __name__ == "__main__":
    unittest.main()
