# Getting the guns into the attack

A request for six Catapults could turn into a march with none. We
followed the first affected land attack in each game from its orders
to the factory, the paid training commands, the [living soldiers at
departure](CLASSIC_MUSTER.md) and their next five minutes of fighting.

## An order was not enough

The first experiment changed the mix within an existing attack order.
For a fortified target it asked for roughly one ranged engine per
six soldiers, up to six. It used siege slots first and turned surplus
slots into escorts. The [counter tests](CLASSIC_BATTLE_COUNTERS.md)
informed the preference for Phalanxes. We played both seats on maps
1889–1896 from Prehistoric. Thirteen of the 16 attacks changed.

Across [those departures](results/classic_march_soldiers.csv), both
sides requested 718 slots. The original sent 151 living soldiers
including 48 Phalanxes and no guns. The new mix sent 172 including
94 Phalanxes and **one** of 66 requested guns. We tracked attacks
by member ID and credited kills to the last hitter.

| First five minutes after departure, 13 attacks | Original | New mix |
|---|---:|---:|
| Enemy citizens killed | 39 | 67 |
| Completed buildings destroyed | 9 | 13 |
| Of those, guard towers | 1 | 3 |
| Members killed | 58 | 90 |
| Enemy military value destroyed less own losses | −705 | +475 |

The exchange improved in total but the median change was −60. Across
[all 16 games](results/classic_march_order.csv) the exchange fell by
21,420 at the shared observation times. We kept investigating the
missing guns because the actual attacks rarely tested the intended mix.

## Three obstacles to production

We [sampled the open requests](results/classic_march_checks.csv)
every 30 game seconds and when the waiting phase ended. These are repeated
observations of the same queues, not independent games.

| Requirement, applied in order | [Observations left](results/classic_march_factories.csv) |
|---|---:|
| Technology available and population space | 194 |
| Completed producer | 38 |
| Idle producer | 37 |
| Enough resources on hand | 8 |
| Purchase permitted after reserves | 1 |

Eight first attacks had no producer at **any** check. The
[construction trace](results/classic_march_sites.csv) showed two
different problems before departure. On map 1890 in seat 1, earlier
requests exhausted the site search budget 78 times. The first factory
never started. Seat 2 encountered 200 budget rejections on price
and no interruptions to the site search. On map 1893 in seat 1
there were 196 interrupted searches and 152 that finished without
finding a site.

| Small trial | Pairs | Enemy guard towers destroyed |
|---|---:|---:|
| [Retry an interrupted search first](results/classic_march_priority.csv) | 3 | 1 → 4 |
| [Also resume the centre scan](results/classic_march_scan.csv) | 3 | 1 → 4 |
| [Hold wood back for construction](results/classic_march_wood.csv) | 5 | 12 → 13 |
| [Allow a first gun from stock](results/classic_march_one.csv) | 6 | 10 → 14 |
| [Retry and fit the footprint near town](results/classic_march_crowded.csv) | 4 | 10 → 21 |
| [Same building change alone, original formation](results/classic_march_crowded_only.csv) | 4 | 13 → 8 |
| [Local factory and one gun](results/classic_march_together.csv) | 10 | 20 → 33 |

These panels overlap. With the exception of the original formation
row, each compares against the new mix alone. The extra scan cursor
produced identical games to a retry. A nearby site let all four
factories start by the first departure, but a building still needed
funded orders. The [16-game comparison](results/classic_march_selection.csv)
against the formation change alone raised towers taken from 23 to
48 when the building change and two priority purchases ran together.

## Check the first group again

In [eight selected comparisons](results/classic_march_pair.csv),
the [tracked orders](results/classic_march_paid.csv) sent eight
guns with the first attack in four games, up from zero in eight.
The eight dealt 17,697 damage in five minutes. Four were lost.
Party members killed 23 citizens instead of four and destroyed
11 completed buildings instead of nine. The party's military
exchange fell from +500 to −520. These windows start at each
party's departure. A faster or slower departure changes whom it meets.

## Check the rest of the match

We compared the full package with the unmodified opponent strategy on
[16 maps in both seats](results/classic_march_pressure.csv). The
first eight maps informed the trials. Maps 1897–1904 were new. Each
pair uses the last common sample, capped at 150 minutes. All sums
and medians below use the [same 32 pairs](results/classic_march_maps.csv).

