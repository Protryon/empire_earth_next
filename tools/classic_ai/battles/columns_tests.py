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
    def test_first_tower_order_per_departure_keeps_even_oversized_and_late_rosters_in_census(self):
        teams = {(4000, 3): {1: b.GUN, 2: b.PIKE, 3: b.BOW},
                 (4001, 4): {1: b.GUN}, (7000, 5): dict(enumerate([b.BASILISK] + [b.PIKE]*37)),
                 (8001, 6): {1: b.SERPENTINE}}
        def event(ms, group, seat=2, task="attack", target=b.TOWER, count=1):
            return (ms, seat, "print", "fort.volley group=...", dict(task=task, type=target,
                    group=str(group), guns="1", escorts=str(count)))
        events = [event(4200, 3, seat=1), event(4201, 3, task="guard"), event(4202, 3, target=b.WALL),
                  event(4203, 3), event(4204, 3, count=2), event(8100, 5), event(8100, 6)]
        rows = list(c.departures(teams, GAME, EPOCHS, b.GUNS))
        census = []
        self.assertEqual(list(c.tower_columns(rows, events, 2, b.GUNS, census)), rows[:1])
        self.assertEqual([(r["group"], r["eligible"]) for r in census], [(3, 1), (5, 0), (6, 0)])
        self.assertEqual([census[0][k] for k in ("volley_ms", "escorts", "ranged", "field_escorts")],
                         [4203, 2, 1, 1])
        for bad in ([event(1000, 3)], [event(4203, 3)]):
            with self.assertRaises(ValueError):
                list(c.tower_columns(rows*2, bad, 2, b.GUNS, []))

    def test_exchange_melee_slots_only(self):
        troops = (b.GUN,)+(b.PIKE,)*8+(b.LANCER, b.SWORD, b.BOW, b.SWORD)
        one_third = (b.GUN,)+(b.PIKE,)*7+(b.BOW, b.LANCER)+(b.BOW,)*3
        half = (b.GUN,)+(b.PIKE,)*5+(b.BOW,)*3+(b.LANCER,)+(b.BOW,)*3
        self.assertEqual(c.rebalance(troops, b.BOW, 3), one_third)
        self.assertEqual(c.rebalance(troops, b.BOW, 2), half)
        # Five melee units at 60 pay for four bowmen at 70. Remove
        # the empty slot without shifting the gun, riders or old bow.
        cheap = c.rebalance(troops, b.BOW, 2, budget=True)
        self.assertEqual(cheap, (b.GUN,)+(b.PIKE,)*5+(b.BOW,)*2+(b.LANCER,)+(b.BOW,)*3)
        self.assertEqual(b.cost(troops)-b.cost(cheap), 20)
        for unchanged in ((b.GUN,)+(b.PIKE,)*9, (b.GUN,)+(b.LANCER,)*12, half):
            self.assertEqual(c.rebalance(unchanged, b.BOW, 2), unchanged)
        rows = [column(troops=force) for force in (troops, one_third, half)]
        self.assertEqual(list(c.candidates(rows)), rows[:1])
        for args in (dict(balance=True, budget=True), dict(support=True, budget=True)):
            with self.assertRaises(ValueError):
                c.schedule(rows[:1], **args)
        for args in (dict(balance=True), dict(budget=True)):
            panel = c.schedule(rows[:1], **args)
            self.assertEqual(len(panel), 12)
            for start in (0, 6):
                group = panel[start:start+6]
                self.assertEqual(tuple(t.label for t in group[::2]), c.REBALANCE)
                self.assertEqual(len({t.footprint for t in group}), 1)
                self.assertEqual(len({t.defense for t in group}), 1)
                self.assertEqual(group[0].attack, troops)
                if args.get("budget"):
                    self.assertTrue(all(b.cost(t.attack) <= b.cost(troops) for t in group))
                else:
                    self.assertTrue(all(len(t.attack) == len(troops) for t in group))

    def test_ranged_support_uses_the_same_ceiling_and_terrain(self):
        for stamp in (1000, 4000, 5000, 6000):
            row = column(stamp)
            engine, pike, _, shot = c.SITES[row["epoch"]][:4]
            budget = 2*b.prices()[engine]
            panel = c.schedule([row], support=True)
            self.assertEqual(len(panel), 4*len(c.SUPPORT))
            for start in (0, 2*len(c.SUPPORT)):
                pairs = panel[start:start+2*len(c.SUPPORT)]
                self.assertEqual([t.seat for t in pairs], [1, 2]*len(c.SUPPORT))
                self.assertEqual(len({t.footprint for t in pairs}), 1)
                self.assertEqual(len({t.defense for t in pairs}), 1)
                extra = {t.label: t.attack[row["size"]:] for t in pairs}
                self.assertEqual(tuple(extra), c.SUPPORT)
                self.assertEqual(extra["actual"], ())
                self.assertEqual(extra["engines"], (engine, engine))
                self.assertEqual(set(extra["shooters"]), {shot})
                self.assertEqual(set(extra["combined"]), {shot, pike})
                self.assertEqual(set(extra["gun_shooters"]), {shot, engine})
                for units in extra.values():
                    self.assertLessEqual(b.cost(units), budget)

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

    def test_breakdowns_always_subtract_matching_controls(self):
        source = [column(troops=(b.GUN, b.BOW)), column(5000, troops=(b.TREBUCHET, b.PIKE))]
        def row(i, name, epoch):
            return dict(column=i, band="0-9", epoch=epoch, walls=9*i, label=name, extra=0, rear_kill=0,
                        cleared=0, towers_down=0, guards_lost=0, guns=1, guns_lost=0, lost=0, military_net=1,
                        total_net=1000*i + (i+1)*int(name=="shooters"), own_damage=0, own_lethal=0)
        stats = {(r["split"], r["band"]): r["mean_delta"]
                 for r in c.support_report(source, [row(i, k, s["epoch"]) for i, s in enumerate(source)
                                                    for k in c.SUPPORT]) if r["label"] == "shooters"}
        self.assertEqual(stats, {("screen", "all"): 1.5, ("screen", "0-9"): 1.5,
                                 ("epoch", 3): 1, ("epoch", 5): 2, ("escort", "melee"): 2,
                                 ("escort", "ranged"): 1, ("walls", 0): 1, ("walls", 9): 2})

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
