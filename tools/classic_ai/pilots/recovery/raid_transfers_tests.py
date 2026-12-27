"""Record offered weapons only if they joined the actual raid."""
import sys
from pathlib import Path
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import raid_transfers as study


def event(t, body):
    return f"EE-AI {t} p2 next next.print classic_lua {body} | f=1"


def launch():
    return [
        event(10, "strategy.transfer gun=4 type=gun_siege04_catapult from=30 role=army task=defend out=17 slot=2"),
        event(10, "strategy.escort n=2 guns=0 want=1 add=1"),
        event(10, "party.sent id=5 phase=3 n=2 members=3"),
        event(10, "party.sent id=5 phase=3 n=2 members=4"),
        event(10, "army.raid sent=2 enemy=1 guns=1"),
    ]


def hit(t, unit):
    return f"EE-AI {t} p2 combat hit source={unit} victim=8 owner=1 x=5 y=8 hp=1"


def tower(t):
    return (f"EE-AI {t} p1 cp building.lost unit=b_guard_tower_2 id=8 built=1 "
            "x=5 y=8 last=12 last_owner=2")


class TransferTests(unittest.TestCase):
    def test_muster_uses_defend_task_while_waiting(self):
        lines = launch()
        lines[0] = lines[0].replace("task=defend", "task=defend phase=wait")
        trip, = study.measure(lines, 2, 100)
        self.assertEqual((trip["from_guard"], trip["from_wait"]), (0, 1))

    def test_follow_gun_and_count_each_shooter_once(self):
        lines = [hit(9, 4), *launch(), hit(11, 3), hit(12, 4),
                 event(13, "party.swap id=5 old=4 new=12"), hit(14, 4), hit(15, 12), tower(15),
                 event(16, "army.raid done back=2 why=time"), hit(16, 12), tower(16)]
        trip, = study.measure(lines, 2, 100)
        self.assertEqual((trip["added"], trip["from_guard"], trip["from_free"]), (1, 1, 0))
        self.assertEqual((trip["hits"], trip["fired"], trip["extra_hits"]), (3, 1, 2))
        self.assertEqual((trip["buildings"], trip["extra_towers"], trip["strikers"]), (1, 1, 2))

    def test_ends_on_disband_or_cutoff_and_ignores_other_groups(self):
        lines = [*launch(), event(11, "dispatch.release id=5 why=home"),
                 event(12, "dispatch.release id=6 why=stall"), event(13, "group gone id=5"),
                 hit(14, 4)]
        group, = study.measure(lines, 2, 15)
        self.assertEqual((group["why"], group["recalled"], group["fired"]), ("gone", "home", 0))
        trip, = study.measure(lines, 2, 10)
        self.assertEqual((trip["why"], trip["recalled"]), ("cutoff", ""))

    def test_cannot_credit_unverified_or_late_transfers(self):
        for i, old, new in ((0, "from=30", "from=-1"), (0, "slot=2", "slot=1"),
                            (0, "out=17", "out=3"), (0, "gun_siege04_catapult", "inf04_phalanx"),
                            (0, "gun=4", "gun=5"), (1, "add=1", "add=0"),
                            (1, " 10 ", " 9 "), (1, "want=1", "want=0"), (4, "guns=1", "guns=0")):
            with self.subTest(new=new):
                lines = launch()
                lines[i] = lines[i].replace(old, new)
                with self.assertRaises(ValueError):
                    list(study.measure(lines, 2, 100))
        for lines in (launch()[1:], launch()[:1], launch()[:1] + launch()[2:]):
            with self.assertRaises(ValueError):
                list(study.measure(lines, 2, 100))

    def test_ordinary_departure_has_no_extra_shots(self):
        trip, = study.measure(launch()[2:] + [hit(12, 4)], 2, 12)
        self.assertEqual((trip["guns"], trip["requested"], trip["hits"], trip["extra_hits"]), (1, False, 1, 0))


if __name__ == "__main__":
    unittest.main()
