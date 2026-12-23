# Guard tower range

Classic protects the first three tower sites, then buys range as
soon as it has enough stone. On reaching Copper or minute 30 it
will buy with a single completed tower. The time limit lets even
a player stalled in Stone use the upgrade. The extra tile adds
overlap to the existing line. It does not move new towers farther
from the workers they guard.

## What the purchase does

Classic orders the range improvement through a finished guard tower.
The game applies it to the player's tower class, including towers already
built and towers that promote in later epochs. The script checks the next
level, including anything in the queue, every five game seconds. A refused
or cancelled order remains eligible. A player who has already paid does
not buy a second level. The script uses the usual quote and payment rules.

Look for `classic_lua tower.range` in a playtest log. It gives the
class, tower ID, level and quoted price in food, wood, stone, gold and
iron order. `classic_lua tower.stats` records the observed range in
hundredths of a tile. Compare two readings of the same class. On 581 a
paid order transferred to Copper after 14 seconds. The new Copper
towers had range 400 until the purchase finished and it rose to 500.
A class change alone says little about the improvement. For a human
player, an improvement order now includes `improvement=11 stat=range`.
The earlier game three log identifies the tower but omits the attribute.

The usual price was 175 stone. Seven discounted seats in the first
16-map test got a quote of 149 and a debit of 148. The old simulator
logged the changed stock but missed the payment in `cp spend improve=`.
Commit `b4ad18698c` records the actual debit. In the historical
`2e1867c3c2` runs below, read the debit column in the coverage tables
and allow for the missing payment in the spending totals.

## Why timing and placement matter

All games start in Prehistoric. Only one Classic seat changes, alternating
by seed on random civilizations with Low resources. The High playtest
map uses the player's settings and Byzantine Rome in seat two. Both
seats otherwise use the job-based workforce at `3483d3b760`. Each
comparison ends at the last common 30-second sample of that pair.
A win, loss or time limit is the actual outcome, even if one game
continued past the cutoff. Control totals can change across comparisons
when the candidate ends a game earlier. Deposits count deliveries.
Land losses, fishing boat losses, military losses and destroyed buildings
are separate. A boat count here means fishing boats.

The first rule (`lookout`) buys as soon as the first tower is ready.
On 549, 555, 560 and the High map at 90 minutes, deposits rose from
155,152 to 169,763. Workers rose from 470 to 545 and the field army
from 91 to 164. Three of four reached Bronze in each group. Classic
lost 13 fewer land workers, 22 fewer boats, 78 fewer military units
and 15 more buildings. All four charges balanced after the counter fix.
The replay from 330,663 ms on 560 starts with the purchase in progress.
All 5,946 remaining tick checks matched. The four upgraded games matched
25,336 sampled ticks before and after the accounting change. On 555
the civilization already had a five-tile tower and reached six.
See the [scores](results/classic_range_pilot.csv), [tower observations](results/classic_range_pilot_coverage.csv)
and [spending](results/classic_range_pilot_spend.csv).

On 568–583 at 150 minutes, all 16 paid between 4:45 and 6:10.
The first observed increase followed 60–65 game seconds later.
The initial apparent gain did not hold up.

| 16 Low starts | Control | First tower |
| --- | ---: | ---: |
| Wins, losses, time limits | 1, 3, 12 | 2, 4, 10 |
| Copper, Bronze, Dark, Middle | 13, 12, 10, 9 | 12, 11, 9, 8 |
| Land losses | 1,061 | 1,538 |
| Fishing boat losses | 197 | 128 |
| Military losses | 2,408 | 2,399 |
| Buildings lost | 669 | 786 |
| Towers standing | 168 | 117 |
| Workers, army | 1,878, 758 | 1,648, 796 |
| Deposits | 1,382,319 | 1,333,347 |
| Food, wood | 542,634, 440,451 | 575,671, 396,317 |
| Enemy deposits | 1,338,767 | 1,401,952 |
| Military exchange | −1,310 | +4,230 |