| Measure | Original | Two priority purchases | Mean change per pair | Median | Median per map |
|---|---:|---:|---:|---:|---:|
| Guard towers destroyed | 49 | 98 | +1.53 | +1 | +1.5 |
| Last hit by a tracked gun | 15 | 63 | +1.50 | 0 | +1 |
| Gun damage to towers | 42,123 | 145,740 | +3,238 | +956 | +3,026 |
| Guns lost | 14 | 71 | +1.78 | +2 | +1.25 |
| Workers alive | 3,959 | 3,967 | +0.25 | 0 | +2.75 |
| Army alive | 1,794 | 2,116 | +10.06 | 0 | +7.25 |
| Military exchange | +810 | +6,240 | +170 | +85 | −11 |
| Net lead after losses | −17,718 | +86,988 | +3,272 | 0 | +2,066 |

The net lead is the difference between players in deposits less lost
worker, military and support units at listed replacement prices. For
[raw deposits](results/classic_march_stock_income.csv), the lead
changed from −15,778 to +58,798, mean +2,331 and median zero.

The two sides took 20 and 47 towers respectively on the development
maps and 29 and 51 on the new maps. Averaging the seats first, 13
maps improved, two tied and one declined. The military exchange split
eight maps each way and one map could change the sign of the mean.
Tower kills of our workers rose from 38 to 56 while the cost of
all lost workers fell from 152,550 to 146,850. All 27 paired Bronze
times matched. Both strategies recorded four wins, four losses
and 24 games still in progress at the cap.

We [continued all 48 unfinished games](results/classic_march_endings.csv)
to 300 minutes. All 506,112 ticks and 3,535,216 event records from
the initial runs matched. Both policies finished with 14 wins.
Losses fell from 14 to 12 and timeouts rose from four to six. In
two pairs a loss became a timeout. A win became a timeout once
and the reverse happened once. This tests the two early purchases
before the standing army and cavalry flank changes.

## Two early purchases or four

The [first eight comparisons](results/classic_march_change.csv)
favored four purchases for total towers, 34 to 32, even though guns
did much less damage. The [four-gun trial versus the planner](results/classic_march_four.csv)
and the [direct comparison](results/classic_march_paid_all.csv)
use different shared end times. In the direct 16-pair test the extra
funding cost 63 guns instead of 36, gun damage to towers fell from
79,534 to 34,381, and total towers taken dropped from 47 to 44.
Neither the exchange nor the deposit lead had a consistent
[advantage across maps](results/classic_march_paid_effects.csv).

The [first groups with four purchases](results/classic_march_paid_four.csv)
were more promising. They took 11 guns instead of eight, lost two
instead of four, did 20,043 gun damage instead of 17,697 and improved
their exchange from −520 to +510. They killed five citizens instead
of 23. This is a reason to test support for a specific battery separately
from routinely funding extra replacements.

## The rule in Classic

In a normal land game from Bronze on, a new attack with at least
twelve fighters or engines can set aside roughly a sixth of that
force for guns. It must already want siege, have a gun in hand or
know about a tower, wall or gate belonging to its target. Six is the
limit on the **plan**, not a reason to drop troops already assigned.
A group does not have to wait for six before it can leave. Raids,
defensive orders, naval orders and preset formations keep their rules.

A first Siege Factory can use a safe site within twelve tiles of town
with less clearance if its whole footprint fits. A site search
interrupted by the per-step limit can retry after the Space Dock and
Granary. It still needs ordinary building funds and a builder.

From Bronze through Middle, the first two outstanding guns per age can
compete with the age reserve. Classic requires at least 12 current army
members, 12 workers and room for three units. It checks live prices,
an idle producer, fewer than two guns owned and none training. A
priority order uses no food. Only a successful command consumes one
request and one allowance, with a 40-second pause between payments.
The normal queue and the separate [wall response](CLASSIC_SIEGE_PURCHASE.md)
can still buy additional guns. The [Lua tests](../../tools/classic_ai/siege_purchase_tests.lua)
cover refused and obsolete orders, recovery, population space,
production in progress, age changes and the older wall response.

### Eight more maps

