"""Use real rosters as the control and keep the encounters on matching terrain."""
from pathlib import Path
import sys
import unittest

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import columns as c

b = c.b
GAME = dict(seed=345, seat=2, offset=1, sample_ms=8500)
EPOCHS = [1, 10, 100, 1000, 4000, 5000, 6000, 8000]


def column(ms=2400, troops=(b.GUN, b.PIKE), group=6):
    team = {(ms, group): dict(enumerate(troops))}
    return next(c.records(team, GAME, EPOCHS))


class Columns(unittest.TestCase):
    def test_departure_at_epoch_change_and_matched_window(self):
        teams = {(t, g): {22: b.PIKE, 14: b.GUN} for g, t in enumerate(
            (899, 1000, 3999, 4000, 5000, 6000, 7999, 8000, 8500))}
        teams[1000, 11] = {23: b.SWORD}
        rows = list(c.records(teams, GAME, EPOCHS))
        self.assertEqual([r["epoch"] for r in rows], [3, 3, 4, 5, 6, 6])
        self.assertEqual(rows[0]["troops"], f"{b.PIKE} {b.GUN}")
        self.assertEqual([r["ms"] for r in c.records(teams, dict(GAME, sample_ms=4000), EPOCHS[:5])],
                         [1000, 3999])
        for times in ([], EPOCHS[::-1], [0, 20, 20]):
            with self.assertRaises(ValueError):
                list(c.records(teams, GAME, times))

    def test_list_price_ceiling_for_all_four_epochs(self):
        for stamp in (1000, 4000, 5000, 6000):
            row = column(stamp)
            engine, pike = c.SITES[row["epoch"]][:2]
            games = c.schedule([row])
            self.assertEqual(len(games), 16)
            for k in (0, 1):
                sub = games[8*k:8*k+8]
                self.assertEqual([t.seat for t in sub], [1, 2]*4)
                self.assertEqual(len({t.defense for t in sub}), 1)
                self.assertEqual(len({t.footprint for t in sub}), 1)
                self.assertEqual(sub[0].attack, (b.GUN, b.PIKE))
                self.assertEqual(sum(u in b.WALLS for u in sub[0].defense), k*9)
                self.assertEqual(sub[-1].attack, sub[0].attack + (engine,)*2)
                for t in sub[2:]:
                    spare = b.cost([engine])*2 + b.cost(sub[0].attack) - b.cost(t.attack)
                    self.assertTrue(0 <= spare < b.prices()[pike])

    def test_screen_counts_non_guns_and_repeats_do_not_get_a_second_vote(self):
        source = [column(), column(troops=(b.PIKE,b.GUN)), column(troops=(b.GUN,)*2+(b.PIKE,)*11)]
        games = c.schedule(source)
        def row(t):
            return dict(label=t.label, site="A", start=b.cost(t.attack), outcome="clear",
                        rear_kill=1, towers_down=2, guards_lost=3, guns=1, guns_lost=0, lost=2,
                        military_net=10, total_net=b.cost(t.attack), own_damage=0, own_lethal=0)
        outcomes = list(map(row, games))
        rows = list(c.comparisons(source, games, outcomes))
        self.assertEqual(len(rows), 32)
        self.assertEqual({r["column"] for r in rows}, {0, 2})
        summary = list(c.summarize(rows))
        self.assertEqual([(r["band"], r["cases"], r["better"]) for r in summary[1::4]],
                         [("all", 8, 8), ("0-9", 4, 4), ("10-14", 4, 4)])
        self.assertEqual(summary[3]["median_delta"], 600)
        outcomes[3]["site"] = "B"
        for corrupt in (outcomes, outcomes[:-1]):
            with self.assertRaises(ValueError):
                list(c.comparisons(source, games, corrupt))

    def test_corrupt_rosters_unsupported_ages_and_missing_comparisons(self):
        for row in (dict(column(), guns=0), dict(column(), size=5), dict(column(), troops=b.PIKE),
                    dict(column(), troops=f"{b.GUN} {b.PIKEMAN}")):
            with self.assertRaises(ValueError):
                c.schedule([row])
        for group, seeds in (([], (1, 2)), ([column()], (1, 1)), ([column()], (1,))):
            with self.assertRaises(ValueError):
                c.schedule(group, seeds)

    def test_friendly_fire_subset_follows_the_weapon_table(self):
        rows = [column(), column(troops=(b.GUN, "gun_spear04_stone_thrower")),
                column(5000, troops=(b.TREBUCHET, "gun_spear06_balistae"))]
        self.assertEqual(list(c.select(rows, "ordinary")), rows[:1])
        self.assertEqual(list(c.select(rows, "splash")), rows[1:])
        self.assertEqual(list(c.select(rows, "all")), rows)


if __name__ == "__main__":
    unittest.main()