The extra food and improved military exchange coexist with a loss
of 230 workers and a large rise in enemy production. The tower kill
columns count the killer recorded at death. Distance at death cannot
establish that a shot required improved range.
See the [16 pairs](results/classic_range_full.csv), [orders and reach](results/classic_range_full_coverage.csv)
and [historical spending](results/classic_range_full_spend.csv).

## Separating the two effects

A normal Low start had 630 stone. Three towers at 175 each leave 105,
70 short of an improvement. On 579 buying first pushed the third
tower start from minute 23 to 33. In addition, the placement code
used the player's current attack range for the minimum spacing and
search rings. The improved tower could prevent construction of its
neighbor. `ai.class` now provides `base_range` separately so Classic
can keep the original defense layout. Combat still uses the improved
range. This also keeps a civilization range bonus from thinning the line.

We revisited two large setbacks and two gains on 574, 576, 579 and
582. This is a diagnostic sample. At minute 80 the logs contained
33 land citizen deaths in control, 201 with an immediate purchase,
203 with only the spacing corrected, and 31 with either delayed
policy. The picture changed in the longer games. On 576, knights
alone killed 122 citizens with the delay and the wider spacing.

| Change against its own matched control | Land losses | Boat losses | Military losses | Buildings lost | Towers standing | Deposits |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Immediate, wider spacing | +288 | −17 | −30 | +69 | −19 | −41,377 |
| Immediate, original spacing (`overlap`) | +169 | −9 | +2 | −14 | −11 | +6,993 |
| Three built or Copper, wider spacing (`rampart`) | +226 | −44 | +73 | +102 | −10 | −18,928 |
| Three built or Copper, original spacing (`bastion`) | −13 | −53 | +26 | −58 | +3 | +20,279 |

With both changes Bronze came 555, 1,134, 146 and 87 seconds earlier
in seed order. Classic won 574. On 579 it survived but lost 22 more
citizens and deposited 14,027 less. The other three gains should not
hide this remaining weakness.

Four discounted seats tested the temptation to spend any apparent
surplus immediately. On 568, 575, 577 and 581 the control lost 231
land workers. With original spacing an immediate purchase lost 413
and a delayed one lost 300. The delayed rule reached Bronze on all
four maps but deposited 14,304 less than control and turned the 568
win into a time limit. The delay with wider spacing lost 219, at
the cost of nine standing towers and a 12,640 deterioration in
military exchange. These results do not support a special rule
based on a discount.

The last check (`redoubt`) also ends the wait at minute 30.
On 571 and 572 the second and third towers previously started
after minute 40. Both seats bought at minute 30 instead. On 583
the third tower was already up and the next affordable check
came at minute 39. All three towns still lost. Combined land
losses fell by 34 and military losses by 25. Building losses
rose by 51. The fallback ensures access to range in a slow
opening. These towns still need help against a much larger economy.

The [diagnostic scores](results/classic_range_screen.csv),
[observed tower changes](results/classic_range_screen_coverage.csv)
and [historical spending](results/classic_range_screen_spend.csv) repeat
controls to keep each comparison together. The first two groups
each contain four policies on four maps, followed by the three
stalled starts. Avoid counting repeated maps as additional evidence.
The fixed ranges in the archived spacing pilot came from
`data/db/dbobjects.csv`. The production binding reads the class
directly, including in a modified database.

## High starting resources

On four High starts we also tried paying early if the remaining
stone could still fund four towers in total (`citadel`). All four
civilizations had a discount. The first row below uses no range
order. Each game ran for 90 minutes. These are timing diagnostics
on the playtest map and three previously studied seeds.

| Purchase rule | Reached Copper | Reached Bronze | Land losses | Boat losses | Military losses | Buildings lost | Workers | Deposits |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Control | 4 | 4 | 182 | 23 | 454 | 63 | 384 | 149,554 |
| Three towers, Copper or 30 min (`bulwark`) | 4 | 2 | 190 | 31 | 451 | 87 | 387 | 152,477 |
| Spend the surplus early (`citadel`) | 3 | 3 | 257 | 12 | 424 | 73 | 377 | 146,525 |

