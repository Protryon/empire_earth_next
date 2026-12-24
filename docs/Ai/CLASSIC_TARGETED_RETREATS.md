# How many citizens should leave a raid?

**Keep the targeted withdrawals for large raids.** On standard Low
starts, they saved 1,089 citizens and 458 buildings. Collection
rose 13.2%. There were two fewer losses and one fewer win by the
150-minute limit. The AI can still lose heavily under sustained
pressure. In particular, [High starts](#starting-that-map-from-prehistoric)
with the playtest civilizations did worse overall. The experiments
below separate who should move, where they go and how quickly
soldiers can respond.

The [follow-up on destinations](CLASSIC_RETREAT_DESTINATIONS.md)
keeps these rules for selecting citizens. It redirects a large
group if the fallback sends it toward the raiders or across water
and a suitable drop site near town is available.

## Results on 16 fresh maps

The [64 rows](results/classic_retreat_validation.csv) compare the original
AI and targeted withdrawals in both starting positions on maps
360 through 375. Each map has a single Classic versus Classic
control game plus two games with one changed seat at a time. All
48 started in Prehistoric. We checked 458,254 communication ticks
for gaps and scanned the logs for script errors and exhausted
instruction budgets. All 135,247 ticks before the tested seat
reached Copper matched. That includes four positions that never
reached Copper. Eleven of 32 changed games matched throughout.

For each map we use the last 30-second sample shared by all three
games. Final outcomes and the raw `bronze_ms` in the CSV follow the
whole game. The age counts here use `epoch` at the shared sample.

| Measure | Seat one | Seat two | Both |
| --- | ---: | ---: | ---: |
| Wins / losses / time limits | 6/3/7 → 5/3/8 | 3/6/7 → 3/4/9 | 9/9/14 → 8/7/17 |
| Reached Bronze | 11 → 13 | 11 → 12 | 22 → 25 |
| Reached Dark | 9 → 11 | 10 → 10 | 19 → 21 |
| Land citizens lost | 2,035 → 1,404 | 1,779 → 1,321 | 3,814 → 2,725 |
| Credited on-map combat deaths | 1,812 → 1,140 | 1,554 → 1,053 | 3,366 → 2,193 |
| Within 12 tiles | 852 → 431 | 820 → 480 | 1,672 → 911 |
| From 13 to 24 tiles | 732 → 511 | 544 → 385 | 1,276 → 896 |
| At least 25 tiles out | 228 → 198 | 190 → 188 | 418 → 386 |
| Killed while moving | 1,257 → 820 | 1,116 → 733 | 2,373 → 1,553 |
| Sum of each position's worst minute | 285 → 190 | 266 → 190 | 551 → 380 |
| Fishing boats lost | 274 → 325 | 152 → 86 | 426 → 411 |
| Buildings lost | 1,042 → 889 | 897 → 592 | 1,939 → 1,481 |
| Soldiers lost | 2,216 → 2,283 | 2,400 → 2,400 | 4,616 → 4,683 |
| Replacement cost of those soldiers | 178,605 → 189,550 | 181,585 → 187,730 | 360,190 → 377,280 |
| Military exchange | +2,980 → +1,805 | −2,980 → −23,935 | 0 → −22,130 |
| Soldiers left | 800 → 861 | 745 → 751 | 1,545 → 1,612 |
| Army strength | 7,162,190 → 8,403,805 | 9,127,187 → 8,075,568 | 16,289,377 → 16,479,373 |
| Raids sent | 117 → 129 | 208 → 219 | 325 → 348 |
| Land workers left | 2,067 → 2,646 | 2,352 → 2,667 | 4,419 → 5,313 |
| Gathering, including boats | 2,117 → 2,569 | 2,247 → 2,715 | 4,364 → 5,284 |
| Resources gathered | 1,374,869 → 1,574,820 | 1,440,779 → 1,613,610 | 2,815,648 → 3,188,430 |
| Final five minutes | 75,021 → 94,244 | 78,532 → 94,119 | 153,553 → 188,363 |
| Net resource advantage | −89,130 → +130,309 | +89,130 → +372,778 | 0 → +503,087 |

**Citizen survival improved on both sides.** Combining the two seats
on each map, land losses fell on nine maps, rose on three and tied
on four. Dropping the largest saving, 225 on 370, still leaves 864
fewer land losses. The improvement was concentrated near town.
Removing 372 alone would change the 32 fewer distant deaths to three
more. The distance bands use the town at the time of death. Combat
credit uses the last attacker, which can sometimes be stale.

**More people stayed at work.** The militia and danger-zone orders
made 34,987 individual selections, down from 86,384. Repeat
withdrawals within 12 seconds fell from 50,694 to 18,725. Gather
orders interrupted within three seconds fell from 9,016 to 2,853.
Of 4,662 samples with a workforce from Copper on, the number with
at most a quarter gathering fell from 112 to 12. That improved on
11 maps and held steady on five. Collection rose on 12 maps and
fell on two. Without the best map for production, 368, the gain
was still 300,162. The [measurement notes](CLASSIC_WORKER_TESTS.md#reading-a-playtest)
explain how we count accepted orders and workers.

**Large retreats still happen.** Across entire games, including
time after the comparison cutoff, 596 decisions passed the group
and work limits. They found 31,664 eligible workers and selected
12,909. There were 248 orders for at least 20 workers and two
decisions where only the danger zone and army response were needed.
The 21 positions that reached Bronze in both games had five earlier
advances, one later and 15 ties. The median timing change was zero.

**The military tradeoff was uneven.** Exchange is the listed cost of
enemy soldiers lost minus our own. Net advantage compares both sides'
collection less listed prices of workers, military and support losses.
Building costs are excluded. Own worker losses cost 55,200 less, but
military losses cost 17,090 more. Seat two ended with 11.5% less
army strength. Removing 371 would turn the aggregate strength gain
into a loss of 810,484. The count of positions with fewer than five
soldiers at the shared cutoff fell from 11 to eight. At the 150-minute
limit on 370, seat two had 234 land workers and no soldiers. The
resource totals alone would miss that failure.

### What became of the three new time limits?

We [extended those three games](results/classic_retreat_extensions.csv)
to 180 minutes. Each rerun matched all 10,544 ticks through minute
150, along with 268,796 game and AI events in total. These were
the only changed outcomes. Only those three got extra time, so the
main comparison keeps the original limit.

| Map and tested seat | Original | Target at 180 minutes or end | Workers left | Soldiers left | Strength left | Opposing strength |
| --- | --- | --- | ---: | ---: | ---: | ---: |
| 370, two | Loss | Time limit | 232 | 26 | 134,188 | 2,399,292 |
| 371, one | Win | Win at 9,814.946 s | 232 | 163 | 5,515,954 | 0 |
| 371, two | Loss | Time limit | 237 | 32 | 196,966 | 1,535,443 |

The lost win was delayed. Both former losses still had functioning
economies, with 180 and 241 workers gathering including boats.
Both opponents had much stronger armies. On 370, the AI reached
the next age and rebuilt from zero soldiers but remained two
epochs behind.

## The cost of calling everyone home

On 20 of the 32 positions in the
[previous comparison](CLASSIC_TERRITORY_RELEASE.md), Classic issued
a successful withdrawal order for at least 20 workers after reaching
Copper. A single hit could stop most of a town. The militia could
order every eligible citizen within ten tiles to move, then the
economy could send people back to work and recall them again.
The temporary danger zone lasted 30 seconds.

We picked eight windows with large withdrawals to investigate that
behavior. The [order audit](results/classic_raid_exposure.csv) follows the
same control games with extra logging. All 6,251 communication ticks
and 76,221 ordinary game and AI events matched the originals over
the probes. We excluded the diagnostic lines and profiling.

* **190 orders selected workers 11,344 times.** Of those selections,
  8,712 were already moving and 8,086 repeated a militia withdrawal
  of the same citizen within 12 seconds. Orders can overlap. These
  counts measure repeated orders. They can include the same worker many times.
* **1,329 of 1,643 gathering selections** were outside both a four-tile
  circle around the hit and the estimated reach of the raiders.
  On 350 at 7,338.923 seconds, a single order recalled 81 people,
  including 72 gatherers outside both areas.
* **79 of 190 orders** were followed by friendly damage to at least
  one of the raiders within 12 seconds, 63 within four seconds.
  There were 16 explicit dispatches of covering troops and 14 of those
  windows had return fire. Towers and troops already fighting can
  also score hits. This does not tell us when relief will arrive.

On 344 the militia was only part of the problem. The danger zones
caused 1,906 further selections. A separate trace linked 1,864 to
warship fire and 23 to militia activity. The other 19 came from
zones already active at the save. A single hit can create both types
of zone on the same tile at the same time. We used the first zone
inserted, matching the order in which the script checks the list.
Of the naval selections, 1,514 came from hits within eight tiles of
town. A worker could be sent
straight back to the place under attack. The economy gave workers
1,507 gather orders followed by a danger-zone recall within three
seconds. Just seven of those recalls involved a recent hit on that
worker. There were no deliveries between the paired orders.

## Which workers leave

The `target` script in `6e9db75f5b` applies two changes from Copper
on, outside Deathmatch.

1. When the militia is outmatched and would withdraw at least 20
   citizens, pull the victim and workers within any known raider's
   weapon range plus two tiles, with a three-tile minimum. The usual
   exclusions for building and garrisoned workers still apply.
   Use the original group count for the army alert and keep the
   existing covering troops. Skip the individual check above
   12,000 worker and raider pairs to bound script cost.
2. For that withdrawal, recall active workers within four tiles of
   the hit for the next 30 seconds. Apply the same four tiles to
   naval hits within eight tiles of town. Other danger zones and
   existing saves without the new field use eight tiles. The economy
   still avoids new jobs within ten tiles of the hit.

The rule permits a large evacuation when many workers are exposed.
It leaves the decision to fight, the destination, and the choice of
new jobs unchanged. Range estimates do not predict movement, line
of sight or an approaching army.

## Short replays

The [44 rows](results/classic_targeted_retreats.csv) include one control
per window. The first three checks were 344, 350 and 351. We then
added 345, 349, 352, 353 and 355. Selection favored situations
where a change could help, so only the independent games measure
how often the policy pays off in ordinary play.

| Measure across the same eight windows | Control | Ring | Range | Target |
| --- | ---: | ---: | ---: | ---: |
| Land workers lost, all causes | 387 | 259 | 250 | 221 |
| Sum of worst minutes | 134 | 102 | 86 | 88 |
| Militia withdrawal selections | 12,087 | 2,914 | 4,244 | 4,027 |
| Danger-zone selections | 3,362 | 3,099 | 3,041 | 2,025 |
| Samples with at most a quarter gathering, out of 186 | 22 | 9 | 5 | 1 |
| Gatherer minutes | 8,218 | 10,772 | 10,271 | 10,841 |
| Resources gathered | 40,536 | 61,058 | 55,302 | 59,271 |
| Gathered in final five minutes | 19,077 | 30,093 | 25,708 | 28,610 |
| Land workers left | 1,185 | 1,300 | 1,271 | 1,272 |
| Gathering at cutoff, including boats | 923 | 867 | 999 | 1,000 |
| Boats lost | 57 | 62 | 64 | 65 |
| Soldiers lost | 146 | 194 | 166 | 168 |
| Buildings lost | 74 | 79 | 87 | 82 |
| Army strength | 312,305 | 366,684 | 364,882 | 369,357 |
| Military exchange | +7,800 | +7,730 | +6,225 | +6,940 |
| Net resource advantage | −93,891 | −68,468 | −75,975 | −70,689 |

Ring used four tiles around the hit for both the initial and
follow-up orders. Range used the victim and weapon reach for the
initial order. Target also changed the naval recalls near town.
Ring gave the largest total collection, but lost extra workers on
344 and 349. Target reduced deaths and increased collection in
each window. It still lost 80 people on 351, where Ring lost 23.
On the four maps with full group IDs, quick recalls across all
withdrawal reasons fell from 1,900 to 581. On 344 alone the
danger-zone count within three seconds of a gather order fell from
1,507 to 533.

We also revisited the [failed wall repair experiment](CLASSIC_OUTPOST_REPAIRS.md).
With the same limit on repair crews on both sides of the comparison
on 355, [targeted withdrawal](results/classic_retreat_stress.csv) reduced
land losses from 107 to 63 and increased collection from 10,098 to
11,210. Samples with at most 10% gathering fell from six to two.
Deaths beyond 24 tiles increased from four to 26. This is a stress
test of the withdrawal policy. The wall restriction remains a pilot.

## A coastal town under sustained attack

These [two windows](results/classic_retreat_playtest.csv) use the High
resource settings from the second playtest, seed 1627443. An AI
with normal fog and garrison costs plays the human civilization
against Classic in the second seat. Both windows branch from the
original AI's saves. Each measures a separate mid-game switch.
The simulation uses its own orders in the human seat.

### When the miners leave

| From 5,280 to 6,180 seconds | Land losses | Gathered | Soldiers left | Strength | Buildings lost |
| --- | ---: | ---: | ---: | ---: | ---: |
| Control | 38 | 13,304 | 20 | 36,285 | 15 |
| Target | 47 | 16,054 | 5 | 3,600 | 18 |
| Minimum | 45 | 16,135 | 9 | 8,280 | 17 |
| Spare | 40 | 15,338 | 9 | 10,665 | 17 |

When a resource needed to advance has no gatherers left, Classic
can release the reserve. At 5,917.172 seconds the control withdrew
33 citizens. At 5,917.913 it had 559 gold and nobody assigned to
mine gold. It released the reserve and accepted 26 individual train
orders that update, including support units. Target had 12 miners
on gold, 742 gold and 768 iron, short of the 1,320 of each needed
for Bronze. It kept the reserve and accepted no train orders in
that update. The games had already diverged. The trace establishes
what the spending check did, without proving the cause of every
death. Adding the trace matched 1,053 ticks in each window and
8,905 and 9,434 ordinary events, respectively.

Minimum allowed a requested land soldier through a blocked payment
when a recent home evacuation and a stronger enemy coincided with
fewer than four troops including the queue. It kept food for two
citizens, required an idle producer and allowed one recruit every
ten seconds while still short of the age payment. Spare also
required estimated income to cover that recruit by the time the
last resource for the advance was expected. Neither restored the
control's defense. Both remain experiments.

### Where survivors go

| From 6,900 to 7,800 seconds | Land losses | Killed by galleons within 12 tiles | Worst minute | Buildings lost | Gathered |
| --- | ---: | ---: | ---: | ---: | ---: |
| Control | 58 | 3 | 14 | 21 | 7,547 |
| Range | 202 | 143 | 53 | 37 | 9,165 |
| Target | 112 | 42 | 36 | 35 | 9,291 |
| Suspend | 120 | 52 | 37 | 33 | 9,139 |
| Inland | 112 | 46 | 28 | 33 | 9,033 |
| Keep jobs | 139 | 56 | 40 | 34 | 9,393 |
| Lookout | 94 | 30 | 21 | 34 | 9,073 |
| Elsewhere | 93 | 22 | 21 | 34 | 9,287 |
| Buffer | 99 | 31 | 17 | 31 | 8,870 |
| Stranded | 82 | 15 | 14 | 32 | 9,117 |

Of the 42 victims in Target, 34 had a danger-zone recall to
`(24,52)` as their last recorded command before contact. Five more
had a militia withdrawal to that same location. At death 32 were
idle. Looking only at their final action would hide how they got
there.

* Suspend stopped danger-zone recalls for 30 seconds after a ship
  hit a land unit near home. Inland instead tried a nearby, reachable
  and completed drop site away from danger. The first intervention
  came at 7,604.657 seconds, after orders had already gone out.
* Keep jobs and Lookout tested those same choices against an armed
  ship already within weapon range plus three tiles of town. They
  first intervened at 7,599.527 seconds. Simply leaving people
  where they were exposed more of them to shelling.
* Elsewhere checked the destination of both kinds of withdrawal
  against nearby warships. Buffer increased the margin from three
  to five tiles. Stranded used three and also took exposed, idle
  citizens near town along when sending a group inland. It left
  two idle victims of galleons near home, down from 32. The broader
  cost was still high. All these changes remain pilots.

The command reader requires the militia announcement to precede
the order without intervening messages. We moved the pilot's
destination diagnostic ahead of that announcement and reran the
last three tests. The tick streams and position tables matched
byte for byte. The CSV uses the corrected logs for order counts.


### Starting that map from Prehistoric

The [full game](results/classic_retreat_campaign.csv) used the same two
civilizations and settings as the windows above. The rows are five
readings of the same pair. Both scripts reached Copper at 3,177.103
seconds. All 3,751 ticks before the first difference matched. At
3,196.908 the new policy pulled three of 22 nearby citizens.

| Through 7,830 seconds | Control | Target |
| --- | ---: | ---: |
| Reached Bronze | No | 6,158.339 s |
| Land losses | 219 | 357 |
| Worst minute of combat deaths | 14 | 55 |
| Quick recalls | 702 | 107 |
| Soldiers lost | 170 | 125 |
| Buildings lost | 84 | 91 |
| Resources gathered | 69,165 | 77,662 |
| Military exchange | +1,195 | +4,530 |
| Net resource advantage | −56,993 | −52,556 |
| Land workers left | 202 | 170 |
| Gathering at cutoff | 80 | 114 |
| Army strength | 19,515 | 0 |

Despite the faster age and better exchange, this was a serious
defensive failure. Both armies were far weaker than the opponent,
which still had more than a million strength in each game.
Unlike the late switch from the 6,900-second save, the worst losses
came from a land assault. Between 7,500 and 7,800 seconds 91
citizens died in combat. For 78, the last accepted order before
contact was a militia withdrawal. Of those, 35 had been sent to
`(24,52)` and 33 to `(40,65)`. The command history shows what the
AI tried to do and does not establish whether a worker would have
survived by staying put.

### Three more High starts

The [three further games per policy](results/classic_retreat_holdout.csv)
used the same civilizations and settings as 1627443. The first two
pairs ran to 7,830 seconds. On 1627446 the original lost, so we
compare both positions through 7,140 seconds. All three Target
games reached the limit.

| Map | Land losses, change | Buildings lost, change | Collection, change | Workers left, change | Army strength, change |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1627444 | −10 | +3 | +6,744 | 0 | −673,323 |
| 1627445 | +50 | +29 | −33,091 | −103 | +121,405 |
| 1627446 | −40 | −28 | +370 | +42 | 0 |

Total land losses held at 351 and collection fell from 239,668
to 213,691. Two reached Bronze on each side. Target cut withdrawal
selections from 7,331 to 3,856 and eliminated all 24 samples with
at most a quarter gathering. Fewer interruptions alone did little
for the town on 1627445. Taken together with 1627443 these results
give no evidence of a general improvement on High.

## Reproducing the comparisons

Use Bash from the repository root. Start with the
[software setup](CLASSIC_REPLACEMENT_TESTS.md#software-and-starting-positions)
to get the temporary directory `trial`, the frozen `scripts` and
the shared data from `48145a4dbe`. Define `members` as the absolute
path to the `584845b47a` Linux release binary and `buildings` as
the path to `33962617ba`. The [worker test instructions](CLASSIC_WORKER_TESTS.md#longer-games-and-independent-openings)
give the fingerprints. The newer executable includes the IDs of
individual workers selected in group orders. Keep the same binary
on both sides of a comparison. Use the checkout for reports.

```bash
export EE_AI_EXP=deposits,spending
base="$trial/shore/classic_lua"  # 80fcb09bd5
work="$trial/retreats"
patches="$PWD/tools/classic_ai/pilots"
mkdir -p "$work"/{original,target}/classic_lua
original="$work/original/classic_lua"
target="$work/target/classic_lua"
git archive cb46d6fe47 data/ai/classic_lua | tar -x -C "$original" --strip-components=3
git show 6e9db75f5b:data/ai/classic_lua/militia.lua > "$target/militia.lua"
for helper in copper local_trial
do
    git show "cb46d6fe47:tools/classic_ai/$helper.py" > "$scripts/$helper.py"
done
```

### Fresh starts

Small Continental, Medium, Low, random civilizations, Prehistoric
starts, the usual Classic manifest with full knowledge and garrison
fill for both players, no cheats. These games use the same original
scripts in both seats. Only `militia.lua` changes on the tested side.

```bash
python3 -I "$scripts/local_bank.py" "$work/bank" --exe "$members" \
    --incumbent "$original" --candidate "$target" --seeds {360..375} \
    --seconds 9000 --random-civ --jobs 2
for n in {360..375}
do
    python3 -I "$scripts/local_duel.py" "$work/reverse/$n" --exe "$members" \
        --incumbent "$original" --candidate "$target" --candidate-seat 2 \
        --seconds 9000 --seed "$n" --random-civ
done
python3 -I tools/classic_ai/territory_rows.py --withdrawals \
    --bank target "$work/bank" --swap target "$work/reverse" \
    --seeds {360..375} > "$work/validation.csv"
cmp docs/Ai/results/classic_retreat_validation.csv "$work/validation.csv"
```

### Short tests and their controls

Use `local_duel.py` with the frozen opponent in `base` and the
original policy in the scored seat. First check that reloading the
save reproduces the rest of the game. Then use `local_trial.py`
to change only the scored seat until the specified absolute second.
For a cap, `end_ms` describes the whole underlying run. Compare the
rows through `last_sample_ms`, which is the same for both policies.

| Seed | Seat | Binary | Source limit, seconds | Requested save, seconds | Stop, seconds |
| --- | ---: | --- | ---: | ---: | ---: |
| 344 | 1 | members | 4800 | 3540 | 4440 |
| 345 | 1 | members | 6270 | 5550 | 6150 |
| 349 | 2 | buildings | 9000 | 8400 | 9000 |
| 350 | 2 | buildings | 9000 | 7170 | 7890 |
| 351 | 2 | members | 4860 | 4110 | 4710 |
| 352 | 2 | buildings | 9000 | 7800 | 8400 |
| 353 | 2 | members | 4560 | 3810 | 4410 |
| 355 | 1 | buildings | 9000 | 7170 | 7890 |
| 1627443 | 2 | members | 7830 | 5280 | 6180 |
| 1627443 | 2 | members | 7830 | 6900 | 7800 |

The [experimental changes](../../tools/classic_ai/pilots/withdrawals)
are kept outside the game scripts. Each line below constructs the
overlay in application order. The pilot named Shore predates the
work limit and the handling of an empty withdrawal in Target.
The Coast and Navy trials narrowed all naval recalls. Refuge kept
only danger-zone recalls that put the worker farther from the hit.

```bash
prepare_retreat() {
    local name=$1 source=$2 dir step
    shift 2
    dir="$work/$name"
    mkdir -p "$dir/classic_lua"
    if [[ $name != pay ]]
    then cp "$source/militia.lua" "$dir/classic_lua/"
    fi
    for step in "$@"
    do
        case "$step" in
            minimum|pay_trace) cp "$original/units.lua" "$dir/classic_lua/" ;;
        esac
        (cd "$dir" && git apply --no-index --whitespace=error "$patches/withdrawals/$step.patch")
    done
}
prepare_retreat ring "$original" ring
prepare_retreat range "$original" ring reach
prepare_retreat coast "$original" ring coast
prepare_retreat navy "$original" ring reach coast
prepare_retreat shore "$original" ring reach harbor
prepare_retreat refuge "$original" ring farther
prepare_retreat zones "$original" zone_trace
prepare_retreat probe "$original"
(cd "$work/probe" && git apply --no-index --whitespace=error "$patches/territory/withdrawal.patch")
prepare_retreat pay "$original" pay_trace
prepare_retreat paytarget "$target" pay_trace
prepare_retreat minimum "$target" minimum
prepare_retreat spare "$target" minimum spare
prepare_retreat suspend "$target" suspend
prepare_retreat inland "$target" suspend inland
prepare_retreat keep_jobs "$target" suspend lookout
prepare_retreat lookout "$target" suspend inland lookout
prepare_retreat elsewhere "$target" elsewhere
prepare_retreat buffer "$target" elsewhere buffer
prepare_retreat stranded "$target" elsewhere stranded
```

Run the following function once per row, in the table's column
order. Pass `"$members"` or `"$buildings"` as the third argument.
The High game creates both saves on the first call. The diagnostic
runs are excluded from the policy tables.

```bash
reports=()
retreat_window() {
    local n=$1 seat=$2 exe=$3 limit=$4 at=$5 stop=$6 name out
    local src="$work/source/$n"
    local settings=(--random-civ) saves=("$at"000) labels=(ring range target probe)
    case "$n" in
        344) labels+=(navy shore coast refuge zones) ;;
        345|349|350|355) labels+=(navy shore) ;;
        1627443)
            settings=(--resources high --opponent-civ "Byzantine Rome" --local-player-limits)
            saves=(5280000 6900000)
            if [[ $at == 5280 ]]
            then labels=(target minimum spare pay paytarget)
            else labels=(range target suspend inland keep_jobs lookout elsewhere buffer stranded)
            fi ;;
    esac
    if [[ ! -d "$src" ]]
    then
        python3 -I "$scripts/local_duel.py" "$src" --exe "$exe" --seed "$n" \
            --seconds "$limit" --incumbent "$base" --candidate "$original" \
            --candidate-seat "$seat" "${settings[@]}" --verify-save-at-ms "${saves[@]}"
    fi
    for name in "${labels[@]}"
    do
        out="$work/run/$name/$n-$at"
        python3 -I "$scripts/local_trial.py" "$out" --source "$src" --at-ms "$at"000 \
            --until-seconds "$stop" --exe "$exe" --incumbent "$base" --control "$original" \
            --candidate-seat "$seat" --candidate "$work/$name/classic_lua"
        case "$name" in
            probe) python3 -I tools/classic_ai/withdrawal_routes.py "$out/game.log" \
                --player "$seat" --group-response 20 ;;
            zones|pay|paytarget) ;;
            *) reports+=(--trial "$name" "$out") ;;
        esac
    done
}
retreat_window 344 1 "$members" 4800 3540 4440
retreat_window 345 1 "$members" 6270 5550 6150
retreat_window 349 2 "$buildings" 9000 8400 9000
retreat_window 350 2 "$buildings" 9000 7170 7890
retreat_window 351 2 "$members" 4860 4110 4710
retreat_window 352 2 "$buildings" 9000 7800 8400
retreat_window 353 2 "$members" 4560 3810 4410
retreat_window 355 1 "$buildings" 9000 7170 7890
python3 -I tools/classic_ai/territory_rows.py --withdrawals "${reports[@]}" > "$work/low.csv"
cmp docs/Ai/results/classic_targeted_retreats.csv "$work/low.csv"
reports=()
retreat_window 1627443 2 "$members" 7830 5280 6180
retreat_window 1627443 2 "$members" 7830 6900 7800
python3 -I tools/classic_ai/territory_rows.py --withdrawals "${reports[@]}" > "$work/high.csv"
cmp docs/Ai/results/classic_retreat_playtest.csv "$work/high.csv"
```

### Checks for the diagnostics and wall trial

Use the probe for `--group-response 20`. The [reader](CLASSIC_WORKER_TESTS.md#checking-the-response-to-a-large-withdrawal)
checks each roster and the raider fragments. For each probe compare
the complete `ticks` bytes to the same-length prefix of
`source/SEED/resume-SAVE_MS/ticks`. Count CT lines, excluding the
initial `LOADED` line. Use `extension_rows.events` to compare the
same prefix of game and AI events after removing `classic_lua
militia.path` and `classic_lua militia.foes` from the probe. The
zone and spending diagnostics use the same check, removing only
`classic_lua zone.` or `classic_lua reserve.`. Compare `paytarget`
to the Target replay. Match `zone.run` entries to the first
`zone.new` with the same time and coordinates. For the galleon
counts, use `worker_orders.py --player 2 --per-death`, limit `ms`
to the common sample, and count `d <= 12` with
`s07_renaissance_battleship_galleon` in `killer`.

For the [wall comparison](results/classic_retreat_stress.csv), give both
policies the same rejected wall patch, then rescore those two
continuations directly.

```bash
for variant in walls walls-target
do
    mkdir -p "$work/$variant/classic_lua"
    cp "$original/civ.lua" "$work/$variant/classic_lua/"
    (cd "$work/$variant" && git apply --no-index --whitespace=error "$patches/territory/wall_crew.patch")
done
cp "$target/militia.lua" "$work/walls-target/classic_lua/"
wall_trial() {
    local name=$1
    shift
    python3 -I "$scripts/local_trial.py" "$work/run/$name/355" --source "$work/source/355" \
        --at-ms 7170000 --exe "$buildings" --incumbent "$base" --control "$original" \
        --candidate-seat 1 --candidate "$work/$name/classic_lua" "$@"
}
wall_trial walls
wall_trial walls-target --until-seconds 8550
python3 -I - "$work" > "$work/stress.csv" <<'PY'
import csv, sys
from pathlib import Path
sys.path.insert(0, "tools/classic_ai")
import local_trial, local_bank, territory_rows

a, b = [Path(sys.argv[1]) / "run" / name / "355" for name in ("walls", "walls-target")]
pair = local_trial.score(a, b, 355, local_bank.exchange.prices())
rows = [territory_rows.describe(r, f / "game.log", 1, name, withdrawals=True)
        for r, f, name in zip(pair, (a, b), ("walls", "target"), strict=True)]
writer = csv.DictWriter(sys.stdout, fieldnames=rows[0], lineterminator="\n")
writer.writeheader()
writer.writerows(rows)
PY
cmp docs/Ai/results/classic_retreat_stress.csv "$work/stress.csv"
```

### Full High games

Use `source/1627443` from the short tests above for the first
control. Score the AI in the second seat. Only `militia.lua`
differs between versions in that seat.

```bash
mkdir -p "$work/all/classic_lua"
cp "$original"/*.lua "$work/all/classic_lua/"
cp "$target/militia.lua" "$work/all/classic_lua/"
high_game() {
    local n=$1 dir=$2 modules=$3
    python3 -I "$scripts/local_duel.py" "$dir/$n" --exe "$members" --seed "$n" \
        --seconds 7830 --incumbent "$base" --candidate "$modules" --candidate-seat 2 \
        --local-player-limits --resources high --opponent-civ "Byzantine Rome"
}
for n in {1627443..1627446}
do
    high_game "$n" "$work/high" "$work/all/classic_lua"
    if [[ $n != 1627443 ]]
    then high_game "$n" "$work/original-high" "$original"
    fi
done
python3 -I - "$work" <<'PY'
import csv, sys
from pathlib import Path
sys.path.insert(0, "tools/classic_ai")
import local_bank, territory_rows

work = Path(sys.argv[1])
prices = local_bank.exchange.prices()

def measure(seed, base, other, limits):
    for stop in limits:
        pair = local_bank.paired_folders(base, other, seed, prices, stop, candidate_seat=2)
        for name, record, folder in zip(("control", "target"), pair, (base, other), strict=True):
            yield territory_rows.describe(record, folder / "game.log", 2, name, withdrawals=True)

def save(filename, rows):
    with (work / filename).open("w") as f:
        writer = csv.DictWriter(f, fieldnames=rows[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)

save("campaign.csv", list(measure(1627443, work / "source/1627443", work / "high/1627443",
                                  (5280, 6180, 6900, 7800, 7830))))
save("holdout.csv", [row for n in range(1627444, 1627447)
                     for row in measure(n, work / "original-high" / str(n), work / "high" / str(n), (7830,))])
PY
cmp docs/Ai/results/classic_retreat_campaign.csv "$work/campaign.csv"
cmp docs/Ai/results/classic_retreat_holdout.csv "$work/holdout.csv"
```

### Longer games

Rerun each changed game that turned a decision into a time limit.
The extension check verifies the complete earlier tick and event
prefixes before reporting the final positions. The `result` and
the unprefixed position columns in this file refer to player one
even when `changed_seat` is 2.

```bash
for pair in 370-2 371-1 371-2
do
    n=${pair%-*}
    seat=${pair#*-}
    python3 -I "$scripts/local_duel.py" "$work/long-$seat/$n" --exe "$members" \
        --incumbent "$original" --candidate "$target" --candidate-seat "$seat" \
        --seconds 10800 --seed "$n" --random-civ
done
python3 -I - "$work" > "$work/extensions.csv" <<'PY'
import csv, sys
from pathlib import Path
sys.path.insert(0, "tools/classic_ai")
import extension_rows

work = Path(sys.argv[1])
rows = []
for seed, seat in ((370, 2), (371, 1), (371, 2)):
    first = work / "bank" / str(seed) / "candidate" if seat == 1 else work / "reverse" / str(seed)
    later = work / f"long-{seat}" / str(seed)
    rows.append(dict(changed_seat=seat, **extension_rows.describe(first, later, seed, "target")))
writer = csv.DictWriter(sys.stdout, fieldnames=rows[0], lineterminator="\n")
writer.writeheader()
writer.writerows(rows)
PY
cmp docs/Ai/results/classic_retreat_extensions.csv "$work/extensions.csv"
```
