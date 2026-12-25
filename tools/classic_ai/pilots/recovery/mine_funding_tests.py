"""The entire game history must repeat before the emergency purchase."""
import sys
from pathlib import Path
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import mine_funding as funding


class Purchase(unittest.TestCase):
    def test_first_change_must_be_an_accepted_defender(self):
        probe = "EE-AI 1028 p2 next next.print classic_lua defense.thin metal=iron"
        paid = "EE-AI 1028 p2 next next.cmd train n=1 a=4023 b=1 result=ok reason=none"
        game = ["step", "hit", "stop"]

        def verify(*logs, ms=1028):
            funding.before_order(iter(game), iter(logs), 2, 800, ms)
        verify("step", "hit", probe, paid)
        for logs in (game, ["step", "other", probe, paid], ["step", "hit", probe],
                     ["step", "hit", probe, paid.replace("ok", "refused")],
                     ["step", "hit", probe, paid.replace("p2", "p1")],
                     ["step", "hit", probe, paid.replace("train", "move")]):
            with self.subTest(logs=logs), self.assertRaises(ValueError):
                verify(*logs)
        for ms in (800, 999, 1901):
            with self.assertRaises(ValueError):
                verify("step", "hit", probe, paid, ms=ms)


if __name__ == "__main__":
    unittest.main()