On 1323416794 the early purchase brought Bronze back to 78:30,
within a second of control. On 581 the same rule left a town
in Stone with 140 additional land losses. Other outcomes on 581
also varied widely in the Low runs. Four games provide little
support for a separate spending rule based on the starting stock.
Keep the same rule on both settings. Delayed purchases still
compete with building and repairs. At minute 30 the AI lifts
the tower count requirement. It still needs the full price.
See the [scores](results/classic_range_high.csv), [range checks](results/classic_range_high_coverage.csv)
and [accounts](results/classic_range_high_spend.csv).


## Fresh comparison on 584–599

The production placement code reproduced all 40,066 sampled ticks
from the four fixed-distance games on 574, 576, 579 and 582. A save
on 579 at 2,260,136 ms, while the order was queued, matched the
remaining 7,893 checks. We then ran 16 new pairs to 150 minutes
with the 30-minute fallback (`bulwark`).

Every seat placed exactly one order. The earliest was at 29:30
and the last at 52:55. Three players paid 148 and thirteen paid
175 stone. Every payment appeared in the spending log and every
class gained one tile in 60–65 seconds. Fifteen runs first
diverged on the order. Babylon on 596 already had a bonus tile.
Its sixth tower started at 41:59 instead of 42:36, before the
44:20 purchase. A third run with only the new placement rule
(`foundation`) reproduced that first difference and matched
`bulwark` up to the purchase.

| 16 Low starts | Control | Three towers, Copper or minute 30 |
| --- | ---: | ---: |
| Wins, losses, time limits | 0, 1, 15 | 0, 1, 15 |
| Copper, Bronze, Dark, Middle | 15, 14, 14, 12 | 15, 15, 13, 11 |
| Land losses, of which combat | 1,051 · 698 | 1,114 · 787 |
| Miners lost | 59 | 88 |
| Boat losses | 137 | 149 |
| Military losses | 3,106 | 2,966 |
| Towers started, standing | 211, 189 | 228, 195 |
| Units killed by guard towers | 644 | 701 |
| Of those, distance at death at least five tiles | 133 | 263 |
| Workers, army | 2,061, 887 | 2,029, 775 |
| Enemy army | 786 | 735 |
| Food, wood | 643,200, 480,684 | 609,321, 489,731 |
| Stone, gold, iron | 120,683, 196,535, 183,294 | 112,751, 177,948, 181,794 |
| Total deposits | 1,624,396 | 1,571,545 |
| Enemy deposits | 1,637,649 | 1,720,879 |
| Military exchange | −6,160 | +20,425 |

Of the 14 pairs that both reached Bronze, seven were faster.
The mean gain was seven seconds. The extra Bronze was on 590.
Only 586 ended in defeat on both sides. A time limit says
nothing about who would have won. Tower reach and military
exchange improved. Resource production, land survival and
field strength remain concerns. Map 585 alone accounts for
69,791 of the 83,230 extra enemy deposits.

| Lost structures | Control | Range |
| --- | ---: | ---: |
| All structures | 683 | 885 |
| Finished | 364 | 401 |
| Unfinished | 319 | 484 |
| Finished farms | 110 | 141 |
| Unfinished farms | 95 | 194 |
| Finished guard towers | 19 | 14 |
| Unfinished guard towers | 0 | 18 |
| Walls and gates at any stage | 84 | 72 |

The engine counts an unfinished plot by a Granary as a building.
Only 1 of 95 control and 6 of 194 candidate farm foundation
losses followed another enemy loss on the same tile within two
minutes. The two losses must both name the opponent as the last
attacker. Multiple exposed plots matter more here than rebuilding
the same tile. Of the 165 additional foundation losses, 100 were
farm plots last struck by the enemy. Completed farm staffing fell
from 88.9% to 84.3% of sampled plot observations. Keep this
exposure separate from whether a staffed plot produces well.

See the [paired scores](results/classic_range_default.csv),
[range checks](results/classic_range_default_coverage.csv),
[spending](results/classic_range_default_spend.csv) and
[building losses](results/classic_range_default_losses.csv).


