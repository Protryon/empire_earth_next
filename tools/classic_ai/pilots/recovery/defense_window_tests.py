from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import defense_window as defense


class DefenseWindow(unittest.TestCase):
    def test_count_people_once_and_respect_contact_and_time(self):
        def order(ms, worker):
            return dict(ms=ms, pulled=1, nearby=4, result="ok", workers=[worker], same_destination=0,
                        redirected=1, turnbacks=[dict(worker=worker)])
        def loss(worker, distance, contact=7):
            return dict(ms=15, worker=worker, doing="move", d=distance, contact_ms=contact,
                        before_contact={"withdrawal": "militia"}, killer="1:gun_spear04_stone_thrower:s")
        data = dict(evacuations=[order(3, 1), order(5, 2), order(6, 2), order(10, 3), order(11, 4)],
                    casualties=[loss(2, 12), loss(3, 10), loss(4, 13), loss(7, 24), loss(8, 25)])
        got = defense.counts(data, 5, {defense.STONE})
        self.assertEqual((got["selections"], got["distinct"], got["turned"]), (4, 3, 3))
        self.assertEqual((got["home"], got["home_militia"], got["home_turned_before_contact"]), (2, 2, 1))
        self.assertEqual((got["middle"], got["middle_field_kills"], got["field_kills"]), (2, 2, 5))

    def test_order_requires_a_complete_roster(self):
        bad = dict(ms=1, result="ok", pulled=2, workers=[4])
        with self.assertRaisesRegex(ValueError, "rosters"):
            defense.counts({"evacuations": [bad]}, 0, set())

    def test_field_weapons_from_game_data(self):
        guns = defense.field_weapons()
        self.assertIn(defense.STONE, guns)
        self.assertIn(defense.BALLISTA, guns)
        self.assertNotIn("gun_siege04_catapult", guns)
        self.assertNotIn("inf02_spearman", guns)

    def test_responses_filter_seats_target_types_and_endpoints(self):
        def respond(ms, seat=2, kind=defense.BALLISTA, target=12):
            return (f"EE-AI {ms} p{seat} next next.print classic_lua siege.respond target={target} "
                    f"type={kind} sent=2 cavalry=0 | f=0 w=0 s=0 g=0 i=0\n")
        lines = [respond(1), respond(2), respond(3, seat=1), respond(4, kind="siege04_ram"),
                 respond(5), respond(6, target=13), respond(7)]
        got = defense.measure(lines, 2, 6, 2, {defense.BALLISTA})
        self.assertEqual((got["field_responses"], got["field_targets"]), (3, 2))


if __name__ == "__main__":
    unittest.main()
