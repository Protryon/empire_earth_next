from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_sorties as sorties
from raid_parties_tests import fall, hit, launch, note

RECEIPT = "EE-AI 2 p1 - deposit unit=8 res=5 amount=10"


class SortieTests(unittest.TestCase):
    def test_release_is_not_a_return_and_kills_follow_event_order(self):
        rows = [RECEIPT, *launch(), hit(15), fall(15),
                note(15, "group flee id=9 enemy=12 own=5"),
                hit(15, victim=9), fall(15, match="id=9"),
                note(17, "classic_lua army.raid done back=2 why=fled"),
                hit(18, victim=10), fall(18, match="id=10")]
        party, = sorties.parties(rows, 2, 19, False)
        self.assertNotIn("back", party)
        self.assertEqual((party["released_alive"], party["after_citizens"], party["after_metal"]), (2, 1, 1))
        t = sorties.totals([party])
        self.assertEqual((t["before_citizens"], t["before_metal"], t["closed"], t["citizens"]), (1, 1, 1, 2))

    def test_cutoff_and_unobserved_early_party(self):
        rows = [RECEIPT, note(4, "classic_lua army.raid sent=3 enemy=1"),
                hit(6), fall(6), *launch(),
                note(14, "group flee id=9 enemy=14 own=2"),
                note(18, "classic_lua army.raid done back=2 why=fled")]
        t = sorties.totals(list(sorties.parties(rows, 2, 15, False)))
        self.assertEqual((t["parties"], t["contact"], t["withdrawn"], t["cutoff"]), (1, 0, 1, 1))
        self.assertEqual((t["closed"], t["released_alive"]), (0, 0))
        self.assertFalse(any(sorties.totals([]).values()))

    def test_pushes_are_independent(self):
        rows = [RECEIPT, *launch(),
                note(12, "classic_lua push.sent id=2 phase=3 n=1 members=7"),
                note(12, "classic_lua army.push sent=1 enemy=1"),
                hit(15, source=7), fall(15),
                note(17, "classic_lua army.push done back=1 why=home")]
        push, = sorties.parties(rows, 2, 20, True)
        raid, = sorties.parties(rows, 2, 20, False)
        self.assertEqual((push["citizens"], raid["citizens"], push["after_metal"]), (1, 0, 0))
        self.assertEqual(sorties.totals([push])["before_metal"], 0)


if __name__ == "__main__":
    unittest.main()
