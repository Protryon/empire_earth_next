# Healing wounded guards between raids

The first question was whether a guard ordered to a hospital actually
recovered. On five maps the first eligible guards had 238 HP between
them. About two minutes later they had 607 HP with a visit and 250
without one. Three soldiers healed fully. Two had already moved on.
The separate question is whether the town could still fight when
needed.

## Who can go

Use the town's reserve group when it has arrived on defense and has
at least three members. The town must be quiet with no main attack
assembling. Check on a reserve update, about every five game seconds
from Copper, outside Deathmatch and within the script budget.

* Consider completed friendly hospitals within 12 tiles of town.
  Exclude known danger and visible armed enemies within eight tiles.
* A guard must be alive, ours, mobile, idle, outside a building and
  within ten tiles of town. Skip obsolete units, artillery, siege,
  soldiers already committed and guards on a visit.
* Choose the lowest health fraction below 90% whose nearest safe
  hospital is more than four and at most fourteen tiles away. Check
  reachability and known tower danger on the route.
* Send one guard per check with a normal move. Leave it in the group.
  Defenders can still answer a call while treatment is in progress.
  Do not order other soldiers to wait for the patient.

Visits end at 90% HP, after two minutes or if the patient or
hospital is lost. A new hit can make a recovered soldier eligible
again. Nothing here decides to build a hospital, withdraw a unit from
combat or change army production.

## Observing the same wounded soldier

On each save, the monitoring script (`fieldoffer`) used the same
eligibility calculations but issued no order. Its ticks had to
match the [army ID fix](CLASSIC_ARMY_IDS.md) on its own. Both
versions then recorded the first eligible unit, hospital, tile,
health and distance. We rejected pairs if those details differed.
Later patient lists can differ as the games change.

The [patient records](results/classic_pressure_field_care.csv) sample at
the first check after 30, 60 and 120 seconds, even if the visit
ended. `d` is squared tile distance. Each recorded move must have a
matching accepted single-unit move on that seat, at that time, to
the exact hospital coordinates.

| Map and seat | Starting HP | Untreated at 120 s | Visit at 120 s | Action with visit |
| --- | ---: | ---: | ---: | --- |
| 636 P2 | 5 / 155 | 5 | 155 | Idle |
| 647 P1 | 46 / 155 | 58 | 62 | Moving |
| 649 P1 | 1 / 85 | 1 | 85 | Idle |
| 659 P1 | 183 / 258 | 183 | 203 | Moving |
| 677 P2 | 3 / 102 | 3 | 102 | Idle |

In the [five continuations](results/classic_pressure_field.csv), the treated
side made 33 visits. 32 patients came within four tiles and 23
reached the health threshold before timeout. These are visits,
including three repeat visits. A visit's HP change can include
damage and other healing. Only the first-patient comparison holds
the soldier and starting conditions fixed.

Land citizen deaths went from 42 to 40, boats lost from 11 to five,
soldiers lost from 193 to 200 and buildings lost from 45 to 50. The
final armies were 350 versus 155 and 343 versus 155. Deposits rose
from 120,170 to 125,238. Military exchange rose from +3,515 to +4,940.
These saves specifically contain eligible patients.

## Earlier attempts

* [Seven windows](results/classic_pressure_guards.csv) tested sending one
  guard at a time as far as a hospital 24 tiles from town. On 635
  the defense group called its guard back. The wider rule ended
  with 479 soldiers against the control's 543 and lost 35 more.
* [Four of the windows](results/classic_pressure_ward.csv) tested shorter
  trips and allowing several visits in progress. On 649 the
  [monitor](results/classic_pressure_ward_care.csv) restarted 25 visits
  while a soldier was still booked. The group stored 16778368
  and the soldier now answered to 16778434. The same mismatch
  also affected ordinary army orders. The fix periodically
  refreshes group IDs. Visits additionally check the current unit
  ID before giving an order.
* [Six more windows](results/classic_pressure_stamp.csv) used timed HP
  observations. [Only 677](results/classic_pressure_stamp_care.csv) had
  an eligible patient. Its results prompted the five comparisons
  above using the corrected IDs. None of the five restarted a
  pending visit.

## Whole games

[Four initial games](results/classic_pressure_carepre.csv) used maps with
hospitals. Guards went for treatment on just 682 and 692. They
made [23 visits](results/classic_pressure_carepre_care.csv), 15 of which
reached 90% health. Three were still in progress at the cutoff.
On 692 the town lost 25 more land citizens and 18 more soldiers.
It ended with 26 fewer soldiers but faced 73 fewer. Across all four
maps deposits fell 1.4% and land citizen deaths rose from 213 to 237.

