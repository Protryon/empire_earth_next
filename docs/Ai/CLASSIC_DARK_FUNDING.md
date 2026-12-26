# Why Classic stays in Bronze during a long defense

**Restricting replacements can buy the next age and lose the
town.** Eight Classic towns requested Dark and never paid for it.
Holding both metals once twelve troops were covered got six of them
there. It improved military exchange in all eight games. It also
doubled losses from two to four and left 192 fewer workers alive.
Keep the normal replacement rule.

## Following the money

The 22 [rally controls](results/classic_pursuit_games.csv) give 44
player histories. Both sides are Classic from Prehistoric on the
same map with random civilizations. Each game ran up to 200 minutes.
One player carries a log marker at Copper that draws no random numbers.
The [funding audit](../../tools/classic_ai/pilots/recovery/dark_funding.py)
starts at the first Bronze request for the next epoch. It stops the
clock when research was paid for or the game ended. A request
does not spend anything. An accepted order to research tech 4 does.

For each seat, keep complete spending periods inside that interval
and require matching income reports. Drop the period containing
the request and the one containing payment. Military spending here
is the engine's `soldiers` category. Income counts stock credits.
The [delivery trace](../../crates/ee_sim/src/units/searches/uu_ffi/mod.rs)
is narrower and measures returns from workers.

| [Control towns](results/classic_dark_towns.csv) | Towns | Median wait, game min | Gold spent on troops / income | Iron spent on troops / income |
| --- | ---: | ---: | ---: | ---: |
| Paid within 30 min | 27 | 16.4 | 23,166 / 64,181 (36%) | 17,345 / 58,633 (30%) |
| Paid later | 6 | 38.8 | 19,180 / 29,361 (65%) | 19,995 / 30,639 (65%) |
| Still waiting at end | 8 | 98.3 | 72,490 / 73,224 (99%) | 71,425 / 73,913 (97%) |

Three seats never requested the advance. The 33 that paid took
17.5 minutes at the median. The eight unfinished waits are lower
bounds. Each share divides total spending by total income, including
periods when the town could also draw on savings. These are selected
outcomes. Siege pressure can cause both heavy spending and a slow
advance.

