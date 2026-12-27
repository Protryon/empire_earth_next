"""Town attack totals should be reproducible from the actual departures."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import assault_panel


def note(t, body):
    return f"EE-AI {t} p2 next next.print classic_lua {body} | f=1 w=2 s=3 g=4 i=5"


def send():
    return [note(12, "army.push look n=72 send=2 margin=150 pay=321 slow=wood"),
            note(12, "strategy.reinforce raid=4 enemy=1 ready=72 send=2 pay=321"),
            note(12, "push.sent id=6 n=2 phase=4 members=44"),
            note(12, "push.sent id=6 n=2 phase=4 members=45"),
            note(12, "army.push sent=2 enemy=1 own=60 army=10 towers=10 guns=1")]


class AssaultPanel(unittest.TestCase):
    def test_reinforcement_separates_the_raiders_hits_and_the_cutoff(self):
        lines = [*send(), note(14, "push.swap id=6 old=44 new=46"),
                 "EE-AI 16 p2 combat hit source=114 victim=75 owner=1 x=5 y=8 hp=3",
                 "EE-AI 16 p1 next next.death unit=citizen x=5 y=8 killer=2:s:s doing=gold id=75",
                 "EE-AI 18 p2 combat hit source=46 victim=76 owner=1 x=6 y=8 hp=3",
                 "EE-AI 18 p1 next next.death unit=citizen x=6 y=8 killer=2:s:s doing=iron id=76",
                 note(21, "army.push done back=2 why=home")]
        row, = assault_panel.departures(lines, 2, 20)
        self.assertEqual((row["supporting"], row["guns"], row["pay"]), ("4", 1, "321"))
        self.assertEqual((row["iron"], row["gold"], row["citizens"], row["strikers"]), (1, 0, 1, 1))
        self.assertEqual((row["complete"], row["why"]), (0, "cutoff"))
        row, = assault_panel.departures(lines, 2, 21)
        self.assertEqual((row["complete"], row["back"], row["duration_ms"]), (1, 2, 9))

    def test_no_price_from_an_earlier_review_or_unobserved_weapon_count(self):
        lines = [note(11, "army.push look n=50 pay=200 margin=125"), *send()[2:4],
                 note(12, "army.push sent=2 enemy=1"), note(13, "army.push done back=2 why=home")]
        row, = assault_panel.departures(lines, 2, 14)
        self.assertIsNone(row["pay"])
        self.assertIsNone(row["guns"])
        self.assertIsNone(row["supporting"])

    def test_dispatch_recall_is_separate_from_home_arrival(self):
        lines = [*send(), note(14, "dispatch.release id=4 task=raid why=home"),
                 note(15, "dispatch.release id=6 task=push why=stalled"),
                 note(33, "army.push done back=2 why=home")]
        row, = assault_panel.departures(lines, 2, 33)
        self.assertEqual((row["recall"], row["recall_ms"], row["why"]), ("stalled", 15, "home"))
        for bad in (lines + [lines[-2]], [note(5, "dispatch.release id=6 task=push why=home"), *send()]):
            with self.assertRaises(ValueError):
                list(assault_panel.departures(bad, 2, 33))

    def test_mismatched_or_ambiguous_launch_is_an_error(self):
        batch = send()
        for bad in ([batch[0], *batch], batch[:2], batch[-1:],
                    [*batch[:-1], note(12, "army.push sent=2 enemy=2 guns=1")],
                    [*batch[:-1], note(12, "army.push sent=2 enemy=1 guns=3")]):
            with self.assertRaises(ValueError):
                list(assault_panel.departures(bad, 2, 13))


if __name__ == "__main__":
    unittest.main()