The next 16 maps used `homecare`, the version without the timed
samples. It also checks ownership of the site. Replaying it on the
five saves gave identical ticks to `fieldcare`. The new games ran
with the upgraded group fix in both seats, before the storage
change. Each pair ran for 150 game minutes or to a decision.
We score the earlier common sample for each pair.

[Five seats](results/classic_pressure_fleetcare_care.csv) sent guards on 42
visits. 35 came within four tiles, 23 reached the health threshold,
18 timed out and one patient was lost. The other eleven seats never
sent a guard. Compare [all 16 games](results/classic_pressure_fleetcare.csv).
The controls are scored against this treatment's cutoff, which can
differ from the [construction experiment](CLASSIC_FOUNDATIONS.md).

| Measure | Control | Visits |
| --- | ---: | ---: |
| Land citizens / boats lost | 1,310 / 190 | 1,291 / 178 |
| Soldiers / buildings lost | 2,931 / 818 | 2,961 / 813 |
| Workers | 2,038 | 2,043 |
| Army / opposing army | 833 / 489 | 894 / 535 |
| Deposits | 1,662,837 | 1,667,649 |
| Military exchange | −10,325 | −10,555 |
| Net advantage | +238,127 | +246,428 |
| Bronze / Dark / Middle | 13 / 13 / 12 | 13 / 13 / 12 |
| Won / lost / capped | 0 / 3 / 13 | 0 / 3 / 13 |

On 699, three visits coincided with 21 fewer land civilian deaths.
That one map accounts for the civilian improvement. The army on
709 lost 30 more soldiers. The consistent result so far is that
the selected guard recovered more health. Broad military benefits
remain uncertain.

## Sixteen starts after the construction fix

Both players used [footprint checks](CLASSIC_FOUNDATIONS.md)
on 713–728. The [changed seats](results/classic_pressure_rivercare.csv)
made [75 visits](results/classic_pressure_rivercare_care.csv) on nine maps.
Of 62 distinct patients, some returned after a new injury. There
were 64 visits within four tiles and 40 recoveries to 90% or more.
Thirty visits timed out, three guards died during the visit and
two visits were open at the cutoff.

| Measure | Control | Visits |
| --- | ---: | ---: |
| Land citizens / boats lost | 1,235 / 157 | 1,256 / 147 |
| Soldiers / buildings lost | 2,976 / 578 | 2,814 / 541 |
| Workers | 1,874 | 1,888 |
| Army / opposing army | 711 / 890 | 716 / 813 |
| Deposits | 1,567,465 | 1,580,042 |
| Military exchange | −9,225 | −9,615 |
| Net advantage | −56,186 | −46,018 |
| Bronze / Dark / Middle | 13 / 11 / 11 | 13 / 11 / 11 |
| Won / lost / capped | 0 / 2 / 14 | 0 / 2 / 14 |

The loss of 62 extra land citizens on 717 outweighs the
improvements on 722 and several other maps. The first patient
on 717 left after minute 105 with 48 of 85 HP. None of the checks
found it near the hospital before timeout. The large civilian loss came after minute 130.
The time gap makes it difficult to tie that loss directly to
the guard's trip. We tested a lower admission threshold to
reduce movement by lightly wounded guards.

All seven seats without a visit had identical ticks from start
to finish. Across the two separate sets of 16, land losses
totaled 2,545 without visits and 2,547 with them. Boat losses
fell by 22 and military losses by 132. The groups used different
versions of Classic and the results include a lot of late
variation. The combined totals are descriptive.

### Treating only guards at half health or lower

On 714, 717, 719 and 720 the more restrictive `criticalcare`
[reached the hospital](results/classic_pressure_critics_care.csv) on
all 19 visits. Twelve reached the health threshold. All four
[games](results/classic_pressure_critics.csv) still reached Bronze.
Compared with no treatment, the AI lost eight more land citizens,
nine fewer boats and 29 fewer soldiers. It lost 57 more buildings
and had 49 fewer workers at the cutoff. On 717 the extra civilian
deaths disappeared, but the two other costly setbacks on 714
and 719 argue against choosing a rule for this one map.

Use `homecare` as the default. The matched recoveries, the ability
to call up a patient and the two sets of complete games support
using existing hospitals between raids. The results do not
establish that Classic wins more or that building more hospitals
would help.


## Reproduction

