# Building and repairing under attack

**Shipped in `d75ce8945f`.** From Copper onward, skip dangerous
tiles during the normal search for military producers and support
buildings. In [16 new games per side](#fresh-placement-check-on-617632)
this cut repeat foundation losses by 70%. The change does not alter
repair orders, worker allocation or relief forces. The tests below
measure those choices separately.

See the [follow-up on repair crews and metal storage](CLASSIC_REPAIRS_AND_STORAGE.md)
for the next 32 openings and the checks on individual orders.

## Where Classic was losing workers

The [initial screen](results/classic_pressure_original.csv) covers both seats on
600–615, Low resources, from Prehistoric through the end of each game.
The two High rows are separate. We traced the last accepted job before
contact, looking back through militia withdrawals. This describes what
a citizen was sent to do. A later death can happen en route, after
finishing the job, or in a different fight.

Of 2,287 land combat deaths, 1,497 followed gathering, 311 repair,
279 attack and 100 construction orders. The remaining 100 had
another order or no recorded job. Only 817 of 9,652 repair
orders went to a target hit in the preceding ten seconds. Those
orders accounted for 180 of the 311 deaths after a repair. A hit in
the same millisecond as the order is excluded. Both the repair order
and the hit have to identify the same building.

Classic also kept starting new foundations on the ground it had just
lost. Of 1,438 buildings lost to the opponent, 597 were unfinished.
Of those, 392 were farms and 199 could be linked by building ID to a
successful construction order. For 134 of those 199, an enemy-caused
building loss had already occurred within five tiles in the 90 seconds
**before the construction order**. We call these repeat foundation
losses. They include different building types on nearby tiles. The
replacement need not have been lost within those 90 seconds. Hospitals
and universities accounted for 72. An automatic farm plot does not
establish a fresh decision to send a builder.

## The controlled comparisons

Every game is Classic against Classic. The Low games use a small
Continental map, random civilizations and a 150-minute limit. The
High check uses 1323416794, P2, Byzantine Rome as the opponent, local
player limits and a 90-minute limit. The High check tests a layout
from the playtest. It does not recreate the player's decisions.
There is no civilization or perk requirement for any of the changes.

We first tried each idea in short windows of already contested
games. Each checkpoint was reached from Prehistoric with the same
Classic on both sides. The resumed control had to reproduce the source
game. On each row the seat and the time window stay the same when
comparing policies. The five-window totals below include High.

| Seed | Minutes | Construction | Repair | Relief |
| ---: | ---: | ---: | ---: | ---: |
| 600 | 101–134 | P2 | P2 | P2 |
| 601 | 68–111 | P2 | | |
| 605 | 66–90 | | P1 | P1 |
| 610 | 59–89 | P1 | P1 | P1 |
| 615 | 86–119 | P1 | P2 | P1 |
| 1323416794 | 75–90 | P2 | P2 | P2 |

These are selected stress cases. For two more checks we held back
603 P1 at minutes 91–114 and 611 P2 at 94–124. The
[positions](results/classic_pressure_pilots.csv) and
[orders and losses](results/classic_pressure_pilots_sites.csv) include all
windows. Join by seed, seat, policy and common end time.
`lost_land` includes citizens removed in garrison and other losses.
`identified` checks against `land_combat_deaths`. Deposits count
actual deliveries. Army is the number still in the field at the
last common sample. Training counts accepted orders including batch
sizes. A cancellation or a destroyed producer can prevent completion.

We [checked the first decision](results/classic_pressure_decisions.csv)
against a version that logged the same opportunity and kept the old
behavior. Among 65 comparisons, 61 changed a sampled checksum within
798 ms and two stayed identical. Twice the same worker immediately
got a different repair order. The commands confirmed both changes,
although the checksums only diverged 9.348 and 26.448 seconds later.
This check covers matching observers. Placement variants without
matching observers are compared by outcome and separate site traces.

## Search for a safe tile while placing the building

The original search prefers active economic centers near home.
Production buildings use the outer rings first. Hospitals,
universities and temples use the inner rings first. When a tile
became available because the previous building fell, it could
immediately win the same search again.

`safeyards` sets the existing `safe` option from Copper onward for
both searches, including the production fallback at town. This
skips a tile with a positive threat value and continues around
the same rings. It keeps the original clearance and search budget.
When no site qualifies, the normal queue handles the failed search.
Resource settlements, granaries, farms, towers, docks and houses
keep their own placement rules.

The simulator's threat layer combines remembered enemies, recent
damage and script marks. A moving enemy's remembered contribution
decays. A damaged location contributes for two game minutes.
This is a test of the proposed tile. The approach route and the
entire footprint can still be exposed.

| Policy | Repeat foundations lost | Unfinished buildings lost to enemy | All buildings lost | Land losses | Army left | Deposits |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Control | 63 | 97 | 189 | 112 | 150 | 159,718 |
| `sitefire` | 11 | 54 | 144 | 108 | 132 | 166,945 |
| `sitehome` | 15 | 57 | 153 | 86 | 119 | 167,232 |
| `siteroom` | 26 | 52 | 249 | 125 | 115 | 162,346 |
| `nextsite` | 15 | 60 | 169 | 103 | 105 | 160,886 |
| `sitewait` | 33 | 82 | 195 | 147 | 104 | 155,595 |
| `safecampus` | 36 | 86 | 185 | 133 | 105 | 159,741 |
| `safestudy` | 14 | 49 | 134 | 97 | 138 | 162,661 |
| `safeplants` | 40 | 72 | 199 | 103 | 143 | 161,134 |
| `safeyards` | 6 | 38 | 131 | 98 | 124 | 162,660 |

- `sitefire` checks for an armed visible enemy in position to hit
  a new building when the builder is about to leave. It skips the
  request this pass. Classic reconsidered contested sites 764 times.
- `sitehome` tries another location near town for selected requests.
  No such placement succeeded. The extra searches still consumed
  part of the step's budget. The change in outcome cannot be credited
  to moving any buildings home.
- `siteroom` removes the extra clearance on that fallback and widens
  the search. It produced 106 accepted placements, with heavy losses.
  `nextsite` instead continued to the next center after rejecting a
  dangerous choice. Its 430 skips count rejected sites, not relocations.
- `sitewait` keeps the order and its reserved costs, waiting 15 seconds
  between attempts without consuming the four tries available to
  other jobs. `safecampus` limits this to hospitals and universities.
- `safestudy` filters the support sites within the original search.
  `safeplants` does the same for the military production sites.
  `safeyards` does both. This was the strongest direct result.

### Did fewer buildings start because the AI gave up?

We added the `build.site` trace to both scripts and checked that
the resulting tick files stayed identical to their respective runs.
Of 103 production and support starts in `siteheat`, 79 were on
marked tiles and the opponent destroyed 52 of those before completion.
In `yardsheat` all 42 starts in the same categories were on unmarked
tiles. The measurements below exclude automatic plots.

| Five windows | Control | `safeyards` |
| --- | ---: | ---: |
| Military production starts | 40 | 17 |
| New military sites destroyed unfinished | 19 | 0 |
| Support starts | 63 | 25 |
| New support sites destroyed unfinished | 35 | 2 |
| Newly placed producers accepting training | 10 | 9 |
| Distinct producers accepting training including older ones | 33 | 32 |
| Units ordered from those production classes | 329 | 313 |
| Units ordered in the last ten minutes of each window | 153 | 153 |

The producer counts use accepted train receipts and the tech
tree's complete list of eligible producers. The default alone
would omit Barracks units such as Spearmen whose default in
the table is a Pagoda. The counts are a lower bound on
usable buildings. A completed empty barracks has no such receipt.

## Keep a builder out of an active fight

The civilization manager offers idle workers to nearby damaged
buildings every 31 seconds. It can offer a worker even when a
different crew is already repairing the structure. These tests
change only that dispatch from Copper onward. They leave existing
workers, the original builder and the periodic check for unfinished
buildings alone.

The `fixwatch` observer checks the building's last attacker.
The simulator returns a living enemy only while its tile is visible.
We require a hostile, visible unit outside a transport, in attack
action and within its range plus three tiles of the building.
The extra space allows for the building footprint. We cannot tell
whether it is still attacking the same target.

In the five repair windows all 119 flagged offers had matching
accepted commands. Forty deaths followed those orders, 22 involving
walls or gates. A worker can get several offers. The number of
offers is not a count of unique citizens.

| Policy | Repairs | Deaths after repair | All land losses | Military losses | Building losses | Workers left | Deposits |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Control | 781 | 50 | 150 | 310 | 142 | 680 | 116,058 |
| `fixfire` | 824 | 12 | 106 | 268 | 122 | 755 | 121,502 |
| `fixfort` | 743 | 27 | 148 | 296 | 197 | 666 | 116,612 |
| `pairfix` | 726 | 34 | 119 | 334 | 152 | 673 | 114,479 |
| `fixguard` | 810 | 10 | 98 | 263 | 131 | 761 | 127,216 |

- `fixfire` passes over every flagged target. The citizen remains
  available for the next safe repair during the same pass.
- `fixfort` exempts settlements, town centers, capitols, granaries
  and guard towers.
- `pairfix` lets the first helper go. If the building had a helper
  dispatched last pass and the enemy is attacking, it waits one pass.
- `fixguard` allows repairs if a friendly soldier within eight tiles
  of the building is fighting and can hurt the attacker, or if a
  completed armed building has the attacker in effective range
  and can hurt it. The tower check uses the live range, so a
  [range improvement](CLASSIC_TOWER_RANGE.md) can change this decision.

The wall-only rule `fixwall` ran on 600, 605 and 615. Deaths after
repair fell from 40 to 24, but total land losses went from 116 to 124
and building losses from 113 to 149. This repeats the concern about
[losing useful delay at the walls](CLASSIC_REMOTE_HELPERS.md).

## Can nearby soldiers buy time?

The relief tests respond to a building hit by a visible hostile
soldier. They try at most four reachable counters every eight seconds.
The search radius is 16 tiles near home and 12 at outposts.
`rallyguard` takes idle troops. `patrolrelief` includes moving troops,
protecting manual groups, attack tasks and the reserved missions.
The changes do not issue orders to citizens.

| Policy | Responses | Soldiers sent | Land losses | Military losses | Buildings lost | Own and enemy army left | Deposits |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Control | | | 118 | 299 | 162 | 133 / 225 | 119,197 |
| `rallyguard` | 9 | 15 | 136 | 247 | 147 | 155 / 274 | 119,360 |
| `patrolrelief` | 38 | 96 | 123 | 313 | 135 | 95 / 252 | 116,862 |

The idle rule found no available response in the 605 window.
Borrowing moving soldiers protected more buildings but left fewer
troops and lower income. Neither improved worker survival overall.

## Two further sieges

| 603 P1 and 611 P2 | Deaths after repair | Land losses | Boats lost | Buildings lost | Workers left | Deposits |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Control | 17 | 144 | 21 | 49 | 157 | 28,278 |
| `safeyards` | 34 | 176 | 16 | 68 | 133 | 24,691 |
| `fixguard` | 13 | 108 | 8 | 69 | 162 | 23,256 |
| `guardyards` | 4 | 126 | 4 | 79 | 137 | 26,658 |

These two towns were already far behind. Safer sites removed all
four repeat foundation losses, while more workers died on repairs.
Combining the changes cut deaths after repair on both maps.
On 603 total land deaths fell by 50. On 611 they **rose by 32**,
including 41 more deaths after a gathering order. Count those
losses separately when judging where the workers were sent.

## Back to Prehistoric on the selected maps

The full runs use the same five seats as each respective pilot.
They include the opening and all subsequent changes, even if a
different raid arrives at the town. Scores stop at the last sample
both sides reached. Thus a control's totals can differ when the
other version ends the game early. Control and test always refer
to the same player on the same map.

| Five pairs, control → test | Land losses | Military losses | Building losses | Deposits | Workers left | Army left |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| [`sitefire`](results/classic_pressure_sitepre.csv) | 540 → 591 | 972 → 779 | 506 → 407 | 429,786 → 417,526 | 553 → 447 | 111 → 121 |
| [`safeyards`](results/classic_pressure_yardspre.csv) | 540 → 447 | 972 → 857 | 506 → 300 | 429,786 → 460,902 | 553 → 579 | 111 → 189 |
| [`fixfire`](results/classic_pressure_open.csv) | 625 → 663 | 907 → 823 | 414 → 421 | 372,629 → 366,022 | 545 → 401 | 158 → 161 |
| [`fixguard`](results/classic_pressure_guardpre.csv) | 637 → 511 | 919 → 851 | 429 → 475 | 375,541 → 406,451 | 556 → 573 | 155 → 201 |

`sitefire` cut [repeat foundation losses](results/classic_pressure_sitepre_sites.csv)
from 98 to 34. It reconsidered contested sites 1,920 times.
On 615 P1, land losses rose by 113 and deposits fell by 28,341.

`safeyards` cut [repeat foundation losses](results/classic_pressure_yardspre_sites.csv)
from 98 to 7. Spending on buildings fell from 121,213 to 94,306,
while [soldier spending](results/classic_pressure_yardspre_spend.csv) rose
from 93,240 to 103,631. The new producers that received training
orders numbered 46 against 42 in control. Total units ordered in
the production classes edged down from 1,004 to 976. The High
pair gained 204 deposits. Among the Low cases, 615 P1 did worse
again, losing 37 more land workers and depositing 21,767 less.
Across all five pairs, boat losses went from 31 to 57 and fishing
food fell by 4,211.

`fixfire` cut [deaths after repair](results/classic_pressure_open_sites.csv)
from 151 to 47 but raised deaths after gathering from 317 to 449.
Only four of the 449 involved a worker flagged for a dangerous
repair, issued a new gathering order and hit within 60 seconds of
the flag. A worker already gathering before the flag does not count.
On 600 P2 the control still had 122 workers at the common sample.
The test had none. It lost the game.

`fixguard` cut [deaths after repair](results/classic_pressure_guardpre_sites.csv)
from 155 to 38. On 605 P1 it saved 128 land workers, more than
the entire net reduction. On 615 P2 it lost 45 fewer workers but
lost 52 more repeat foundations. [Building spending](results/classic_pressure_guardpre_spend.csv)
rose from 91,035 to 107,767 across the five pairs. We also have
[two reverse-seat games](results/classic_pressure_reverse.csv) on 600 P1
and 605 P2. Those were run by mistake during setup and are excluded
from the five. Their control had just two deaths after repair,
and the rule intervened seven times. Land losses rose by 16.

### Do the two changes work together?

Seven short windows have both placement alone and placement with
covered repairs. These are all the Low seats above, including the
two additional sieges and both sides on 615, **except** 601.
We compare the same window in each pair. Four windows also have
a stand-alone `fixguard` test from the original five.

| Seven windows | Placement | Placement and covered repairs |
| --- | ---: | ---: |
| Deaths after repair | 74 | 15 |
| Deaths after gathering | 117 | 154 |
| Land losses | 308 | 249 |
| Military losses | 387 | 359 |
| Buildings lost | 195 | 215 |
| Repeat foundations lost | 2 | 0 |
| Deposits | 177,038 | 181,879 |
| Net advantage | −93,205 | −75,924 |

Net advantage improved in all seven windows. On 600 P2 and 615
P1 total land losses still rose. The [exchange calculation](../../tools/classic_ai/local_bank.py)
uses each side's sampled gathering less the list-price cost of
lost workers, military and support units, then subtracts the
opponent's result. Deposits, building losses and the surviving
armies are separate checks.

## Fresh placement check on 617–632

For release we chose `safeyards`, with all other managers unchanged.
The [16 new pairs](results/classic_pressure_final.csv) start in Prehistoric
on Low. The changed seat is P2 on odd seeds and P1 on even seeds.
All use simulator `c07361c585`. The Lua file in `d75ce8945f` is
byte-identical to the candidate. Only the selected seat changes,
and the first different sample is after Copper. On 624 both games
ended with identical checksums.

| At the common sample | Original | Placement |
| --- | ---: | ---: |
| Wins / losses / time limits, actual endings | 1 / 1 / 14 | 2 / 1 / 13 |
| Bronze / Dark / Middle or later | 16 / 15 / 12 | 14 / 14 / 11 |
| Enemy-destroyed unfinished buildings with an accepted start | 56 | 28 |
| Repeat foundation losses | 30 | 9 |
| Repeat hospital and university foundation losses | 20 | 2 |
| All building losses | 665 | 611 |
| Land citizen losses, all causes | 1,062 | 952 |
| Land combat deaths | 687 | 592 |
| Deaths after a build / repair / gathering order | 34 / 77 / 454 | 20 / 59 / 407 |
| Fishing boats lost / fishing food | 162 / 134,642 | 166 / 135,625 |
| Military losses / military exchange | 2,978 / +1,475 | 2,720 / +15,635 |
| Working / total land workers | 2,077 / 2,142 | 2,206 / 2,209 |
| Own / opposing army | 859 / 897 | 1,005 / 814 |
| Units ordered from military production buildings | 3,613 | 3,465 |
| Raids sent | 179 | 167 |
| Own / opposing deposits | 1,695,922 / 1,621,196 | 1,696,282 / 1,565,282 |
| Net advantage | +89,222 | +172,589 |

[Job and construction evidence](results/classic_pressure_final_sites.csv)
and [spending by category](results/classic_pressure_final_spend.csv) support
different conclusions. Classic spent 9,734 less on buildings. It
also spent 33,396 less on epoch advances. Income was essentially
flat. Military losses fell on ten seeds and rose on four. The
aggregate land loss reduction is concentrated on a few maps.
On 625 the AI lost both games, losing about five minutes earlier
under the new rule. That single pair accounts for 71 of the 110
fewer land losses at the common sample. The median pair lost 1.5
more citizens. Avoid treating a smaller number of people available
to die as better defense.

### Where did Bronze go?

Of the 14 pairs reaching Bronze in both versions, nine had the
same timing, three advanced earlier and two later. The other
two towns both requested the advance. That call occurs after
checking the required buildings. Neither paid for it.

- On 623 P2 the AI asked to advance at 69:15.416. At 79:14.144
  the militia withdrew the last six iron miners. At 79:14.429
  two Temples took orders for six Prophets, using 1,200 of 1,309
  gold. At 150 minutes it had 9,449 food, 21,460 wood, 384 gold
  and 24 iron. There were 75 land workers left.
- On 625 P2 the AI asked at 65:16.385. At 74:01.499 one Temple
  took five Prophet orders for 1,000 of 1,031 gold. At 116:30
  the town had one land worker and no army.

The [existing reserve rule](CLASSIC_RESERVES.md) allows purchases
out of the Bronze budget while a needed resource is unstaffed.
These orders account for the immediate drop in gold. They do not
show that retaining that gold would have saved either town. The
placement change affects the earlier game too. A [separate test
of queue limits](CLASSIC_BRONZE_QUEUES.md) followed the money into
orders for other units and checked how long the towns survived.

**Decision.** Use the placement change. Fewer new foundations are
lost near recent attacks, military exchange improves and the towns
retain more troops without a drop in aggregate deliveries. The
results do not establish a win-rate improvement. Keep monitoring
epoch timing, raids and the survival of individual economies.

## Simulator timing

After merging `f10cf52b72` we repeated 615 P1 with `safeyards` from
Prehistoric through 150 minutes. Against `c07361c585`, all 10,544
sampled checksums and 76,279 lines of the gameplay log matched
byte for byte. Elapsed time went from 351.28 to 301.98 seconds
under concurrent load, about 16% higher throughput on this pair.
That is one timing check. It does not estimate the speedup across maps.

## Reproduction

Use Bash in the repository root with the usual `build/data-root`.
Set `exe` to the absolute path of the specified release `ee-sim`.
Run each pair with the same executable and tracing options.

```bash
set -euo pipefail
work=$(mktemp -d)
p=tools/classic_ai/pilots/recovery
runner=$work/runner
base=$work/base
mkdir "$base" "$runner"
git archive f1ac24a243 data/ai data/db data/lang tools | tar -xf - -C "$runner"
git archive f2a454d330:data/ai/classic_lua | tar -xf - -C "$base"
python3 -I "$p/prepare.py" "$work/scripts"
export EE_AI_EXP=deposits,spending

play_pressure() {
    local folder=$1 tag=$2 seed=$3 seat=$4 cap=$5 at=${6:-}
    local -a args=(--random-civ)
    if [[ $seed == 1323416794 ]]; then
        args=(--resources high --opponent-civ "Byzantine Rome" --local-player-limits)
    fi
    if [[ $tag != selfplan ]]; then
        args+=(--candidate "$work/scripts/$tag/classic_lua" --candidate-seat "$seat")
    fi
    if [[ -n $at ]]; then args+=(--verify-save-at-ms "$at"); fi
    mkdir -p "$folder/$tag"
    python3 -I "$runner/tools/classic_ai/local_duel.py" "$folder/$tag/$seed" \
        --exe "$exe" --seed "$seed" --seconds "$cap" --incumbent "$base" "${args[@]}"
}

window_pressure() {
    local group=$1 tag=$2 seed=$3 seat=$4 at=$5 cap=$6
    local out=$work/$group/$tag/$seed
    mkdir -p "$work/$group/$tag"
    python3 -I "$runner/tools/classic_ai/local_trial.py" "$out" \
        --exe "$exe" --source "$work/saves/selfplan/$seed" --at-ms "$at" \
        --incumbent "$base" --candidate-seat "$seat" --until-seconds "$cap" \
        --candidate "$work/scripts/$tag/classic_lua"
    games+=(--trial "$tag" "$out")
}

score_pressure() {
    local folder=$1 tag=$2 module=$3 out=$4 seed
    shift 4
    local -a args=(--label "$tag" --module "$module")
    for seed in "$@"; do
        args+=(--pair "$folder/selfplan/$seed" "$folder/$tag/$seed")
    done
    python3 -I "$p/granary_pairs.py" --balances "${args[@]}" \
        --positions "$out.csv" --sites "$out-sites.csv"
    python3 -I "$p/matched_spending.py" "${args[@]}" >"${out}_spend.csv"
    python3 -I "$p/building_pressure.py" --scores "$out.csv" \
        "$folder/selfplan" "$folder/$tag" >"${out}_sites.csv"
}
```

For the initial diagnostic, pass one `--game FOLDER` per seed to
`building_pressure.py`. The original runs on 600, 603, 605, 608,
609, 615 and High used `e99bef57a7` and `selfplan`. The rest reuse
the [coastal](CLASSIC_COASTAL_DEFENSE.md#reproduction) `breakwater`
games at `f1ac24a243`. This mixed historical sample is used only
to find problems.

For the windows use `e99bef57a7`. Take the start and end minutes
from the tables above, including the two extra sieges. Use
`at=$((start*60000))` and `cap=$((end*60))`. Run
`play_pressure "$work/saves" selfplan "$seed" "$seat" "$cap" "$at"`
once per map. It verifies each save against its own continuation.
Initialize `games=()` and call
`window_pressure "$group" "$tag" "$seed" "$seat" "$at" "$cap"`
for the following combinations, looping through the seeds first.

| Group | Seats | Tags |
| --- | --- | --- |
| fix | Repair | fixwatch fixfire fixguard fixfort pairfix |
| fix | Repair on 600, 605, 615 | fixwall |
| site | Construction | sitewatch sitefire sitehome nextsite siteroom sitewait safecampus safestudy safeplants safeyards siteheat yardsheat |
| rally | Relief | rallywatch rallyguard |
| patrol | Relief | patrolwatch patrolrelief |
| hold | 603 P1, 611 P2 | fixwatch fixguard safeyards guardyards |
| site | Construction on 600, 610, 615 | guardyards |
| combo | 605 P1, 615 P2 | safeyards guardyards |

```bash
python3 -I tools/classic_ai/territory_rows.py --deposits --withdrawals --fishing \
    "${games[@]}" >"$work/pilots.csv"
python3 -I "$p/building_pressure.py" "${games[@]}" >"$work/pilots_sites.csv"
audit=()
check_windows() {
    local group=$1 watch=$2 tag file seed
    shift 2
    for tag in "$@"; do
        for file in "$work/$group/$tag"/*/positions.csv; do
            seed=$(basename "$(dirname "$file")")
            audit+=(--audit "$work/$group/$watch/$seed" "$work/$group/$tag/$seed")
        done
    done
}
check_windows fix fixwatch fixfire fixfort fixwall pairfix fixguard
check_windows site sitewatch sitefire sitehome nextsite siteroom sitewait safecampus
check_windows rally rallywatch rallyguard
check_windows patrol patrolwatch patrolrelief
check_windows hold fixwatch fixguard
python3 -I "$p/building_pressure.py" "${audit[@]}" >"$work/decisions.csv"
for seed in 600 601 610 615 1323416794; do
    cmp "$work/site/siteheat/$seed/ticks" "$work/site/sitewatch/$seed/ticks"
    cmp "$work/site/yardsheat/$seed/ticks" "$work/site/safeyards/$seed/ticks"
done
```

For each of the pairs below use `c07361c585`. Call `play_pressure`
once with `selfplan` and once with the indicated tag. Use the same
seat, 9,000 seconds for Low and 5,400 for High. Omit the save time.
For example, to produce the release scores in a new directory run

```bash
for seed in {617..632}; do
    for tag in selfplan safeyards; do
        play_pressure "$work/fresh" "$tag" "$seed" "$((1+seed%2))" 9000
    done
done
score_pressure "$work/fresh" safeyards build.lua "$work/final" {617..632}
```

| Output prefix | Tag | Module | Seeds and seats |
| --- | --- | --- | --- |
| open | fixfire | civ.lua | Repair |
| guardpre | fixguard | civ.lua | Repair |
| reverse | fixguard | civ.lua | 600 P1, 605 P2 |
| sitepre | sitefire | build.lua | Construction |
| yardspre | safeyards | build.lua | Construction |
| final | safeyards | build.lua | 617–632 alternating P2, P1 |

The `_sites.csv` files are building pressure and casualty counts.
The separate `-sites.csv` files are general farm observations from
`granary_pairs.py` and are unused here.
