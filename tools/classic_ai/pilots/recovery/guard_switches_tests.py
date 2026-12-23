"""Check guard opportunity and attack attribution on small traces."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import guard_switches as guards


class Switches(unittest.TestCase):
    choice = ("EE-AI 111 p2 next next.print classic_lua guard.near id=399 action=attack "
              "reach=100 old=12 was=citizen far=10 now=15 near=2 live=15")
    switch = "EE-AI 111 p2 next next.print classic_lua guard.switch id=399 old=12 enemy=15"
    receipt = "EE-AI 111 p2 next next.cmd attack n=2 first=408 a=15 result=ok"

    def test_original_aim(self):
        r = guards.choices([self.choice, self.choice.replace("live=15", "live=12"),
                            self.choice.replace("live=15", "live=13"), self.choice.replace("attack", "move"),
                            self.choice.replace("p2", "p1")], 2, 150)
        self.assertEqual(r, dict(guards=1, chances=4, same=1, already=1, different=1, other_action=1, civilian=4))
        for item in (self.choice.replace("far=10", "far=9"), self.choice.replace("near=2", "near=3")):
            with self.assertRaises(ValueError):
                guards.choices([item], 2, 150)

    def test_command(self):
        second = self.switch.replace("399", "408")
        r = guards.orders([self.switch, second, self.receipt], 2, 150)
        self.assertEqual(r, (111, {"399": ("12", "15"), "408": ("12", "15")}, 2))
        for batch in ([self.switch], [self.switch, self.switch], [self.switch, self.receipt.replace("15", "12")],
                      [self.switch, second, self.receipt.replace("n=2", "n=1")],
                      [self.switch, self.receipt.replace("ok", "refused")],
                      [self.switch, self.receipt.replace("111", "112")]):
            with self.subTest(batch=batch), self.assertRaises(ValueError):
                guards.orders(batch, 2, 150)

    def test_damage(self):
        line = "EE-AI 115 p2 combat hit source=399 victim=15 owner=1 hp=13"
        death = "EE-AI 130 p2 cp unit.death unit=infantry id=399 killer=1:archer:s"
        combat = [line, line.replace("victim=15", "victim=16"), line.replace("399", "500"),
                  line.replace("owner=1", "owner=2"), line.replace("115", "110"), line.replace("115", "150"),
                  death, death.replace("killer=1:", "killer=-1:")]
        self.assertEqual(guards.hits(combat, 2, 111, 145, {"399": ("12", "15")}),
                         dict(hits=2, damage=26, old_target=0, new_target=1, lost=1))


if __name__ == "__main__":
    unittest.main()
