"""Check extra notices against exact replays and actual tower losses."""
import sys
from pathlib import Path
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_tower_hits as tower


CONTACT = ("EE-AI 170 p2 next next.print classic_lua fort.exposure id=4 tower=8 group=5 task=attack"
           " d2=225 own_d2=-1 type=soldier")
HIT = "EE-AI 164 p1 combat hit source=8 victim=4 owner=2 x=10 y=11 hp=12"
DEAD = "EE-AI 200 p2 cp unit.death unit=soldier id=4 killer=1:b_guard_tower_middle:t last=8"
REPORT = dict(turn="8", served="5", groups="9", ms=163, id="4", tower="8", task="attack", group="5")


class ObserverTests(unittest.TestCase):
    def test_first_hit_is_hidden_and_the_second_reveals_a_tower(self):
        a = dict(src="0", by="-", alive="1", ms=210, hp="80")
        b = dict(a, src="7", by="b_guard_tower_middle", ms=240, hp="30")
        v = tower.damage_notices("7", "8", [200, 225], {("8", 200): [a], ("8", 225): [b]})
        self.assertEqual((v["first_source"], v["first_hp"], v["identified"]), ("hidden", "80", 240))
        dead = tower.damage_notices("7", "8", [225], {("8", 225): [dict(b, alive="0")]})
        self.assertIsNone(dead["identified"])
        alternate = tower.damage_notices("9", "8", [225], {("8", 225): [b]})
        self.assertEqual(alternate["first_source"], "other")

    def test_replay_allows_only_added_observations(self):
        count, hits = tower.trace([HIT, DEAD], [HIT, CONTACT, DEAD], 2)
        self.assertEqual((count, hits[0]["ms"], hits[0]["tower"]), (2, 170, "8"))
        for altered in ([HIT, CONTACT], [HIT, CONTACT, DEAD, DEAD], [CONTACT, DEAD],
                        [HIT, CONTACT.replace("p2", "p1"), DEAD], [HIT, DEAD.replace("id=4", "id=6")]):
            with self.assertRaises(ValueError):
                tower.trace([HIT, DEAD], altered, 2)

    def test_omitted_group_and_later_notice(self):
        got = tower.rotation_details([REPORT, dict(REPORT, ms=170, turn="5")], [170])
        self.assertEqual((got["notices"], got["skipped"], got["decisions"]), (2, 1, 1))
        for invalid in (dict(REPORT, turn="10"), dict(REPORT, served="0"), REPORT):
            with self.assertRaises(ValueError):
                tower.rotation_details([invalid], [163])

    def test_multiple_towers_one_death_and_prior_release(self):
        _, hits = tower.trace([], [CONTACT, CONTACT.replace("tower=8", "tower=9"), CONTACT], 2)
        logs = ["EE-AI 100 p2 next next.print classic_lua party.sent id=3 n=1 phase=4 members=4",
                "EE-AI 100 p2 next next.print classic_lua army.raid sent=1 enemy=1",
                "EE-AI 136 p2 next next.print classic_lua army.raid done ms=36 sent=1 back=1 why=nowhere",
                HIT, DEAD, DEAD.replace("id=4", "id=7")]
        row = dict(ms=140, sample_ms=201, seat=2, all_towers=2)
        a, b, c = tower.classify(logs, hits, row, [REPORT])
        self.assertEqual((a["wave"], a["reason"], a["since_ms"]), ("3", "nowhere", 34))
        self.assertEqual((a["cover"], a["fatal"], a["shots"], a["skipped"]), ("other", 200, 1, 1))
        self.assertEqual((b["tower"], b["fatal"], c["ms"], c["fatal"]), ("9", None, None, 200))
        with self.assertRaises(ValueError):
            list(tower.classify(logs, hits, dict(row, sample_ms=200)))


if __name__ == "__main__":
    unittest.main()