In [16 new comparisons](results/classic_march_current.csv) against
the updated opponent at `45fd6e8d45`, the package took 41 guard towers
instead of 16. Six maps improved, one tied and one declined. Gun
damage to towers rose from 25,842 to 74,104. It lost 54 guns versus
12 and spent 1,600 more in worker replacement value. Enemy worker
losses increased by 13,450. Final military headcount at the common
sample rose by 96 and workers by 20 in total. Median changes were
−2.5 and −1.5, respectively.

| [Deposits](results/classic_march_current_income.csv) | Own change | Enemy change | Median change in own lead |
|---|---:|---:|---:|
| Food | −12,745 | −9,505 | −1,298 |
| Wood | −9,233 | −5,934 | −245 |
| Stone | −2,141 | −3,604 | −405 |
| Gold | +3,272 | −5,988 | +761 |
| Iron | +6,870 | −4,156 | +331 |
| Total | −13,977 | −29,187 | −3,107 |

The [net lead after losses](results/classic_march_current_effects.csv)
rose 2,107 per game on average but fell 2,205 at the median. Map 1910
seat 2 added 54,728 by itself. Omitting that map reverses the average.
Military exchange improved by 203 on average and fell by 90 at the
median. Both versions reached Bronze at the same times. Among the
fifteen pairs reaching Dark the trial was 50 seconds later at the
median. Stronger pressure on towers is the repeatable result. The
economic and age effects vary by map.

Map 1910 seat 2 won at 8,753.891 seconds with the new orders. The
original had not finished at 9,000 seconds. A [longer replay](results/classic_march_current_finish.csv)
matched the first 10,544 simulation checks and 56,914 events, then won
at 12,237.161 seconds. The new orders saved 58 minutes and three seconds
in that match. The other fifteen pairs were still playing on both
sides at the cutoff.

### Check every attack

[All 16 replays](results/classic_march_departures.csv) with extra
type records matched 168,416 simulation checks and 1,122,537 other
events. Of [87 dispatched groups](results/classic_march_departures_groups.csv)
33 carried ranged siege and 30 dealt damage with it. They took 39
Catapults, 14 Trebuchets and two Basilisks. No group took more than
two engines. Guns here are the precise set used by the tower
controller. Ballistae and Stone Throwers are separate classes.

| Ranged siege at departure | Groups | Members | Enemy towers destroyed | Citizens killed | Members lost | Military exchange |
|---|---:|---:|---:|---:|---:|---:|
| 0 | 52 | 684 | 1 | 63 | 460 | −17,600 |
| 1 | 10 | 152 | 4 | 10 | 57 | −2,245 |
| 2 | 21 | 320 | 10 | 54 | 105 | +3,325 |

This table uses the 83 departures with a full five minutes of follow-up.
A unit appearing in successive groups can appear in multiple rows.
The groups differ in size, era, targets and resistance. The table
does not estimate what adding one engine to the same fight would do.

## Follow a playtest

`fort.mix` records a changed plan. `fort.prepaid` follows an accepted
command and gives its running count for the age. `army.march` gives
the members by ID and type in groups of up to six. `army.roster`
still gives IDs, target position and loss count in its original format.
The [reader](../../tools/classic_ai/pilots/recovery/copper_batteries.py)
checks the two rosters agree and follows members for five minutes.
Use the actual opponents so a two-on-one game excludes the ally.

```bash
p=tools/classic_ai/pilots/recovery
python3 -IB "$p"/copper_batteries.py "$out/attacks.csv" --playtest "$log" --seat 3 --opponents 1
```

The reader requires a single game with the new type records. Time
starts at dispatch. The final interval may be shorter when the log
ends. Damage and kills come from named members only. Walks, upgrades,
changes of owner and late projectiles can separate the recorded roster
from a later group. Never add these windows to whole-game losses.

## Reproduce