Start with the [duel setup](CLASSIC_BUILDING_PRESSURE.md#reproduction)
and [window and pair functions](CLASSIC_REPAIRS_AND_STORAGE.md#reproduction).
Use a new work directory. Set `exe` to the listed release simulator
for each group. All short trials use continuations that reproduced
the original Prehistoric game from the save.

```bash
games=()
wide() { play_window care "$@" clinicwatch guardrest; }
short() { play_window care "$@" wardwatch wardline; }
sample() { play_window care "$@" wardstampwatch wardstamp; }
corrected() {
    play_window care "$@" keepup fieldoffer fieldcare homecare
    cmp "$work/care"/{fieldoffer,keepup}/"$1/ticks"
    cmp "$work/care"/{fieldcare,homecare}/"$1/ticks"
}
# f10cf52b72
set_base d75ce8945f
wide 635 2 138 150
for version in wide short corrected; do
    "$version" 636 2 101 119
    "$version" 647 1 105 124
done

# d4fec742cd
set_base f6357610ca
for version in wide short corrected; do
    "$version" 649 1 73 92
    "$version" 659 1 125 144
done
wide 657 2 108 127
wide 660 2 62 81
play_window care 649 1 73 92 clinicidwatch

# ff7724b1a5
sample 671 2 67 93
sample 673 2 62 88
sample 674 1 77 103

# 414ed5236a
sample 668 1 69 100
sample 677 2 69 100
sample 679 2 86 117
corrected 677 2 69 100

python3 -I tools/classic_ai/territory_rows.py --deposits --withdrawals --fishing "${games[@]}"
d=$work/care
cmp_visits() {
    local old=$1 new=$2 seed
    shift 2
    local -a opts=()
    if [[ $old == fieldoffer ]]; then opts+=(--base "$d/keepup"); fi
    for seed in "$@"; do
        opts+=(--pair "$d/$old/$seed" "$d/$new/$seed")
    done
    python3 -I "$p/guard_care.py" "${opts[@]}"
}
cmp_visits wardwatch wardline 636 647 649 659
cmp_visits wardstampwatch wardstamp 668 671 673 674 677 679
cmp_visits fieldoffer fieldcare 636 647 649 659 677
python3 -I "$p/window_pairs.py" --module army.lua --base "$d/keepup" \
    "$d/fieldcare"/{636,647,649,659,677}

whole_game_visits() {
    local label=$1 control=$2 version=$3 tag seed
    local bank=$work/$label
    for seed in "${seeds[@]}"; do
        for tag in "$control" "$version"; do
            play_pressure "$bank" "$tag" "$seed" "$((1+seed%2))" 9000
        done
    done
    score_pair "$bank" "$control" "$version" "$label" --module army.lua
    python3 -I "$p/guard_care.py" --scores "$work/$label.csv" "$bank/$control" "$bank/$version"
}
# ff7724b1a5
seeds=(682 687 690 692)
whole_game_visits carepre keepup fieldcare

# be85afd5a3
runner=$work/be
mkdir "$runner"
git archive be85afd5a3 data/ai data/db data/lang tools | tar -xf - -C "$runner"
set_base 3ffe3aa346
seeds=({697..712})
whole_game_visits fleetcare selfplan homecare

# d5087a365e, same runner
set_base 35237ed6f4
seeds=({713..728})
bank=$work/river
for seed in "${seeds[@]}"; do
    seat=$((1+seed%2))
    play_pressure "$bank" selfplan "$seed" "$seat" 9000 2700000
    play_pressure "$bank" homecare "$seed" "$seat" 9000
done
score_pair "$bank" selfplan homecare rivercare --module army.lua
python3 -I "$p/guard_care.py" --scores "$work/rivercare.csv" "$bank/selfplan" "$bank/homecare"

seeds=(714 717 719 720)
for seed in "${seeds[@]}"; do
    play_pressure "$bank" criticalcare "$seed" "$((1+seed%2))" 9000
done
score_pair "$bank" selfplan criticalcare critics --module army.lua
python3 -I "$p/guard_care.py" --scores "$work/critics.csv" "$bank/selfplan" "$bank/criticalcare"

for spec in "714 1 5600 4890000" "717 2 6910 6340000" \
    "719 2 3830 3270000" "720 1 6550 5910000"; do
    read -r seed seat cap at <<< "$spec"
    play_pressure "$work/check" homecare "$seed" "$seat" "$cap" "$at"
    test -s "$work/check/homecare/$seed/resume-$at/verified.json"
done
```

The [guard fixture](../../tools/classic_ai/hospital_guard_tests.lua)
checks ownership, HP, danger, town threats, group commitments, upgrades,
the nearest site, failed moves and cleanup. Pass the path to the
prepared `homecare/classic_lua/army.lua`. The
[report tests](../../tools/classic_ai/pilots/recovery/guard_care_tests.py)
check timing, move receipts, restarts and paired cutoffs.
