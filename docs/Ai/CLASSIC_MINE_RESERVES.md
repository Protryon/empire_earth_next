# How a surviving miner can stall the defense

A [miner dodging under a tower](CLASSIC_TOWER_DODGE.md) kept
working on iron. That was good for the mine. It also kept Classic
from spending money on defenders at the other end of town. The
[age reserve](CLASSIC_RESERVES.md) could be spent freely with zero
workers on a missing resource. Keeping one worker assigned closed
that option, even with zero recent deliveries.

**Classic now lets one ordinary land soldier at a time draw on
the age reserve in a metal shortage.** This applies from Bronze
when the visible enemy is stronger and there is room below 16
fielded and paid troops. It keeps the miner on the job. The
[purchase rules](#start-in-prehistoric) still protect food for
recovery. An existing order in the building can finish first.
This was the `oreSingle` trial.

## Replay the decision

On seed 1961 in seat one the tower dodge happened at 6,684,620 ms.
Keep the worker, the dodge, the jobs and all orders up to that event.
Allow emergency training beginning at that time. Both new policies
changed their first order 228 ms later. They paid for a soldier.
In the control the age reserve blocked the order.

These are eleven repetitions of that one situation, with zero to
ten extra random draws immediately before the dodge. The
[scorer](../../tools/classic_ai/pilots/recovery/mine_funding.py)
requires the original tick history through the opening, the same
hit, the same random values and a paid order immediately following
the new allowance. Each policy is compared to the original tower
rule at the earlier of the two last samples. The last sample can
differ between comparisons when a game ends early.

| Sum of paired changes | [Allow a batch](results/classic_mine_funding_batch.csv) | [Require free producers](results/classic_mine_funding_idle.csv) |
| --- | ---: | ---: |
| Orders paid in the first minute | +121 | +66 |
| Army at five minutes | +241 | +216 |
| Citizen combat deaths in five minutes | +15 | −12 |
| Citizen combat deaths in 15 minutes | −39 | −88 |
| Military losses in units in 15 minutes | +117 | −48 |
| Workers still alive at 30 minutes | −129 | +3 |
| Citizen combat deaths at the end | −279 | −396 |
| Deposits at the end | −17,170 | −3,867 |
| Military exchange | −12,215 | −6,645 |
| Net lead after losses | −8,170 | +35,371 |
| Median change in net lead | +970 | +3,374 |
| Cases with a better lead | 6 of 11 | 9 of 11 |

The free-producer policy saved citizens in all eleven branches,
with a median of 36 saved. Army strength in headcount rose by a
median of 21 at five minutes. There was a cost. At 15 minutes the
AI had five fewer workers at the median and received 285 fewer
resources. Extra soldiers delayed other purchases.

## Repeat at the first changed purchase

Removing the time condition changes the order of events. On 1961
the opportunity came **132 seconds earlier**. On 1956 there was
no matching tower incident. The actual trigger was a lack of metal
under pressure. Change the random draws immediately before each
purchase, keeping the same earlier orders on both sides. The
[replay tool](../../tools/classic_ai/pilots/recovery/defender_rolls.py)
identifies the first actual order change. It rejects a mismatch
before payment. No times, unit IDs or extra draws enter the game AI.

The [first eight comparisons](results/classic_mine_funding_orders.csv)
use zero, one, five and ten additional draws on each map. Allow one
start at an idle building. In all eight comparisons fewer citizens
died by 15 minutes and by the end. Across them the first five
minutes cost 22 additional lives, all from the difficult start on
1956. Each repeat there lost 11 more citizens in five minutes.
The other four repeats saved 22 in total.

| Across the eight purchase replays | Total change | Median change |
| --- | ---: | ---: |
| Citizen combat deaths in 15 minutes | −238 | −9 |
| Resources credited in 15 minutes | −6,058 | −594.5 |
| Citizen combat deaths at last sample | −451 | −62.5 |
| Surviving land workers | +180 | +27 |
| Actual deposits | +577 | +12 |
| Military exchange | −5,860 | +765 |
| Net lead after losses | +23,849 | +4,535.5 |

The army took a particularly expensive loss on 1961 with five
draws. Military exchange fell by 8,300. Only two independent
situations contributed to this table. The zero-draw lines repeat
the full-game results below. The other draws show the sensitivity
of a specific decision to combat and subsequent play.

## Start in Prehistoric

The change requires the land job planner, Bronze or later, a
stronger visible threat than our own army, and a pending age
reserve that would block this purchase. The advance must be short
of iron or gold with exactly one worker assigned to that resource.
The shortage must exceed three times what came in over the last
60 AI steps. Keep the regular stock and recovery checks, troop
eligibility and prices. Count the field army and paid troops in
production toward a limit of 16. Unstarted requests do not count.
The rule only admits ordinary land soldiers that pass the existing
favorite-unit check. The log event `defense.thin` is an allowance.
Check `next.cmd train` for payment.

[Game results](results/classic_mine_funding_games.csv),
[credited resources](results/classic_mine_funding_work.csv),
[short intervals](results/classic_mine_funding_windows.csv) and
[combat](results/classic_mine_funding_combat.csv) use the same
paired starts. Both players are Classic with random premade
civilizations. Only the tested seat changes. Each 16-game panel
uses both seats on eight maps. Games stop at 150 minutes or an
earlier finish. Compare at the last common sample. Combat windows
start on the first changed order and give the actual stop time.
The economic series uses 30-second samples. Resource credits can
include refunds. Deposits count resources brought home. Military
exchange is enemy military cost lost less ours. The net lead also
includes the deposit difference and worker losses.

| Rule and starts | Orders changed | Own citizen deaths | Workers | Army | Deposits | Military exchange | Net lead |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Batch, original | 2/16 | −159 | +13 | +6 | −1,152 | −2,560 | +6,268 |
| Idle, original | 2/16 | −174 | +63 | +7 | +345 | +1,530 | +13,445 |
| Batch, changed draws at Copper | 2/6 | −39 | +42 | +10 | +897 | −975 | +4,139 |
| Idle, changed draws at Copper | 2/6 | +56 | −12 | −1 | −1,646 | −2,215 | −4,757 |
| Batch, fresh maps | 2/16 | −30 | +70 | +11 | +6,247 | +30 | +8,553 |
| Idle, fresh maps | 2/16 | +24 | +29 | −1 | +4,340 | −1,240 | +1,966 |

The median over all starts in each panel is zero. The six Copper
replays use one, five and ten draws in seat one on 1956 and 1961.
The drop in the idle rule comes largely from 1961 with ten draws.
It lost before the limit while the control was still alive at the
limit. Moving the random draws to Copper changes which crisis
occurs. These are different tests from repeating an order in the
same crisis. Fresh maps are 1963 through 1970. Only 1963 seat two
and 1967 seat one changed.

The original free-producer script (`oreIdle`) checks a whole
request against idle capacity. The one-at-a-time version
(`oreSlot`) reproduced every tick and log byte of those 16 games.
One allowance is possible per single-unit affordability check.
Multiple idle producers can still start training on the same update.

## Do the replacements actually fight?

The [recruit observer](../../tools/classic_ai/pilots/recovery/defense_recruits.py)
replays seven games and verifies the entire log and all ticks after
removing its two extra messages. There are [five paired windows](results/classic_mine_funding_recruits.csv)
and [146 soldier observations](results/classic_mine_funding_soldiers.csv).
A paid unit can finish outside the window and one seen for the first
time may already have been in production. Do not assume a one-to-one
match between purchases and arrivals.

On 1956 the idle policy first paid at 7,864,748 ms. In the next five
minutes seven new soldiers appeared. Two landed a hit. Five died on
the tile where they first appeared and they absorbed **89 hits and
860 HP of damage from 13 enemies**. The control had four such deaths,
78 hits and 660 HP from 11 enemies. Those recruits occupied real
attackers. These traces establish that they took fire. They do not
tell us how much of it would have landed on workers, or for how
long the attackers would have kept firing.

## One empty producer or a longer line?

The six cases in `halfPaid` and `singlePaid` are the four openings
where the reserve changed a normal order and two additional Copper
draws with a changed order. This is a selected set of difficult games.
Allowing a producer with one order already running saved 138 citizens
and increased deposits by 9,689. Allowing a single unit regardless
of the queue saved 228 and increased deposits by 10,584. Both reduced
the military exchange, by 3,550 and 3,375 respectively.

I then repeated the **first changed order** on the [two fresh
maps](results/classic_mine_funding_fresh.csv) and ran all four
situations [without the idle check](results/classic_mine_funding_single.csv).
There are 16 paired replays per rule and only four distinct situations.
The late intervention on 1967 left less than 15 minutes to observe,
so it contributes to the five-minute and end columns only.

| Change against the same original orders | Idle producers | Any producer |
| --- | ---: | ---: |
| Citizen deaths in the next 5 minutes, total | +16 | −30 |
| Army after 5 minutes, total | +34 | +5 |
| Citizen deaths in 15 minutes, 12 available pairs | −271 | −242 |
| Military deaths in those 15 minutes | −57 | −77 |
| Workers after those 15 minutes | +101 | +72 |
| Credits in those 15 minutes | −3,775 | −2,419 |
| Citizen deaths at the end, total | −420 | −362 |
| Workers at the end, total | +327 | +112 |
| Deposits at the end, total | +15,253 | +10,375 |
| Military exchange at the end, total | −6,845 | −12,270 |
| Mean change in net lead | +2,397.4 | +1,579.2 |
| Median change in net lead | +3,004.5 | +290 |

Even the larger change in net lead does not establish a win. The
five games in `moreSlots` and `moreOre` extend the four unshifted
starts and the ten-draw Copper case on 1961 to five hours of game
time. Both sides survived to that limit on 1963. The other four
ended in losses under every rule. Requiring idle producers changed
the time to defeat by +3.25, +25.54, +2.72 and −7.18 minutes on
1956, 1961, 1967 and the ten-draw 1961 respectively.

## What changed with the later AI?

The same purchase rule faced different emergencies after the [tower
dodge](CLASSIC_TOWER_DODGE.md) and the [university
change](CLASSIC_BRONZE_MATERIALS.md). In `slotsReal`, with data at
`f9dfc8d1f2`, one opening in 16 changed, seat one of 1956. It had
five more citizen deaths, 22 more workers, two more troops, 327
fewer deposits by value and a 457 larger lead.

In `slotsLatest` the data is from `5fcd0c5805`. Test 1956, 1961 and
1971 through 1978 in both seats. Only three of 20 openings changed.
The first change on 1971 left **89 seconds**. Its two incomplete
windows in the credit table use the actual last sample. The
[direct order repeats](results/classic_mine_funding_live.csv)
leave both windows blank on that map. Four draw counts on each of
the two earlier decisions give eight complete pairs.

| Over the eight complete pairs | Total change | Mean | Median |
| --- | ---: | ---: | ---: |
| Citizen combat deaths after 5 minutes | −46 | −5.75 | −4.5 |
| Citizen combat deaths after 15 minutes | −73 | −9.125 | −17 |
| Actual army size after 15 minutes | +6 | +0.75 | +1 |
| Military deaths after 15 minutes | +44 | +5.5 | +5.5 |
| Workers after 15 minutes | −5 | −0.625 | −3.5 |
| Credits in 15 minutes | +3,290 | +411.25 | +363 |

Resource credits rose in every repeat on 1956. The earlier win for
the worker economy did not last in the unshifted game. Across the
20 normal starts the totals at the last common sample were 36 more
citizen deaths, 30 fewer workers, one more troop, 896 fewer deposits
by value and a 2,958 smaller lead. The median change for each was
zero. No result changed at the time limit.

### Where did the new citizens go?

The [arrival observer](../../tools/classic_ai/pilots/recovery/crisis_arrivals.py)
matched every tick and the complete log, after removing only its
extra messages. The [six games](results/classic_mine_funding_arrivals.csv)
include [154 soldier observations](results/classic_mine_funding_troops.csv)
and [479 citizen observations](results/classic_mine_funding_workers.csv).
Follow each new ID through the last common sample. A first sighting
can include a unit paid for earlier. An off-map removal does not
count as a combat death. A projectile can still do damage after its
owner dies. Blank orders mean no confirmed individual or group order
was found for that worker.

In 1956 the first extra soldier was a short swordsman. Both games
had just paid for six citizens. At +25,650 ms, six new citizens
appeared together in each game. All were sent to tree 338. They
brought back 180 wood in the ordinary game and 420 with the extra
soldiers. At 15 minutes 13 fewer citizens had died. In the remaining
seven and a half minutes 51 **more** died than in the ordinary game.

| 1956, citizens first seen after minute 15 of this fight | Ordinary | Idle producers |
| --- | ---: | ---: |
| New workers | 55 | 82 |
| Recorded combat deaths | 36 | 82 |
| Workers who delivered anything | 19 | 0 |
| Value delivered | 434 | 0 |

Of the 82, 67 died within 30 seconds of being seen. Median time to
death was 11.37 seconds. Only 45 had a recorded first order, including
33 gatherers. On the military side 15 of 21 new soldiers landed a
hit over the whole follow-up, compared with 12 of 31 in the original.
All the new soldiers died in both games. On 1977 both sides also
lost. In that fight 28 of 91 new citizens delivered something,
against 15 of 96 in the original, worth 799 against 405.

These are different problems. A recruit can buy time in the opening
minutes. A town that has lost its army and its exits can spend all
that time sending the next workers straight into combat.

### Should a busy barracks accept the order?

The 20 normal starts in `singleLatest` changed the same three
games as `slotsLatest`. On 1976 in seat one there were extra price
checks only. The [summary by map](results/classic_mine_funding_effects.csv)
includes both seats and the unchanged games.

| Over 20 starts | Total change | Mean per game | Median per game |
| --- | ---: | ---: | ---: |
| Citizen combat deaths | −33 | −1.65 | 0 |
| Workers | +33 | +1.65 | 0 |
| Army | +17 | +0.85 | 0 |
| Deposits | +1,871 | +93.55 | 0 |
| Military exchange | +145 | +7.25 | 0 |
| Net lead | +4,619 | +230.95 | 0 |

The late trigger on 1971 left little time to help. The town on
1977 still fell. On 1956 Classic gained 5,784 in net lead, more
than the total across all games. Removing that map leaves two fewer
citizen deaths and a loss of 1,165 in net lead across 18 openings.
No result changed. The case for the rule rests on getting defenders
into the fight and limiting early citizen losses.

On the current opening scripts the two rules could make different
purchases just one AI step apart. On 1956 the busy barracks could
take an order at 7,650,314 ms. Waiting for a free producer moved
the first payment to 7,651,340 ms. That gap is **1.026 seconds**.
The [new replays](results/classic_mine_funding_live_single.csv)
use the first changed *order* for this rule. Earlier price checks
on that seat can print `defense.thin` without changing any orders.
Every shifted game must still match its own unshifted game through
those earlier checks.

| One order, any queue | Total change | Median change |
| --- | ---: | ---: |
| Citizen combat deaths in 5 minutes, eight pairs | −71 | −8 |
| Army at 5 minutes | +8 | +1 |
| Citizen combat deaths in 15 minutes | −9 | −5.5 |
| Military deaths in 15 minutes | +59 | +5 |
| Workers at 15 minutes | +21 | +7 |
| Resource credits in 15 minutes | +1,786 | +129 |
| Citizen combat deaths at the end, all 12 pairs | −45 | 0 |
| Workers at the end | +109 | +6 |
| Deposits at the end | +2,253 | −15 |
| Military exchange at the end | −2,245 | +260 |
| Net lead at the end | +1,385 | +245 |

In both generations of openings, accepting a single order on a
busy queue gave the best first five minutes for civilians. Waiting
for free producers saved more citizens over 15 minutes. Either
way a raided town can lose a lot of soldiers. Results in a single
fight can reverse quickly. On 1956 we saved 11, 17, 23 and 17
citizens by minute five across the four draws. By the end those
became 31 saved, 73 lost, 51 lost and 116 saved.

The [arrival replay](results/classic_mine_funding_queued.csv)
traces [196 soldiers](results/classic_mine_funding_queued_troops.csv)
and [473 workers](results/classic_mine_funding_queued_workers.csv).
The first short swordsman in both trials appeared at **7,684,172 ms**
in the ordinary draw on 1956. The difference was the next few
orders. From 7,650,314 to 7,659,548 ms Classic paid for ten
short swordsmen at three barracks, one per step, spending 300 iron.
The idle rule paid for one. The next short swordsman appeared at
7,693,406 ms with the queue and 7,713,926 ms with the idle rule.
One order per check can rebuild a group quickly.

In this replay 41 of 61 new soldiers dealt damage. Over the same
late part of the fight as above, 34 new workers arrived, seven
died and 17 returned 473 resources in all. None died within 30
seconds. On 1977 all 22 late hires died without a return even with
the queue. Replacing troops still leaves the choice of where to
hire workers under attack.

## Replay

Use the [tower test setup](CLASSIC_TOWER_DODGE.md#reproduce)
for the original panels and the PGO executable with SHA-256
beginning `c43b19697b56`. The `lightTower` control is the tower
change applied to `27927bb664` in the tested seat. Its militia
file is identical to the one at `f9dfc8d1f2`. The original opposing
seat runs the scripts in the benchmark checkout. The `home`
control in the later panels already has the tower rule on both sides.

The following example runs the 20 newer starts and the draws at
the first changed purchase. Start in the checkout at `5fcd0c5805`
with absolute paths for the PGO simulator `$sim`, this report's
checkout `$report` and an empty output directory `$out`. Use Low
resources throughout. The zero at Copper sets a marker without
drawing an additional random value.

```bash
set -euo pipefail
p="$report/tools/classic_ai/pilots/recovery"
arc="$out/variants"
arms="$out/arms"
mkdir -p "$arc" "$arms/rnghome00" "$out/seat1" "$out/seat2"
cp data/ai/classic_lua/units.lua "$arc/source.lua"
cp data/ai/classic_lua/militia.lua "$arc/lightTower.lua"
python3 -IB "$p/copper_roll.py" data/ai/classic_lua/main.lua "$arms/rnghome00/main.lua" 0
make_variant() {
    cp "$arc/$1.lua" "$arc/$2.lua"
    patch -s -F0 "$arc/$2.lua" < "$p/escort_trials/$2.patch"
}
make_variant source oreSlot
make_variant source oreStand
make_variant oreStand oreSingle
make_variant oreStand oreIdle
make_variant oreSlot oreHead
stage_units() {
    local name=$1
    mkdir -p "$arms/rng${name}00"
    cp "$arms/rnghome00/main.lua" "$arms/rng${name}00/main.lua"
    cp "$arc/$name.lua" "$arms/rng${name}00/units.lua"
}
stage_units oreSlot
export EE_AI_EXP=deposits,spending
run_reserve_game() {
    local arm=$1 seat=$2 seed=$3
    python3 -IB tools/classic_ai/local_duel.py "$out/seat$seat/$arm/$seed" \
        --candidate "$arms/$arm" --candidate-seat "$seat" --random-civ \
        --exe "$sim" --seed "$seed" --seconds 9000
}
printf 'seed,seat,offset\n' > "$out/starts.csv"
for seed in 1956 1961 {1971..1978}; do
    for seat in 1 2; do
        printf '%s,%s,0\n' "$seed" "$seat" >> "$out/starts.csv"
        run_reserve_game rnghome00 "$seat" "$seed"
        run_reserve_game rngoreSlot00 "$seat" "$seed"
    done
done
banks=("$out/seat1" "$out/seat2")
python3 -IB "$p/copper_counterfire.py" "${banks[@]}" \
    "$out/starts.csv" "$out/paired.csv" --baseline home --trial oreSlot --modules units.lua \
    --effects "$out/effects.csv"
python3 -IB "$p/playtest_economy.py" matched "${banks[@]}" \
    "$out/paired.csv" "$out/work.csv"
python3 -IB "$p/counter_pressure.py" "${banks[@]}" "$out/paired.csv" "$out/combat.csv"
python3 -IB "$p/defender_rolls.py" "$out/paired.csv" "$arc" --baseline home
python3 -IB "$p/crisis_arrivals.py" "$arc" --prepare "$arms"
for seed in 1956 1971 1977; do
    start=$(awk -F, -v s="$seed" '$1==s && $2==1 {print $3; exit}' \
        "$report/docs/Ai/results/classic_mine_funding_live.csv")
    test -n "$start"
    for tag in home oreSlot; do
        run_reserve_game "rng${tag}Hires00" 1 "$seed"
        for draws in 1 5 10; do
            variant="${tag}At${start}N${draws}"
            stage_units "$variant"
            run_reserve_game "rng${variant}00" 1 "$seed"
        done
    done
done
python3 -IB "$p/defender_rolls.py" "$out/paired.csv" "$arc" --baseline home \
    --banks "${banks[@]}" --output "$out/live.csv"
python3 -IB "$p/crisis_arrivals.py" "$arc" --score "$out/arrivals.csv" \
    --games "$out/paired.csv" --banks "${banks[@]}"
```

For the older bench, give every candidate the same `lightTower`
militia overlay. Use the reference panel keys and draw counts in
the games table. The `oreStand` pilot allows a batch, `oreHead`
allows a queue length below two, and `oreSingle` allows one
unit with no queue check. Pass `--trial oreSingle` for the
corresponding purchase branches. Compare the 18,000-second
extensions with their original games using `--longer` and
`--all-caps` on the short runs first.

For the default repeat the example with `oreSingle` in place of
`oreSlot` in the staging, duel and scoring commands, leaving the
`make_variant` calls as written. Add `--trial oreSingle` on
both calls to each of `defender_rolls.py` and `crisis_arrivals.py`.
Read the times from `classic_mine_funding_live_single.csv`. Use a
separate output directory. The four-start checks `batchFour` and
`singleFour` use 1956, 1977, 1971 and 1961 in seat one with
`oreStand` and `oreSingle` respectively. They overlap the
full opening panel.

For the tower incident use the [first hit replay](CLASSIC_TOWER_DODGE.md#reproduce).
Apply `oreStep` to `oreStand` and `idleStep` to `oreIdle`. Run
them with the identical militia draw overlays, then use the
mine funding scorer with the first hit table, scripts, bank,
seed 1961, seat one, output and `--trial oreStep` or
`--trial idleStep`. For the early soldier observer apply
`sightNew`, `sightStand`, `sightStep` and `sightIdle` to
`source`, `oreStand`, `oreStep` and `oreIdle` respectively.
The last observer uses the run name `idleBorn`.