## Saving stone for another tower

We tried requiring enough stone for a further tower after the
purchase, until Bronze or minute 60 (`keepstone`). The reservation
only delays the improvement. It does not block construction.
All 16 paid, between 54:20 and 76:25. The two early differences
on 588 and 596 also occurred with placement alone.

| 16 Low starts | Control | Keep stone |
| --- | ---: | ---: |
| Wins, losses, time limits | 0, 1, 15 | 0, 1, 15 |
| Copper, Bronze, Dark, Middle | 15, 14, 14, 12 | 15, 14, 12, 9 |
| Land losses, of which combat | 1,020 · 667 | 1,141 · 799 |
| Boat losses | 137 | 110 |
| Military losses | 3,104 | 2,894 |
| Finished, unfinished buildings lost | 361, 319 | 476, 500 |
| Finished guard towers lost | 17 | 26 |
| Towers standing | 191 | 194 |
| Workers, army | 2,091, 887 | 1,900, 676 |
| Deposits | 1,622,746 | 1,540,684 |
| Enemy deposits | 1,626,403 | 1,578,342 |
| Military exchange | −7,480 | +16,320 |

The comparison uses the last common 30-second sample in each pair.
On 586 the reservation brought defeat forward by almost 12 minutes.
The shorter window changes the control totals. The 14 pairs that
reached Bronze on both sides were 52 seconds slower on average.
Enemy income and military losses fell, but keeping the extra stone
failed to protect more workers or buildings.

The first four maps (585, 590, 593 and 597) were selected because
of large swings. On the other 12, the earlier purchase lost 63
fewer land workers than its control and deposited 3,159 less.
The reserve lost 76 more workers and deposited 54,781 less.
Keep the earlier switch in Copper or at minute 30. This is a
decision about how to get the upgrade. The full comparison
against skipping it still shows real costs.

See the [scores](results/classic_range_reserve.csv),
[range checks](results/classic_range_reserve_coverage.csv),
[payments](results/classic_range_reserve_spend.csv) and
[building losses](results/classic_range_reserve_losses.csv).

## Mining for the upgrade

We tested whether stone miners should see the unpaid range quote
alongside the construction requests. Once a completed tower can
order range, include its quote once in the first level of resource
demand. Refresh it every five seconds and remove it as soon as the
player can pay or the order ceases to be available. Construction
can still spend the stone.

The first comparison uses `bulwark` against `quarry`. Both buy
range. The first eight maps were selected in two groups, 585,
590, 593, 597 then 584, 587, 591, 599. The table includes all 16.
On the second set both opponents have the range rule and the
tested seat also has the boat retreat in both games. There we
compare `breakwater` against `rangejobs`. Each column uses
the last common sample for its own pairs. This matters when
one policy ends a game much earlier.

| 16 Low starts per set | 584–599 base | Add demand | 600–615 base | Add demand |
| --- | ---: | ---: | ---: | ---: |
| Wins, losses, time limits | 0, 1, 15 | 1, 0, 15 | 3, 1, 12 | 3, 1, 12 |
| Copper, Bronze, Dark, Middle | 15, 15, 12, 10 | 16, 16, 15, 12 | 16, 14, 10, 9 | 16, 14, 12, 8 |
| Tower kills, of which at least five tiles | 679, 252 | 769, 292 | 604, 212 | 831, 289 |
| Land losses, of which combat | 1,121, 800 | 1,144, 818 | 1,074, 772 | 1,276, 956 |
| Boats lost | 158 | 124 | 179 | 247 |
| Military losses | 2,807 | 3,099 | 2,693 | 2,732 |
| Buildings lost | 854 | 934 | 845 | 1,043 |
| Workers, army | 1,913, 749 | 1,974, 476 | 2,127, 854 | 2,199, 618 |
| Enemy army | 730 | 674 | 563 | 838 |
| Stone deposited | 111,018 | 117,119 | 99,771 | 94,188 |
| All deposits | 1,509,673 | 1,531,748 | 1,531,208 | 1,482,015 |
| Enemy deposits | 1,664,174 | 1,628,600 | 1,428,599 | 1,517,478 |
| Military exchange | +22,330 | +395 | +22,065 | +17,825 |

