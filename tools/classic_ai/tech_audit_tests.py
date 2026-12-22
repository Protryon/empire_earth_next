"""Regression coverage for Classic technology trace counts."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import tech_audit


class TechAuditTests(unittest.TestCase):
    def test_rejected_storage_commands_are_not_completed_research(self):
        counts = tech_audit.inspect([
            "debugstring EE-AI 500 p2 next next.cmd research n=0 a=1307 b=1 result=refused reason=cannot_afford",
            "debugstring EE-AI 500 p2 next next.cmd research n=1 a=4091 b=1 result=ok reason=none",
            "debugstring EE-AI 500 p3 next next.cmd research n=1 a=3 b=1 result=ok reason=none",
            "debugstring EE-AI 500 p3 next next.print classic_lua army.improve bought=3",
            "debugstring EE-AI 500 p2 next next.cmd garrison n=2 a=107 b=0 result=ok reason=none",
        ], {1307: ("settlement", "9"), 4091: ("metal_working", "0")})
        self.assertEqual(counts, {
            (2, "storage", "settlement", "refused", "cannot_afford"): 1,
            (2, "research", "metal_working", "ok", "none"): 1,
            (3, "epoch", "epoch_3", "ok", "none"): 1,
            (3, "improve", "unit_attributes", "ok", "none"): 3,
            (2, "garrison", "garrison_order", "ok", "none"): 1,
        })


if __name__ == "__main__":
    unittest.main()