On [2835 and 2839](CLASSIC_SIEGE_PURSUIT.md#where-the-rally-lost-workers)
the delay preceded the first change in the escorts' orders. On
2835 the standing order paid for 338 Phalanxes, 113 riders and
ten Catapults in the complete periods. All military training took
8,580 of 8,709 incoming gold. On 2839 it took 7,140 against 7,111.
The [production pass](../../data/ai/classic_lua/units.lua) checks
income, missing units, idle producers and affordability. By design
it can replace soldiers during a reserve. This is the rule that
keeps a town from [going without defenders](CLASSIC_STANDING_FORCE.md)
while it tries to advance.

The [combined escort and focus runs](results/classic_dark_combined.csv)
on the same maps still had seven unpaid requests. The seven towns
spent 55,150 against 56,114 incoming gold and 56,170 against 57,477
incoming iron. They waited at least 94.6 minutes at the median.
The two runs share much of their history.

## The gap was already there

Compare the ten game minutes **before** each request. The
[mine reader](../../tools/classic_ai/pilots/recovery/dark_mines.py)
uses [Classic's own site reports](../../data/ai/classic_lua/resource.lua),
the [distance samples](../../crates/ee_sim/src/ai/next_trace.rs) and
actual credited loads. The [table](results/classic_dark_mines.csv)
covers both this window and the subsequent wait. Group towns by
whether they eventually paid. Patches with any workers count as
occupied, including workers on their way there. No sites were
omitted from these reports.

| Per sample unless noted | Paid, gold | Waiting, gold | Paid, iron | Waiting, iron |
| --- | ---: | ---: | ---: | ---: |
| Workers assigned | 21.14 | 16.20 | 19.80 | 14.23 |
| Occupied patches | 3.41 | 2.78 | 3.27 | 2.54 |
| Open places at accessible patches | 0.41 | 0.78 | 0.57 | 0.54 |
| Patches flagged for a nearby enemy | 2.55 | 3.45 | 2.15 | 3.15 |
| Reports with a vacant open site | 6 / 646 | 8 / 157 | 18 / 646 | 2 / 157 |
| Metal credited per town in ten minutes | 1,222 | 927 | 1,138 | 818 |
| Deliveries with a garrison bonus | 7% | 21% | 7% | 5% |
| Typical repeat interval, seconds | 149.3 | 149.8 | 149.7 | 149.8 |

The interval is the median of the seat medians between consecutive
deliveries by a worker to the same drop site for the same metal.
It includes mining time, walking, congestion and any interruptions.
The distance check separately found no far gold trips in 2,448
samples and 24 far iron trips in 2,174 samples in the eight towns.
It measures distance to the nearest eligible store. It cannot tell
how long a path through town took.

During the wait the unfinished towns averaged 13.15 on gold and
12.96 on iron against 19.45 and 18.76. Their share of deliveries
getting a bonus was actually higher, at 71% and 63% against 32%
and 30%. Their waits extended far later into the game. Test securing
another patch early and improving deliveries at an occupied patch
separately. The shortage of open jobs limits what assigning more
citizens can achieve.

## What happened when the standing order spent less?

Four selected towns had failed to pay. Try changing the
[standing order](CLASSIC_STANDING_FORCE.md) alone, keeping voluntary
attacks, ordinary training and emergency recruitment intact.
Condition the change on Bronze with a pending advance and a full
reserve. The count includes armed land troops and paid military
production. Below 12, replacements keep priority.

* [Gold](../../tools/classic_ai/pilots/recovery/dark_guardGold.patch)
  skips the order if it spends gold below the reserve.
* [Both metals](../../tools/classic_ai/pilots/recovery/dark_guardBoth.patch)
  also protects iron.
* [Income timing](../../tools/classic_ai/pilots/recovery/dark_guardClock.patch)
  divides each resource gap by its recent income. Skip a purchase
  only if its new gap takes longer than the slowest resource today.
  The comparison uses cross multiplication. If an input already
  missing has zero income, leave the normal rule in charge.
* [Threat override](../../tools/classic_ai/pilots/recovery/dark_guardSafe.patch)
  suspends the timing rule while the town sees a military threat
  inside its claim.

All controls stayed in Bronze, with one loss and three timeouts.
There were no wins. Each comparison stops scoring the position at
its own last shared sample. The worker column counts workers alive at
that sample. Each cost figure is in list-price resources.
Exchange subtracts the cost of the troops we lost from the cost
of enemy troops killed.

| Rule on four maps | Reached Dark | Losses | Workers left | Buildings lost | Change in exchange, mean / median |
| --- | ---: | ---: | ---: | ---: | ---: |
| [Gold](results/classic_dark_guardGold_games.csv) | 2 | 2 | 323 → 169 | 550 → 817 | +7,586 / +7,175 |
| [Both metals](results/classic_dark_guardBoth_games.csv) | 3 | 3 | 328 → 32 | 524 → 994 | +6,766 / +3,733 |
| [Income timing](results/classic_dark_guardClock_games.csv) | 1 | 3 | 369 → 105 | 521 → 847 | +6,868 / +5,495 |
| [Threat override](results/classic_dark_guardSafe_games.csv) | 1 | 2 | 321 → 127 | 574 → 800 | +5,983 / +6,265 |

The [order audit](../../tools/classic_ai/pilots/recovery/copper_standing.py)
matches each logged replacement to an accepted order for that unit.
Start the clock at the first difference. Integrate the armed land
count between matching observations less than 31 seconds apart. A
soldier alive for a minute contributes one troop-minute. A gap in
coverage contributes nothing to either side.

| First 15 minutes | Troop-minutes | Worker deaths | Buildings lost | Exchange |
| --- | ---: | ---: | ---: | ---: |
| [Gold](results/classic_dark_guardGold_response.csv) | 868 → 659 | 76 → 82 | 43 → 31 | −5,725 → −4,735 |
| [Both metals](results/classic_dark_guardBoth_response.csv) | 858 → 584 | 79 → 97 | 42 → 54 | −6,265 → −2,290 |
| [Income timing](results/classic_dark_guardClock_response.csv) | 859 → 711 | 79 → 80 | 42 → 28 | −5,535 → −1,940 |
| [Threat override](results/classic_dark_guardSafe_response.csv) | 812 → 733 | 89 → 82 | 46 → 45 | −6,125 → −4,955 |

Income timing protected buildings early. The threat override also
saved workers early. Neither held the town together over the full
game. The `saving` rows show up to ten minutes before either side
paid. The `5m` and `15m` rows use fixed time since the changed order.

### Why the military result can be misleading

Repeat the two-metal hold on the four other stalled seats. Their
controls matched the original economy samples and tick files
exactly when moving the marker to the other player. Three reached
Dark. Together these four ended with 104 more workers than their
controls. On the original four, the change cost 296 workers.

Across all eight comparisons, the new orders lost 3,437 military
units costing 275,030 against 4,172 costing 335,480. The enemy lost
2,453 costing 207,650 against 2,699 costing 216,230. That saves us
60,450 while reducing enemy losses by 8,580. The average exchange
gain was 6,484 and the median gain was 5,017.5. The town was trading
less and losing fewer soldiers.

Yet the first 15 minutes already cost 72 more workers across eight
towns. Field coverage fell from 1,930 to 1,258 troop-minutes.
Worker combat deaths went from 2,840 to 2,991 by the shared cutoffs
and building losses from 1,425 to 1,819. Own deliveries fell by
9,219 per map on average and 10,010 at the median. Four maps saved
workers' lives and four lost more. Keep both the paid advance and
the better military exchange in the results, alongside the additional
town losses. A detached or dead army cannot delay the next attack.

### Let a larger army cover the saving period

Repeat with [both players using the new siege tactics](CLASSIC_SIEGE_PURSUIT.md).
The [last test](../../tools/classic_ai/pilots/recovery/dark_guardReady.patch)
starts using income timing at **24** fielded and queued troops.
The copied comment in the test patch still says twelve. Suspend
the saving rule when visible threats outweigh the army. Four
positions come from the earlier stalls and two check the effect
on towns that could already pay. Run new controls for all six.
With the new attacks, 2825 already paid for Dark in the control.

In the [first 15 minutes](results/classic_dark_guardReady_response.csv)
field coverage rose from 2,216 to 2,349 troop-minutes and the
exchange deficit narrowed from 8,550 to 3,210. Worker deaths
rose from 177 to 185 and buildings lost fell from 86 to 85.

[Five towns paid for Dark](results/classic_dark_guardReady_games.csv)
against three in the controls. Both versions lost twice and won
none. On 2812 saving avoided a loss and left 60 extra workers.
On 2825 it turned a timeout into a loss. Across all six the worker
count fell from 349 to 215, buildings lost rose from 1,186 to
1,418, and military exchange fell by 4,298 per game on average
and 5,418 at the median. This sample was selected for long waits.
It gives no estimate of how often a random town would benefit.

The next comparison should improve income **before** the deadline.
Measure how often the town upgrade goes to an active mine, how
many credited loads get a bonus and what happens when a patch
comes under attack. Keep a separate count of troops available to
defend it.

## Reproduce

Use a fresh absolute directory `bank` and point `exe` at the
[PGO simulator](CLASSIC_WEAPON_FACTORS.md). Keep the analysis scripts
from the revision introducing this report. Start with the
[full-game work directory](CLASSIC_SIEGE_PURSUIT.md#reproduce-the-full-games)
for `21a3edfc24`. The funding comparison needs all 22 controls and
the 22 combined games. The other four controls move the marker to
the opposite player.

```bash
set -euo pipefail
p=tools/classic_ai/pilots/recovery
tables=docs/Ai/results
funding() {
    local logs=$1 out=$2
    python3 -IB "$p/dark_funding.py" "$logs" "$tables/classic_pursuit_games.csv" --both > "$out/towns.csv"
    python3 -IB "$p/dark_funding.py" "$logs" "$tables/classic_pursuit_combined.csv" \
        --both --policy nearFocus > "$out/combined.csv"
    python3 -IB "$p/dark_mines.py" "$logs" "$out/towns.csv" > "$out/mines.csv"
    for name in towns combined mines; do
        cmp "$out/$name.csv" "$tables/classic_dark_$name.csv"
    done
}
mkdir "$bank/savings"
funding "$bank/games" "$bank/savings"
export EE_AI_EXP=deposits,spending
for seed in 2812 2825 2830 2837; do
    seat=$((2-seed%2))
    duel "$seed" "$seat" home
    for part in economy.csv ticks; do
        cmp "$bank/games1/rnghome00/$seed/$part" "$bank/games2/rnghome00/$seed/$part"
    done
done
make_rule() {
    local rule=$1 arm="$bank/arms/rng${1}00"
    mkdir "$arm"
    cp "$bank/arms/rnghome00/main.lua" "$arm/"
    patch -p1 --fuzz=0 -d "$bank/live/data/ai" -o "$arm/units.lua" < "$p/dark_$rule.patch"
}
game_list() {
    local rule=$1
    echo seed,seat,offset
    if [[ $rule == guardReady ]]; then
        printf '%s\n' 2835,2,0 2839,2,0 2812,2,0 2825,1,0 2831,2,0 2827,2,0
    else
        printf '%s\n' 2835,2,0 2839,2,0 2814,1,0 2838,1,0
        if [[ $rule == guardBoth ]]; then
            printf '%s\n' 2812,2,0 2825,1,0 2830,2,0 2837,1,0
        fi
    fi
}
review() {
    local logs=$1 file=$2 rule=$3
    game_list "$rule" > "$file.csv"
    python3 -IB "$p/copper_counterfire.py" "$logs"{1,2} "$file.csv" "$file-games.csv" \
        --seconds 12000 --baseline home --trial "$rule" --modules units.lua
    python3 -IB "$p/copper_standing.py" "$logs"{1,2} "$file-games.csv" "$file-response.csv" \
        --both --trial "$rule"
    for name in games response; do
        cmp "$file-$name.csv" "$tables/classic_dark_${rule}_$name.csv"
    done
}
run_rule() {
    local rule=$1 seed seat offset
    make_rule "$rule"
    while IFS=, read -r seed seat offset; do
        if [[ $seed == seed ]]; then continue; fi
        if [[ $rule == guardReady ]]; then duel "$seed" "$seat" home; fi
        duel "$seed" "$seat" "$rule"
    done < <(game_list "$rule")
    review "$bank/games" "$bank/savings/$rule" "$rule"
}
for rule in guardGold guardBoth guardClock guardSafe; do run_rule "$rule"; done
```

Use a separate work directory for the test with both players
running the new attacks. Keep `duel` from the linked instructions
and the functions above in the same shell.

```bash
bank="$bank/new-build"
mkdir -p "$bank/live/build" "$bank/arms/rnghome00" "$bank/savings"
git archive e252cb0753 data/ai data/db data/lang tools | tar -xf - -C "$bank/live"
ln -s "$PWD/build/data-root" "$bank/live/build/"
python3 -IB "$p/copper_roll.py" "$bank/live/data/ai/classic_lua/main.lua" "$bank/arms/rnghome00/main.lua" 0
run_rule guardReady
```