All 64 tested seats paid once, recorded the correct stone debit
and gained range. On 584–599 the extra demand brought 13 purchases
forward, with a mean gain of 146 seconds across the set. It turned
the loss on 586 into a time limit and the time limit on 592 into a
win. Among 15 pairs reaching Bronze by the common cutoff the mean
gain was 95 seconds. On 589 alone the player finished with 133
fewer soldiers.

On 600–615 ten purchases moved forward, five moved back and one
was unchanged. The mean gain was 310 seconds and the median was
190. The win moved from 607 to 615. Of 13 pairs reaching Bronze by
their shared cutoff, seven were faster but the mean was 106 seconds
slower. On 607 control reached Bronze three seconds after the shared
sample just before winning. Counting the rest of that game would
mix intervals of different lengths.

The earlier upgrade and extra tower kills are real. The army and
military exchange fell in both tests. On the newer maps the enemy
also collected 88,879 more resources and the AI lost 184 more
land workers in combat. Keep the regular purchase rule. Adding a
request for miners every time the quote is unaffordable changes
too much else in the economy.

See [first set](results/classic_range_funding.csv),
[payments](results/classic_range_funding_spend.csv),
[range](results/classic_range_funding_coverage.csv),
[fresh set](results/classic_range_jobs.csv),
[payments](results/classic_range_jobs_spend.csv) and
[range](results/classic_range_jobs_coverage.csv).

## Second hospitals and universities

Both players had range in the 16 new Low pairs. Three of the
32 seats in the control games had more than one hospital or
university standing before buying range. All three were in
the opposite seat to the one tested for mining. We replayed
them from Prehistory with the new boat response on both sides.
In the test seat `campus` limits the desired count to one of
each while a completed tower is waiting for payment. It allows
the first of each, does not cancel orders and does not change
mining demand. The other buildings can still consume stone.

On 600 the third tower left 15 stone at 27:04. The player reached
169 by 42:40 and put 40 into another house. Before paying the 175
for range it spent 300 on the second and third hospitals and
universities. With the new limit the fourth tower started at 66:18
instead of 68:42, costing 175 stone. The range improvement itself
came only 40 seconds earlier.

| Seed and seat | Range order, base → test | Bronze, base → test | Change in land losses | Military losses | Buildings lost | Deposits |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 600, P2 | 72:30 → 71:50 | 88:49 → 141:23 | +58 | +55 | +37 | −7,050 |
| 605, P1 | 67:00 → 60:40 | 108:52 → 89:50 | −81 | +30 | +27 | +5,120 |
| 609, P1 | 51:05 → 53:55 | 73:19 → 73:22 | −2 | +10 | +2 | +7,901 |

On 609 the first hospital took the place of a second university.
The test player won both games, 12:28 sooner under the limit.
The other two pairs reached their time limits. Across these
three selected games land losses fell by 25, deposits rose by
5,971 and the military exchange improved by 3,010. These results
also include 95 more military deaths, 66 more building losses
and one town that nearly missed Bronze. Leave the limit as an
experiment. Neither delaying duplicate buildings nor assigning
more stone miners guarantees earlier payment.

See the [three pairs](results/classic_range_campus.csv),
[spending](results/classic_range_campus_spend.csv) and
[completed upgrades](results/classic_range_campus_coverage.csv).

## Replay checks

Fifteen of the 16 original range games replayed from minute 60.
On 595 the wall planner had a finished route that Lua had yet to
read. A save at 3,600,004 ms discarded that route. On reload it
used a 47-tile fallback in place of the 71-tile route and missed
the first ten wall sections. The first difference was at 3,600,741 ms.

The fix in `f81c81caf8` stores the planner's sequence number and
the existing path manager request record in the seat's AI data.
A pending search reconnects by request number. A completed path
is picked up once by the original Lua handle. Older blocks remain
readable, but a route omitted in an old save cannot be recovered.
The checks in `8208a95583` cover legacy data, malformed input,
collection after load and a late callback after cancellation.

