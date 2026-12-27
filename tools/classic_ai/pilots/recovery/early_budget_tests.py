"""Check successful queue entries, later upgrades and matched spending totals."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import early_budget as budget


class SpendingTests(unittest.TestCase):
    def test_prices_at_death_and_accepted_units_only(self):
        log = [
            "EE-AI 1 p1 next next.cmd train n=2 a=43 b=4 first=18 result=ok reason=none",
            "EE-AI 2 p1 next next.cmd train n=0 a=43 b=1 first=18 result=failed reason=busy",
            "EE-AI 3 p1 cp unit.death unit=pathpoint",
            "EE-AI 4 p2 cp unit.death unit=enemy",
            "EE-AI 5 p1 cp unit.death unit=upgraded",
            "EE-AI 6 p1 next next.death unit=citizen",
            "EE-AI 7 p1 cp unit.death unit=upgraded",
        ]
        p = {"upgraded": 75, "citizen": 50}
        paid, dead, value = budget.composition(log, 1, 6, {43: "original"}, p)
        self.assertEqual(paid, {"original": 2})
        self.assertEqual(dead, {"upgraded": 1, "citizen": 1})
        self.assertEqual(value, 75)
        with self.assertRaises(ValueError):
            budget.composition([log[0].replace("n=2", "n=5")], 1, 6, {43: "original"}, p)
        with self.assertRaises(ValueError):
            budget.composition([log[0].replace("n=2 ", "")], 1, 6, {43: "original"}, p)

    def test_match_the_spending_clock_and_all_five_resources(self):
        score = dict(seed="2", seat="1", policy="base", sample_ms="500", result="cap", workers="1",
                     army="0", lost_army="0", military_cost="0", land_combat_deaths="0",
                     military_exchange="0", relative_exchange_less_stored_wood="0",
                     net_less_stored_wood="0", net_without_wood="0", paid_through_ms="200")
        paid = {r: n for n, r in enumerate(budget.ledger.RESOURCES)}
        score.update({"paid_" + r: str(n) for r, n in paid.items()})
        other = dict(score, policy="new")
        with patch.object(budget.ledger.game_log, "path_lines", return_value=[]), \
                patch.object(budget.ledger, "spending", return_value=([100, 200], paid)) as measure:
            data = budget.compare(Path("runs"), score, other)
            self.assertEqual([r["policy"] for r in data], ["base", "new"])
            for change in (dict(paid_gold="10"), dict(paid_through_ms="300")):
                with self.assertRaises(ValueError):
                    budget.compare(Path("runs"), score, other | change)
            measure.side_effect = [([100, 200], paid), ([101, 200], paid)]
            with self.assertRaises(ValueError):
                budget.compare(Path("runs"), score, other)


if __name__ == "__main__":
    unittest.main()
