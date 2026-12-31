"""The retreat and continued push must consume identical draws on first contact."""

from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import press_draw as press


class PressDraw(unittest.TestCase):
    source = 'if weak then\n' + press.CHECK + '\n        end\nend\n'

    def test_only_the_retreat_switch_differs(self):
        for count in (0, 1, 5, 10):
            old = press.variant(self.source, count, True)
            new = press.variant(self.source, count, False)
            self.assertEqual(old.replace("if true or not press", "if false or not press"), new)
            self.assertIn(f"for _ = 1, {count} do", new)
            self.assertIn(f"g.id, {count}, last", new)

    def test_draw_after_the_decision_once(self):
        text = press.variant(self.source, 1, False)
        self.assertLess(text.index("if press and not memory.press_draw"), text.index("memory.press_draw = true"))
        self.assertLess(text.index("memory.press_draw = true"), text.index("ai.random"))
        self.assertLess(text.index("ai.random"), text.index('back = "bled"'))
        self.assertEqual(text.count("ai.random"), 1)

    def test_refuse_unregistered_count(self):
        for offset in (-1, 2, 11):
            with self.assertRaises(ValueError):
                press.variant(self.source, offset, False)

    def test_require_one_clean_hook(self):
        for source in ("", self.source * 2, press.variant(self.source, 0, False), self.source + "memory.press_draw"):
            with self.assertRaises(ValueError):
                press.variant(source, 0, True)


if __name__ == "__main__":
    unittest.main()