A fresh save on 595 reproduced all 6,319 checks through 150 minutes.
The uninterrupted game retained all 10,544 checks. After merging the
epoch changes, we also matched 65,388 sampled ticks across the two
arms of 595 and 596, the placement control on 596 and the two High
playtest games. Both arms of 595 again matched 6,319 checks from
minute 60. The two High playtest games each matched 4,433 checks
from minute 27. These comparisons test the engine and script port
on the same games. They add no independent evidence of playing strength.

## Reproduction

Start in the repository root with Bash. Use the same release `ee-sim`
for both sides of each pair. Set `exe` to its absolute path. The
90-minute payment check used `b4ad18698c`, the early 16 and
spacing diagnostics used `2e1867c3c2`. The final comparison used
`75a3235a9b` and the `d9be0b9dab` policy. The experiment runner
stages the archived Lua and game data over `build/data-root`. The pilot recipes pin the exact
modules even as the current Classic script changes.

```bash
set -euo pipefail
work=$(mktemp -d)
pilot=tools/classic_ai/pilots/recovery
mkdir "$work/base" "$work/runner"
git archive 9fce4d05ec data/ai data/db data/lang | tar -xf - -C "$work/runner"
git archive 8208a95583 tools | tar -xf - -C "$work/runner"
git archive 3483d3b760:data/ai/classic_lua | tar -xf - -C "$work/base"
python3 -I "$pilot/prepare.py" "$work/scripts"
export EE_AI_EXP=deposits,spending
run_tower_game() {
    local folder=$1 tag=$2 seed=$3 seconds=$4 at=${5:-} seat
    local -a args=(--random-civ)
    seat=$((1+seed%2))
    if [[ $folder == "$work/high" ]]; then args+=(--resources high); fi
    if [[ $seed == 1323416794 ]]; then
        seat=2
        args=(--resources high --opponent-civ "Byzantine Rome" --local-player-limits)
    fi
    if [[ $tag != selfplan ]]; then
        args+=(--candidate "$work/scripts/$tag/classic_lua" --candidate-seat "$seat")
    fi
    if [[ -n $at ]]; then
        args+=(--verify-save-at-ms "$at")
    fi
    mkdir -p "$folder/$tag"
    python3 -I "$work/runner/tools/classic_ai/local_duel.py" "$folder/$tag/$seed" --exe "$exe" \
        --seed "$seed" --seconds "$seconds" --incumbent "$work/base" "${args[@]}"
}
score_towers() {
    local folder=$1 tag=$2 out=$3 seed
    shift 3
    local -a args=(--label "$tag" --module civ.lua) checks=()
    case $tag in
        overlap|bastion|redoubt|bulwark|citadel|keepstone) args+=(--module build.lua) ;;
    esac
    if [[ $folder == "$work/high" || $folder == "$work/final" || $out == */pilot ]]; then
        checks=(--verify-spending)
    fi
    if [[ $folder == "$work/final" ]]; then
        checks+=(--spacing-control "$folder/foundation" --losses "${out}_losses.csv")
    fi
    for seed in "$@"; do
        args+=(--pair "$folder/selfplan/$seed" "$folder/$tag/$seed")
    done
    python3 -I "$pilot/granary_pairs.py" --balances "${args[@]}" \
        --positions "$out.csv" --sites "$out-sites.csv"
    python3 -I "$pilot/matched_spending.py" "${args[@]}" >"${out}_spend.csv"
    python3 -I "$pilot/tower_range.py" "${checks[@]}" --scores "$out.csv" \
        "$folder/selfplan" "$folder/$tag" >"${out}_coverage.csv"
}
```