Use the [profile-guided Classic duel setup](CLASSIC_SIEGE_RELIEF.md#reproduce-the-comparisons).
Use the indicated revision for both seats and the Copper marker with
zero extra draws on the measured seat. Start each game in Prehistoric.
Run for 9,000 game seconds with random civilizations. For each set,
extract the seed, seat and draw count once per pair from its CSV.
`root` holds the banks, and `out` is an empty results directory.

In `rng_fort1` and `rng_fort2` use `51513c052a`. Apply the named patches
from [escort_trials](../../tools/classic_ai/pilots/recovery/escort_trials)
to private copies of the base files under `data/ai` with `patch -p1`.
Keep an unchanged module out of the overlay.

| Trial | Changes on top of the Copper marker |
|---|---|
| `home` | No other files |
| `pikeLine` | `pikeLine` on the army planner |
| `readArm`, `readLine` | `readArm` on the original and on `pikeLine` respectively |
| `readSites`, `readYard` | `pikeLine` and the like-named observer on army or building orders |
| `turnYard` | `pikeLine` and the `turnYard` building retry |
| `scanYard`, `roomYard` | `turnYard` followed by the corresponding building patch |
| `stockRoom` | `turnYard` then `roomYard` on the original strategy |
| `bankWood`, `payOne` | `pikeLine` and the like-named production patch |
| `suiteYard`, `buyPair`, `buyFour` | `roomYard` setup with `payOne`, `buyPair` or `buyFour` on production |
| `readPaid`, `readFour` | `buyPair` or `buyFour` with `readArm` applied last |

For the updated controls (`rng_brass1` and `rng_brass2`) use
`45fd6e8d45`. For `receipt` give the measured seat the three new
files `army.lua`, `build.lua` and `units.lua` from this change.
`battery` is identical except it omits the new loop printing
`army.march` and its batch type read. `home` has neither change.

```bash
p=tools/classic_ai/pilots/recovery
d=docs/Ai/results
mkdir -p "$out"
positions() {
    awk -F, 'NR==1 || NR%2==0 {print $1","$2","$4}' "$d/classic_march_$1.csv" >"$out/$1-input.csv"
}
for name in order pressure paid_all four pair current; do positions "$name"; done
cut -d, -f1-3 "$d/classic_march_sites.csv" >"$out/sites-input.csv"
fort=("$root"/rng_fort{1,2})
fresh=("$root"/rng_brass{1,2})
python3 -IB "$p"/copper_counterfire.py "${fort[@]}" "$out/order-input.csv" "$out/order.csv" \
    --baseline home --trial pikeLine --modules army.lua
python3 -IB "$p"/copper_army_march.py "${fort[@]}" "$out/order.csv" "$out/soldiers.csv"
python3 -IB "$p"/copper_factories.py "${fort[@]}" "$out/soldiers.csv" "$out/factories.csv"
python3 -IB "$p"/copper_factories.py "${fort[@]}" "$out/soldiers.csv" "$out/sites.csv" --yards "$out/sites-input.csv"
python3 -IB "$p"/copper_counterfire.py "${fort[@]}" "$out/pair-input.csv" "$out/pair.csv" \
    --baseline pikeLine --trial buyPair --modules build.lua units.lua
python3 -IB "$p"/copper_factories.py "${fort[@]}" "$out/pair.csv" "$out/paid.csv" --column readPaid
python3 -IB "$p"/copper_counterfire.py "${fort[@]}" "$out/four-input.csv" "$out/four.csv" \
    --baseline pikeLine --trial buyFour --modules build.lua units.lua
python3 -IB "$p"/copper_factories.py "${fort[@]}" "$out/four.csv" "$out/paid_four.csv" --column readFour
python3 -IB "$p"/copper_counterfire.py "${fort[@]}" "$out/pressure-input.csv" "$out/pressure.csv" \
    --baseline home --trial buyPair --modules army.lua build.lua units.lua --effects "$out/maps.csv"
python3 -IB "$p"/copper_counterfire.py "${fort[@]}" "$out/paid_all-input.csv" "$out/paid_all.csv" \
    --baseline buyPair --trial buyFour --modules units.lua --replace-units --effects "$out/paid_effects.csv"
python3 -IB "$p"/copper_counterfire.py "${fresh[@]}" "$out/current-input.csv" "$out/current.csv" \
    --baseline home --trial battery --modules army.lua build.lua units.lua --effects "$out/current_effects.csv"
python3 -IB "$p"/copper_batteries.py "$out/departures.csv" --comparison "$out/current.csv" --banks "${fresh[@]}"
```

Each diagnostic observer reruns the same game. Removing the expected
diagnostic lines must recover the entire original event stream, and the
simulator checks must match. A `fort.prepaid` marker is checked against
the purchased class, time and quantity in the accepted command log.
