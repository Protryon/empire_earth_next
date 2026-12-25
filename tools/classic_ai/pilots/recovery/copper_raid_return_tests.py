"""Check the exact soldiers exposed after a raid loses its last target."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_raid_return as raid


def ai(ms, item):
    return f"EE-AI {ms} p1 next next.print classic_lua {item}"


def death(ms, who):
    return f"EE-AI {ms} p1 cp unit.death unit=infantry id={who} killer=2:b_guard_tower_a:t last=12"


SENT = [ai(100, "party.sent id=9 n=3 phase=2 members=2,5,7"),
        ai(100, "army.raid sent=4 enemy=2"), ai(150, "party.swap id=9 old=5 new=15")]
RETURN = ai(240, "fort.return group=9 n=3 at=50,48 to=8,42")
MOVE = "EE-AI 240 p1 next next.cmd move n=3 first=2 ids=123 a=40 b=45 result=ok"
RELEASE = ai(250, "army.raid done ms=150 sent=4 back=3 why=nowhere")
MATCH = dict(order_ms="240", tick_ms="246")


class ReturnTests(unittest.TestCase):
    def test_only_the_recalled_members_are_matched_after_release(self):
        prefix = ["EE-AI 2 p2 - deposit unit=13 res=5 amount=10"]+SENT+[
            ai(240, "army.raid done ms=140 sent=4 back=3 why=nowhere")]
        order = MOVE.replace("n=3", "n=2").replace("ids=123", "ids="+raid.fingerprint([2, 15]))
        tag = ai(240, "fort.recall group=9 n=2 at=50,48 to=40,45 members=")
        cmd = [order, tag+"2", tag+"15"]
        a = dict(seed=1, seat=1, offset=0, sample_ms=600, policy="a")
        b = dict(a, policy="b", **MATCH)
        base = prefix+[death(300, 15), death(400, 7)]
        with patch.object(raid.siege, "source", side_effect=(base, prefix+cmd+[death(400, 7)])):
            x, y = raid.compare([a, b], [])
        self.assertEqual((x["lost_60"], x["selected_lost_60"], y["selected_lost_60"]), (2, 1, 0))
        for bad in (cmd[:2], [order, tag+"2,7"], [order, tag+"2", tag.replace("9", "8")+"15"],
                    [order.replace("a=40", "a=41"), tag+"2,15"],
                    [order.replace(raid.fingerprint([2, 15]), raid.fingerprint([2, 5])), tag+"2,5"]):
            with self.subTest(bad=bad), patch.object(raid.siege, "source", side_effect=(base, prefix+bad)):
                with self.assertRaises(ValueError):
                    list(raid.compare([a, b], []))

    def test_count_damage_only_until_each_raider_is_drafted_again(self):
        def kill(t, u):
            return [f"EE-AI {t} p1 combat hit source={u} victim={t} owner=2 hp=13 x=3 y=4",
                    f"EE-AI {t} p2 next next.death id={t} unit=citizen killer=1:soldier:s doing=gold x=3 y=4"]

        log = (kill(140, 5)+kill(210, 2)+[ai(320, "party.sent id=11 n=1 phase=3 members=2")]
               +kill(340, 2)+kill(365, 5)+kill(180160, 5))
        out = raid.interim(log, 1, 190000, 160, {"2", "5"})
        self.assertEqual((out["interim_gold"], out["interim_citizens"], out["interim_hits"]), (2, 2, 2))

    def test_time_limit_allows_other_groups_to_issue_orders_but_requires_matching_members(self):
        prefix = ["EE-AI 2 p2 - deposit unit=13 res=5 amount=10"]+SENT
        base = prefix+[RELEASE.replace("nowhere", "time")]
        alt = prefix+[RETURN.replace("fort.return", "fort.deadline"),
                    "EE-AI 240 p1 next next.cmd attack n=14 first=24 result=ok",
                    MOVE.replace("ids=123", "ids="+raid.fingerprint([2, 15, 7]))]
        a = dict(seed=1, seat=1, offset=0, sample_ms=600, policy="a")
        b = dict(a, policy="b", **MATCH)
        with patch.object(raid.siege, "source", side_effect=(base, alt)):
            x, y = raid.compare([a, b], [])
        self.assertEqual((x["reason"], y["exact"], x["later"]), ("time", 1, 0))
        with patch.object(raid.siege, "source", side_effect=(base, alt[:-1]+[MOVE])):
            with self.assertRaisesRegex(ValueError, "living roster"):
                list(raid.compare([a, b], []))

    def test_substitutions_and_later_drafts(self):
        logs = SENT+[RELEASE, death(300, 5), death(350, 15),
                     ai(400, "party.sent id=10 n=1 phase=2 members=2"),
                     ai(400, "army.raid sent=1 enemy=2"), death(500, 2), death(60250, 7)]
        game = raid.history(logs, 1, 100000)
        party = game.parties[100]
        self.assertEqual(raid.membership(game, party, 120), ["2", "5", "7"])
        self.assertEqual(raid.membership(game, party, 250), ["2", "15", "7"])
        stats = raid.window(game, party, 1, 250, 100000)
        self.assertEqual((stats["lost_60"], stats["before_next_60"], stats["tower_180"]), (2, 1, 3))
        self.assertEqual(stats["observed_ms"], 99750)
        self.assertEqual(game.releases[100], (250, "nowhere", 3))

    def test_refuse_bad_roster_and_missing_move(self):
        with self.assertRaises(ValueError):
            raid.history(SENT+[RELEASE.replace("sent=4", "sent=3")], 1, 500)
        game = raid.history(SENT+[SENT[-1]], 1, 500)
        with self.assertRaises(ValueError):
            raid.membership(game, game.parties[100], 200)
        for altered in ([RETURN], ["other", RETURN, MOVE], [RETURN, MOVE.replace("ok", "denied")]):
            with self.subTest(altered=altered), self.assertRaises(ValueError):
                raid.first(SENT+[RELEASE], SENT+altered, 1, MATCH)
        with self.assertRaises(ValueError):
            raid.first(SENT, SENT+[RETURN, MOVE], 1, dict(MATCH, tick_ms="230"))
        self.assertEqual(raid.first(SENT+[RELEASE], SENT+[RETURN, MOVE], 1, MATCH)["waypoint"], "40,45")


if __name__ == "__main__":
    unittest.main()