For `pilot`, run `selfplan` and `lookout` at 5,400 seconds on
549, 555, 560 and 1323416794 in that order. The optional save
times for `lookout` are 4200000, 3420000, 330000 and 4200000 ms.
For `full`, run the same two policies at 9,000 seconds on 568–583.
Reuse those games in the screen. Within each of the first two groups
run `lookout`, `overlap`, `rampart` and `bastion` in that order.
Use seeds 576, 579, 574, 582 then 568, 575, 577, 581. Finish with
`redoubt` on 571, 572 and 583. Concatenate each kind of CSV in
that order, keeping only the first header. The audit checks that
the first state difference falls within one second of the purchase.
It also requires the queued level to advance and the same tower
class to show an increase within 70 seconds. The payment check
compares the debit to the next spending report.

For `high`, use `"$work/high"` with `selfplan`, `bulwark` and
`citadel` at 5,400 seconds on 1323416794, 568, 575 and 581. Join the
two comparisons in that order, again keeping only the first header.
For the final comparison use the following loop. The scoring
commands also work on existing run folders. Run separate games in
parallel if memory permits.

```bash
folder="$work/final"
for seed in {584..599}; do
    run_tower_game "$folder" selfplan "$seed" 9000
    run_tower_game "$folder" bulwark "$seed" 9000
    run_tower_game "$folder" keepstone "$seed" 9000
done
run_tower_game "$folder" foundation 588 9000
run_tower_game "$folder" foundation 596 9000
score_towers "$folder" bulwark "$work/default" {584..599}
score_towers "$folder" keepstone "$work/reserve" {584..599}
for suffix in '' _spend _coverage _losses; do
    for name in default reserve; do
        cmp "$work/$name$suffix.csv" "docs/Ai/results/classic_range_$name$suffix.csv"
    done
done
```

To check the fixed replay, use a fresh output folder and the simulator
from `f81c81caf8` with the same runner. Pass `3600000` as the fifth
argument to `run_tower_game` for `bulwark` on 595. Compare the new
`ticks` with the original uninterrupted run and check the replay's
`resume-3600000/verified.json`. For the era checks, take the runner
and simulator from `f1ac24a243`, use `4905f4e76e` for the incumbent
and replace `bulwark` and `foundation` with `erarange` and `eraspace`
respectively. Use `1620000` on the High playtest map. Set the
environment variable before launching any games so the spending
and deposit reports are available.

For the mining comparison use the `75a3235a9b` simulator
for both `run_tower_game` calls, including seed 595. These pairs
start fresh with no continuation. For the next set use the
[coast setup](CLASSIC_COASTAL_DEFENSE.md#reproduction) with
`f1ac24a243`, and repeat `run_coast rangejobs "$seed"` on 600–615.
On 600 set the optional save time to `1806000` to verify reloading
while the upgrade is still outstanding. It matched 8,425 checks.

```bash
score_mining() {
    local folder=$1 before=$2 tag=$3 out=$4 seed
    shift 4
    local -a args=(--label "$tag" --module civ.lua --module econ.lua)
    for seed in "$@"; do
        args+=(--pair "$folder/$before/$seed" "$folder/$tag/$seed")
    done
    python3 -I "$pilot/granary_pairs.py" --balances "${args[@]}" \
        --positions "$out.csv" --sites "$out-sites.csv"
    python3 -I "$pilot/matched_spending.py" "${args[@]}" >"${out}_spend.csv"
    python3 -I "$pilot/tower_range.py" --verify-spending --both-upgrade \
        --scores "$out.csv" "$folder/$before" "$folder/$tag" >"${out}_coverage.csv"
}
```

Use `score_mining "$work/final" bulwark quarry "$work/funding" {584..599}`
and `score_mining "$work/recent" breakwater rangejobs "$work/jobs" {600..615}`.
The first assignment can change before a purchase. `--both-upgrade`
verifies the price, debit and live range on each side of the pair
independently. The original purchase test still requires the first
changed tick to agree with the order.

For `campus` use `e99bef57a7` for the simulator and the archived
`f1ac24a243` runner in `run_coast`. Replace the incumbent with
the complete `f2a454d330:data/ai/classic_lua` script directory.
Use a new folder, change the tested seat to `2-seed%2` and run
`selfplan` and `campus` for 600, 605 and 609. Use `score_mining`
with only `--module civ.lua`. The same payment and live range
checks apply to both games.
