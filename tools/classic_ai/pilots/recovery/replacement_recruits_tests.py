"""Reject altered orders or ambiguous source material when observing replacements."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import replacement_recruits as r


def template():
    return b"".join(hook for hook, _ in r.HOOKS)


class Observer(unittest.TestCase):
    def test_observe_both_receipts_and_live_ids_only_once(self):
        text = r.observe(template())
        self.assertEqual(text.count(b"recruits.paid "), 1)
        self.assertEqual(text.count(b"recruits.seen "), 1)
        for invalid in (text, template()*2, b"", r.HOOKS[0][0]):
            with self.assertRaises(ValueError):
                r.observe(invalid)

    def test_script_and_tick_identity(self):
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            game, observed = root / "base", root / "trial"
            for path in (game, observed):
                path.mkdir()
                (path/"ticks").write_bytes(b"match")
                (path/"game.log").write_bytes(b"")
            text = r.observe(template())
            with patch.object(r, "observation", return_value=(game, "fooBorn", {"units.lua": text})), \
                    patch.object(r.rolls, "template", return_value=(observed, {"units.lua"}, {})), \
                    patch.object(r.rolls, "source", return_value=text) as module:
                def run():
                    return r.inspect(root, 42, 1, "foo", 100, 110, {})

                line = "EE-AI {} p1 next next.print classic_lua recruits.seen class=pike unit={} initial=0 x=3 y=4\n"
                (observed/"game.log").write_text(line.format(99, 6)+line.format(110, 7)+line.format(111, 8))
                self.assertEqual([x["unit"] for x in run()[1]], [7])
                module.return_value = text+b"extra"
                with self.assertRaisesRegex(ValueError, "wrong observer"):
                    run()
                module.return_value = text
                (observed/"ticks").write_bytes(b"changed")
                with self.assertRaisesRegex(ValueError, "changed ticks"):
                    run()
                (observed/"ticks").write_bytes(b"match")
                (observed/"game.log").write_text(line.format(103, 7).replace(" p1 ", " p2 "))
                with self.assertRaisesRegex(ValueError, "changed history"):
                    run()


if __name__ == "__main__":
    unittest.main()
