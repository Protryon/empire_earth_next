from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_gather_repeats as repeats


def order(t, verb, target=0, seat=1, result="ok"):
    return (f"EE-AI {t} p{seat} next next.cmd {verb} n=1 a={target} b=9 ids=ab first=1 result={result}"
            " | f=1 w=2 s=3 g=4 i=5")


class GatherAgain(unittest.TestCase):
    def test_first_deposit_and_another_target(self):
        feed = [order(1000, "gather", 42), order(1200, "move", 19, result="failed"),
                "EE-AI 2000 p1 - deposit unit=1 amount=15 res=3 | f=1 w=2 s=3 g=4 i=5",
                order(5000, "stop"), order(5000, "gather", 42), order(6000, "move", seat=2),
                order(17000, "stop"), order(17000, "gather", 42),
                order(19000, "stop"), order(19000, "gather", 48),
                order(22000, "stop"), order(22001, "gather", 48)]
        counts = repeats.summary(feed, 1, 5000, 22001)
        self.assertEqual(counts, dict(released=4, assigned=3, same=2, single=2, no_load=1,
                                      quick=2, again=1, affected=1, at_least_ten=0))
        self.assertEqual(repeats.summary(feed, 1, 5001, 17000)["again"], 0)

    def test_other_command_breaks_the_sequence(self):
        feed = [order(1, "gather", 42), order(10, "stop"), order(10, "move"), order(10, "gather", 42)]
        self.assertFalse(repeats.summary(feed, 1, 1, 10)["same"])
        self.assertFalse(repeats.summary(feed, 1, 11, 10)["released"])

    def test_longer_spacing_and_multiple_workers(self):
        feed = [order(1, "gather", 42)]
        for i in range(1, 11):
            t = i*13_000
            feed.extend([order(t, "stop"), order(t, "gather", 42)])
        counts = repeats.summary(feed, 1, 1, 130000)
        self.assertEqual((counts["quick"], counts["same"], counts["at_least_ten"]), (0, 10, 1))


if __name__ == "__main__":
    unittest.main()
