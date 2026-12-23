import sys
from pathlib import Path
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import raid_parties


def note(t, body, seat=2):
    return f"EE-AI {t} p{seat} next next.print {body} | f=1 w=0 s=0 g=0 i=0"


def launch(t=10, members="4,5", n=2):
    return [note(t, f"classic_lua party.sent id=9 n={n} phase=2 members={members}"),
            note(t, "classic_lua army.raid sent=3 enemy=1 town=3,4 pool=2")]


def hit(t, source=4, victim=8, seat=2):
    return f"EE-AI {t} p{seat} combat hit source={source} victim={victim} owner={3-seat} x=5 y=8 hp=3"


def fall(t, unit="citizen", match="id=8", seat=1, owner=None):
    verb = "next next.death" if unit in ("boat", "citizen") else "cp unit.death"
    by = owner if owner is not None else 3 - seat
    return f"EE-AI {t} p{seat} {verb} unit={unit} x=5 y=8 killer={by}:s:s doing=gold now=move {match}"


class RaidPartiesTests(unittest.TestCase):
    def test_delivery_history_follows_the_victim_across_raids(self):
        def receipt(t, kind, amount=15, player=1, unit=8):
            return f"EE-AI {t} p{player} - deposit unit={unit} res={kind} amount={amount}"

        for when, changed, expected in (
            (300001, [], (1, 1, 0, 1, 1)),
            (300002, [], (0, 0, 0, 0, 0)),
            (20, [receipt(4, 3)], (1, 0, 0, 0, 0)),
            (20, [receipt(6, 6), receipt(7, 3, amount=0)], (1, 0, 1, 1, 1)),
            (20, [receipt(4, 6, player=2), receipt(5, 6, unit=10)], (1, 1, 0, 1, 1)),
        ):
            events = [receipt(1, 5), *changed, *launch(), hit(when), fall(when).replace("doing=gold", "doing=move")]
            row, = raid_parties.measure(events, 2, None, recent_work=True)
            self.assertEqual(tuple(row[k] for k in raid_parties.RecentWork.fields), expected)
            ordinary, = raid_parties.measure(events, 2, None)
            self.assertEqual((row["gold"], row["iron"], row["citizens"]), (0, 0, 1))
            self.assertEqual(ordinary, {k: v for k, v in row.items() if k not in raid_parties.RecentWork.fields})

    def test_credit_mine_worker_once_and_require_receipts(self):
        events = ["EE-AI 8 p1 - deposit unit=8 res=5 amount=15", *launch(), hit(11), fall(11)]
        row, = raid_parties.measure(events, 2, None, recent_work=True)
        self.assertEqual((row["gold"], row["last_gold"], row["metal_at_work_or_recent"]), (1, 1, 1))
        with self.assertRaisesRegex(ValueError, "no positive opponent deposits"):
            list(raid_parties.measure(events[1:], 2, None, recent_work=True))

    def test_pushes_follow_upgrades_and_ignore_raid_logs(self):
        lines = [
            note(5, "classic_lua push.edge ready=900 top=30 all=90"),
            note(5, "classic_lua push.sent id=6 phase=4 n=1 members=4"),
            note(5, "classic_lua army.push sent=1 enemy=1"),
            note(7, "classic_lua push.swap id=6 old=4 new=19"),
            hit(8), fall(8),
            hit(9, source=19), fall(9),
            note(10, "classic_lua army.push back why=bled"),
            note(12, "classic_lua army.push done back=1 why=home"),
            *launch(t=13), hit(14), fall(14),
            note(17, "classic_lua army.raid done ms=4 sent=3 back=0 why=gone"),
            note(18, "classic_lua push.sent id=7 phase=4 n=1 members=4"),
            note(18, "classic_lua army.push sent=1 enemy=1"),
        ]
        first, second = raid_parties.measure(lines, 2, 29, pushes=True)
        self.assertEqual((first["aim"], first["swaps"], first["hits"], first["citizens"]), ("edge", 1, 1, 1))
        self.assertEqual((first["flee_ms"], first["back"], first["why"]), (5, 1, "home"))
        self.assertEqual((second["aim"], second["why"], second["duration_ms"]), ("ordinary", "cutoff", 11))
        raid, = self.inspect(lines)
        self.assertEqual((raid["at_ms"], raid["citizens"]), (13, 1))

    def inspect(self, lines, end=60):
        return list(raid_parties.measure(lines, 2, end))

    def test_launch_members_and_exact_time_credit(self):
        lines = [note(9, "classic_lua army.raid sent=2 enemy=1"),
                 note(10, "classic_lua party.aim id=9 target=2,6 reason=gold")]
        a, b = launch(members="4")
        lines += [a, a.replace("members=4", "members=5"), b,
                  hit(11), hit(11, 3), fall(11),  # another group got the final hit
                  hit(12, 4, 7), fall(13, match="id=7"),  # wrong time
                  hit(14), fall(14, owner=0),  # wildlife
                  hit(15), fall(15, match="id=9"), fall(15), fall(15),
                  hit(16, 5), fall(16, "boat"),
                  note(17, "group flee id=9", seat=1), note(17, "group flee id=8"),
                  note(18, "group flee id=9"), note(19, "group flee id=9"),
                  note(20, "classic_lua army.raid done ms=10 sent=3 back=1 why=fled"),
                  hit(21), fall(21)]
        row, = self.inspect(lines)
        self.assertEqual((row["aim"], row["members"], row["sent"]), ("gold", 2, 3))
        self.assertEqual((row["first_ms"], row["flee_ms"], row["duration_ms"]), (1, 8, 10))
        self.assertEqual((row["citizens"], row["gold"], row["boats"]), (1, 1, 1))
        self.assertEqual((row["why"], row["back"], row["hits"]), ("fled", 1, 5))

    def test_retired_ids_and_exact_soldier_ids(self):
        soldier = "inf02_spearman"
        lines = launch() + [note(20, "classic_lua party.swap id=9 old=4 new=6"),
                            hit(21), fall(21),
                            hit(22, 6), hit(22, 6, 9), fall(22, soldier, "id=8 last=6"),
                            fall(22, soldier, "id=9 last=5"),
                            hit(23, 8, 5, 1), fall(23, soldier, "id=5 last=8", 2),
                            note(24, "group gone id=9 task=raid lost=2"),
                            hit(25, 6), fall(25)]
        row, = self.inspect(lines)
        self.assertEqual((row["swaps"], row["citizens"], row["killed"], row["lost"]), (1, 0, 1, 1))
        self.assertEqual((row["why"], row["by_tile"], row["incoming"]), ("gone", 0, 1))
        self.assertEqual(row["killed_value"], row["lost_value"])
        self.assertGreater(row["lost_value"], 0)

    def test_only_unique_legacy_tile_and_no_building_credit_for_a_stale_attacker(self):
        soldier = "inf02_spearman"
        lost = "p1 cp building.lost unit=b_settlement id=9 last=5 last_owner=2 built=1"
        lines = launch() + [hit(11), hit(11, 5, 9), fall(11, soldier, ""),
                            hit(12), fall(12, soldier, ""),
                            f"EE-AI 14 {lost}", hit(15, 5, 9), f"EE-AI 15 {lost}",
                            hit(16, 5, 9), f"EE-AI 16 {lost[:-1]}0", hit(17), fall(17)]
        row, = self.inspect(lines, 16)
        self.assertEqual((row["killed"], row["by_tile"], row["citizens"]), (1, 1, 0))
        self.assertEqual((row["buildings"], row["foundations"]), (1, 1))
        self.assertEqual((row["duration_ms"], row["why"], row["back"]), (6, "cutoff", ""))

    def test_incomplete_or_overlapping_rosters_fail(self):
        for lines in [launch(members="4"), launch(members="4,4"),
                      launch() + launch(20), launch()[:1]]:
            with self.assertRaises(ValueError):
                self.inspect(lines)
        self.assertFalse(self.inspect([launch()[1], hit(12), fall(12)]))

    def test_sample_matching_uses_escape_and_last_observed_position(self):
        def sample(t, group, x):
            return note(t, f"classic_lua party.look id={group} n=3 at={x},5 target=25,5 age=100"
                        " kind=2 walk=0 workers=0 nearby=3")

        lines = [sample(1, 1, 5), sample(2, 1, 20), note(4, "classic_lua army.raid escape id=1"),
                 sample(10, 2, 25), note(11, "classic_lua army.raid escape id=2", 1),
                 sample(15, 3, 30), note(20, "classic_lua army.raid escape id=3"),
                 sample(500000, 4, 30), note(500001, "classic_lua army.raid escape id=4"),
                 sample(600000, 5, 30)]
        rows = list(raid_parties.sites(lines, 2, 500001))
        self.assertEqual([r["repeat"] for r in rows], [0, 0, 1, 0])
        self.assertEqual([r["escaped"] for r in rows], [1, 0, 1, 1])
        self.assertEqual([rows[0][k] for k in ("samples", "nearby", "at_goal", "water", "unreachable")],
                         [2, 1, 0, 1, 1])


if __name__ == "__main__":
    unittest.main()
