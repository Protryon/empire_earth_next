"""Offline checks for the development decision exporter."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from classic_epochs import milestones
from classic_review import CHOICES, decisive_winner, paired_scores, review, snapshot


class ReviewTests(unittest.TestCase):
    def setUp(self):
        self.state = snapshot(
            "debugstring EE-AI 1200062 p2 next next.print classic_lua t=1200 e=0 cit=35/180 pop=38/400 "
            "gat=2/10/3/4/5/11 want=17/7/2/1/9 stock=26/25/70/90/46 centres=21 "
            "need=12834/3660/840/1670/5814 adv=true | f=26 w=25 s=70 g=90 i=46"
        )

    def test_current_information_only(self):
        self.assertEqual(set(self.state), {"seconds", "epoch", "citizens", "advancing", "idle", "gatherers", "stock"})
        self.assertEqual(self.state["idle"], 2)
        self.assertEqual(self.state["gatherers"]["iron"], 11)
        self.assertEqual(self.state["stock"]["food"], 26)
        self.assertEqual(review(self.state), CHOICES[1])

    def test_allied_human_does_not_count_as_an_opponent(self):
        report = dict(outcome="game-end", winners=[1, 3],
                      players=[dict(index=i, human=i == 1) for i in (1, 2, 3)])
        self.assertEqual(decisive_winner(report), 3)
        with self.assertRaises(ValueError):
            decisive_winner(report | dict(winners=[1]))
        self.assertIsNone(decisive_winner(report | dict(outcome="time-cap")))

    def test_compare_both_seats_once(self):
        first = dict(map="Continental", size="Small", opponent="ageofai", seed=19, seat=2, score=0.25)
        second = first | dict(seat=3, score=0.75)
        old = [first, second]
        new = [second, first | dict(score=0.5)]
        self.assertEqual(list(paired_scores(old, new).values()), [0.125])
        for bad in ([first], [first, first], [first, second | dict(seed=20)]):
            with self.assertRaises(ValueError):
                paired_scores(old, bad)
        with self.assertRaises(ValueError):
            paired_scores([first], [first])

    def test_late_start_and_unfinished_advance(self):
        start, advances = milestones([875, 875, 875, 875, 1800000], [
            (300000, "order", 4), (1700000, "accepted", 4), (2100000, "order", 5)])
        self.assertEqual(start, "Bronze")
        self.assertNotIn("Bronze", advances)
        self.assertEqual(advances["Dark"]["completed"], 1800000)
        self.assertEqual(advances["Middle"]["order"], 2100000)
        self.assertIsNone(advances["Middle"]["accepted"])
        self.assertIsNone(advances["Middle"]["completed"])

    def test_no_copper_does_not_invent_a_bronze_opportunity(self):
        self.assertEqual(milestones([875, 300000], []), ("Prehistoric", {}))

    def test_growth_exceptions(self):
        for change in (dict(seconds=1199), dict(epoch=1), dict(citizens=34), dict(citizens=50),
                       dict(advancing=False), dict(gatherers={"food": 11})):
            self.assertEqual(review(self.state | change), CHOICES[0])


if __name__ == "__main__":
    unittest.main()
