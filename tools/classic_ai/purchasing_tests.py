"""Keep the Classic spending boundary reviewable as new tactics arrive."""

from pathlib import Path
import re
import unittest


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


if __name__ == "__main__":
    unittest.main()
