# When a wall draws in the town's workforce

In the [two-seat comparison](CLASSIC_TERRITORY_RELEASE.md#which-maps-carried-the-result),
two maps accounted for the increase in distant worker deaths.
In seat two on 349, **77 of 99** such deaths followed repair
orders. Just four followed gathering orders. On 352, the town
sent extra workers to ten wall foundations in a single update.
Filling an empty job at a mine and sending help to a wall call
for different decisions.

## What the citizens were doing

These counts cover the full 150 minutes of the changed side's
two games. They use the last accepted order before first contact
in the fatal encounter. A later retreat can obscure the job if
we use only the last order before death. An assignment does
not establish that the citizen arrived or that the job caused
the death.

| Count | 349 | 352 |
| --- | ---: | ---: |
| On-map land citizens killed by the enemy | 123 | 192 |
| At least 25 tiles from town | 99 | 66 |
| Of those, no friendly soldier within ten tiles at death | 76 | 63 |
| Last job before contact was a repair | 77 | 25 |
| Repair target had been hit in the preceding 30 seconds | 68 | 3 |
| Last job was a move | 8 | 37 |
| Last job was gathering | 4 | 2 |

The distance and soldier counts describe the death site. They do
not measure cover along the route or when the order went out.
The repair check uses earlier hits on the exact target ID, even
when the citizen died somewhere else.

**349.** The 77 repair jobs led to 14 distinct targets. In 76
cases the town had already given at least one order to build or
repair that target. Five Bronze wall sections accounted for 41
victims and a gate for another 15. All 56 orders followed a hit
on the target in the last 30 seconds, 54 within a second.
The other 21 jobs were at hospitals (7), universities (7), a siege
factory (3), a settlement (2) and an archery range (2).

**352.** In incident 32, between 7,887,548 and 8,264,033 ms, 49
distant citizens died without a soldier close by. Their last orders
before contact were 23 repairs and 24 moves, including 23 militia
withdrawals. Two had no matching order. The town laid a wall at
7,974,017 ms and issued ten repairs at 8,000,693 ms. A state dump
at 8,001,000 ms showed ten Bronze wall sections at one hit point
each, on x = 88, y = 62 through 71. Twenty of the 49 victims had
one of those jobs before contact. Looking only for recent damage
would have missed all 20.

### How we identified the buildings

The [order reader](../../tools/classic_ai/worker_orders.py) attaches
the building ID, number of prior orders, time since the preceding
hit and any later loss of that ID to each casualty's `site`.
A missing loss record leaves the class and fate unknown. Replacement
buildings on the same tile can have different IDs.

On 349 the wall IDs were 33555857, 33555858, 33555859, 33555860
and 33555872, and the gate was 33555893. The loss log identified
33555859. A dump at the 6,000,000 ms checkpoint identified the
other sections as type 468 and the gate as 454. The order to build
33558456 used class 60, a university. On 352 the ten wall IDs were
33557082 through 33557091. The dump checks matched the source
for 35 and 245 communication ticks respectively.

## Sending fewer extra repairers

Every 31 seconds the civilization manager can send a spare idle
citizen to each non-farm building below 80% health. This includes
unfinished buildings. The nearest reachable idle worker may still
be a long walk away. The following tests change only this call.
The original wall order and the separate 120-second check for
builders remain in place.

- **Walls** waits on a wall or gate beyond 24 tiles from town
  while `R.enemy_near` detects enemy influence. This includes
  both foundations and completed sections. The check uses the
  game's area of influence and does not require a hit.
- **Threat** waits on any unfinished building beyond 24 tiles
  under the same influence condition.
- **Staffed** waits on an unfinished building beyond 24 tiles
  while a citizen is already building it.
- **Outpost** repeats the [broader check for danger and cover](CLASSIC_TERRITORY.md#repairs-during-an-attack)
  along the route and at the job site.

The first three rules apply from Copper onward outside Deathmatch.
All results below are [paired replays](results/classic_outpost_repairs.csv)
of seat two, from minute 100 on 349 and minute 130 on 352 through
minute 150. All ten games reached the time limit. The last column
counts resources collected in the final five minutes.

| Map | Policy | Land losses | Distant combat deaths | Buildings lost | Citizens and boats gathering at end | Gathered | Last five minutes |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 349 | Control | 141 | 92 | 75 | 241 | 54,128 | 4,578 |
| 349 | Walls | 71 | 29 | 69 | 233 | 59,842 | 2,997 |
| 349 | Threat | 107 | 67 | 44 | 160 | 58,889 | 3,101 |
| 349 | Staffed | 93 | 40 | 37 | 152 | 61,720 | 2,858 |
| 349 | Outpost | 72 | 19 | 66 | 241 | 48,665 | 3,658 |
| 352 | Control | 135 | 55 | 20 | 172 | 23,978 | 6,861 |
| 352 | Walls | 85 | 36 | 19 | 104 | 24,664 | 5,766 |
| 352 | Threat | 88 | 35 | 17 | 135 | 24,759 | 5,861 |
| 352 | Staffed | 139 | 78 | 16 | 239 | 21,091 | 4,171 |
| 352 | Outpost | 95 | 31 | 18 | 101 | 20,883 | 4,322 |

### What changed on the two walls

| Map | Repair orders to the IDs above | Distinct recipients | Distant deaths after that job |
| --- | ---: | ---: | ---: |
| 349 | 115 → 0 | 107 → 0 | 56 → 0 |
| 352 | 91 → 8 | 83 → 8 | 20 → 0 |

In each comparison the first deferred order preceded the first
different communication tick. On 349 the scripts agreed for
1,260 checks before diverging at 7,078,946 ms, and on 352 for
234 before diverging at 8,001,491 ms. On 352 both versions
placed the same wall before this happened.

Together the Walls replays lost 120 fewer land citizens and
seven fewer buildings, and gathered 6,400 more. They collected
2,676 less over the last five minutes. On 349 the town ended
with only 18 soldiers against 128. On 352 it had five against 53,
and only 104 citizens and boats were working. The broader
Outpost rule cost income on both maps. These are two cases
chosen because we had already seen large losses.

## Checking the rule on two more maps

**Keep the existing repair behavior.** The [two follow-ups](results/classic_wall_repairs.csv)
cost 123 extra land citizens. That erased the saving of 120 in
the original two cases. Across all four windows there were 122
fewer distant combat deaths and 136 more within 12 tiles of town.
Classic lost ten fewer buildings and gathered 3,975 more overall,
but gathered 4,012 less over the four final five-minute intervals.
The windows differ in length and were chosen for particular
problems, so these totals describe the cases only.

We looked for more games in the [32 positions](CLASSIC_TERRITORY_RELEASE.md)
with repeated repairs of damaged walls. For this selection we could
identify only walls and gates with a recorded loss beyond 24 tiles.
Apart from 349, two positions had at least ten accepted repairs to
such targets within 30 seconds of a hit. On 350, seat two had 16
of these orders, and on 355, seat one had 21. In the final 30½
minutes those counts were seven and 12. We replayed those minutes
from [verified saves](CLASSIC_SAVE_SCHEDULING.md#longer-replays)
against the same opponent. All four runs reached minute 150.

| Map | Policy | Land losses | Deaths within 12 | Deaths beyond 24 | Buildings lost | Soldiers left | Gathering at end | Gathered | Last five minutes |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 350 | Control | 52 | 3 | 26 | 35 | 22 | 19 | 12,546 | 1,294 |
| 350 | Walls | 76 | 27 | 25 | 31 | 17 | 8 | 12,475 | 1,223 |
| 355 | Control | 66 | 17 | 45 | 8 | 26 | 102 | 13,809 | 2,494 |
| 355 | Walls | 165 | 127 | 6 | 9 | 6 | 43 | 11,455 | 1,229 |

**350.** After 1,789 matching checks, the first difference was at
a completed Bronze gate 27 tiles from town. At 8,700,425 ms the
control sent a worker to gate 33555750. The test declined to do
so. This was its only recorded deferral. The control sent seven
repair orders in all. The gate fell at 8,818,757 ms in the test
and 8,995,742 ms in the control, almost three minutes later.
A gate can buy time even when it is outside the protected area.
The replay does not establish that individual attackers entered
through that gap.

**355.** After three matching checks, Walls first declined help
to sections 16779947 and 16779948 at 7,173,224 ms. Both remained
unfinished at loss in both games. The rule deferred 238 jobs
across the map. Distant deaths fell by 39, yet the worst minute
went from seven combat deaths to 30. Of the latter, 28 workers
were moving. The opponent ended with 67 soldiers to our six.
This case gives no reason to attribute the reversal to a single
breach.

### When the surviving workers stop gathering

At 8,159,894 ms the militia sent 195 citizens to (26,54).
The next sample on 355 had 210 land workers, no fishing boats,
one gatherer, eight idle workers and no one on the 39 completed
farms. At the same instant the control had 128 gathering, with
32 staffed farms. An idle count alone missed the loss of production.

For a repeatable check, take samples from Copper onward with at
least 50 land workers. Flag a sample when at most 10% of all
workers including boats have gathering orders. The two thresholds
are for diagnosis only. Consecutive samples tell us how often
we observed low activity, not what happened between samples.

- On 355 the test had two runs of six flagged samples each, starting
  at 8,070,005 and 8,610,023 ms. The intervals ending at those
  twelve samples yielded 172 resources against 2,157 in the control.
  At nine of the twelve a militia move of at least 50 workers had
  been accepted in the previous 30 seconds.
- On 350, Walls had three flagged samples, the last three in the
  game. Across the two follow-ups the control had zero of 124,
  the changed policy 15 of 124. Neither version had any on 349 or
  352 in the 142 samples from the first two windows.
- In the full [two-seat comparison](results/classic_territory_release.csv)
  through the matched cutoffs, the original had four such samples
  out of 4,568 eligible and the selected AI had one out of 4,620.
  All five were on 344, seat one. These samples are correlated.
  The 355 wall test is an unusually severe failure.

To inspect another playtest, run
`python3 -I tools/classic_ai/recovery.py ~/game-2.log --player 2 --low-gathering 10`.
The option returns all Copper and later samples at or below
that percentage with at least one living worker. Filter `land >= 50`
to reproduce the comparison and set `--through-ms` to the row's
`last_sample_ms`. For the large withdrawals, match the same player's
`militia run` to the next accepted move at the same time with the
same count, allowing only the selection fragments between them.
A mass withdrawal may be necessary when the army is gone. The
next question is whether the workers can return to safe jobs
before another retreat gathers them all together.

## Reproducing the tests

Use the [fishing test setup](CLASSIC_FISHING_UPGRADES.md#reproducing-the-reports)
for `scripts`, `trial`, `base` and `fleet`. Keep
`EE_AI_EXP=deposits,spending`. For the first two positions, use
`exe` built from `584845b47a` to get group and worker IDs in the
log. Against the original comparison, the two runs each matched
all 10,544 communication ticks. They also matched 95,642 and
74,787 game and AI events respectively after excluding profiling,
save messages and the new ID and group trace data.

Create overrides containing only `civ.lua`. All the other modules
come from the original candidate on that seat. Run the focused
checks in Lua 5.5.

```bash
patches="$PWD/tools/classic_ai/pilots/territory"
work="$trial/wall-help"
mkdir -p "$work"
for variant in walls/wall_crew threat/foundation_threat staffed/foundation_staffed outpost/outpost_trial
do
    overlay="$work/${variant%/*}"
    mkdir -p "$overlay/classic_lua"
    cp "$fleet/civ.lua" "$overlay/classic_lua/"
    (cd "$overlay" && git apply --no-index "$patches/${variant#*/}.patch")
done
lua "$patches/foundation_tests.lua" "$work"/{threat,staffed,walls}/classic_lua/civ.lua
```

The helper below plays from Prehistoric and verifies the reload
before branching. Pass the original candidate as the fourth argument.
The control is the verified continuation of that same seat. All
these games use Small Continental, Low resources, Medium difficulty
and the ordinary Classic manifest.

```bash
compare_repairs() {
    local seed=$1 seat=$2 at=$3 original=$4 name out
    shift 4
    local src="$work/source/$seed"
    python3 -I "$scripts/local_duel.py" "$src" --seed "$seed" --seconds 9000 \
        --random-civ --exe "$exe" --candidate-seat "$seat" --incumbent "$base" \
        --candidate "$original" --verify-save-at-ms "$at"
    for name in "$@"
    do
        out="$work/test-$name/$seed"
        python3 -I "$scripts/local_trial.py" "$out" --source "$src" --at-ms "$at" \
            --exe "$exe" --candidate-seat "$seat" --incumbent "$base" \
            --control "$original" --candidate "$work/$name/classic_lua"
        reports+=(--trial "$name" "$out")
    done
}
reports=()
compare_repairs 349 2 6000000 "$fleet" walls threat staffed outpost
compare_repairs 352 2 7800000 "$fleet" walls threat staffed outpost
python3 -I tools/classic_ai/territory_rows.py "${reports[@]}" > "$work/first.csv"
cmp docs/Ai/results/classic_outpost_repairs.csv "$work/first.csv"
for seed in 349 352
do
    python3 -I tools/classic_ai/worker_orders.py "$work/source/$seed/game.log" \
        --player 2 --per-death > "$work/jobs-$seed.json"
done
```

The saves occurred at 6,000,791 and 7,800,566 ms. The reloads
matched 3,508 and 1,403 ticks through 9,000,131 ms. To inspect the
site counts, keep casualties with `d >= 25` and
`before_contact.action == "repair"`. For damage, check
`site.previous_hit_age_ms` against the interval in milliseconds.
For dispatch counts, filter each resumed `game.log` to `p2 next
next.cmd repair` with `result=ok` and `a` in the wall IDs above.
Count distinct `first` values for recipients. All those orders
selected one worker each. The trace of a rejected order or a
`wall.wait` decision does not count as an order.

For the two follow-ups, use `exe` built from `33962617ba` and
the [fixed scripts](CLASSIC_SAVE_SCHEDULING.md#reproducing-the-check)
as `fixed`. Reuse `compare_repairs` and the Walls override above.

```bash
reports=()
compare_repairs 350 2 7170000 "$fixed" walls
compare_repairs 355 1 7170000 "$fixed" walls
python3 -I tools/classic_ai/territory_rows.py "${reports[@]}" > "$work/followup.csv"
cmp docs/Ai/results/classic_wall_repairs.csv "$work/followup.csv"
```
