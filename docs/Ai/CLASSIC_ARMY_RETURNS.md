# Getting an attacking army home

A town attack has two separate decisions. The army controller
decides when to break off. The group controller then moves the
soldiers home. These tests change only that second decision.
The route used on the way to the attack is unchanged.

## How many soldiers die after the order?

The [earlier guard study](CLASSIC_GUARD_RANGE.md) found higher
military losses during town attacks, alongside more enemy
citizens killed and more buildings destroyed. The
[party reader](../../tools/classic_ai/pilots/recovery/raid_parties.py)
now accepts `--returns`. It counts hits and kills credited to
a departing soldier before and after the first retreat order.
It follows unit upgrades and requires a matching final hit.
A shot in flight can still kill after a withdrawal starts.
`lost_moving` is the goal at death. It does not prove that
a soldier was moving.

| 32 starts with the full guard search | [Town attacks](results/classic_pressure_pushreturn.csv) | [Raids](results/classic_pressure_raidreturn.csv) |
|---|---:|---:|
| Parties | 29 | 282 |
| Parties ordered back | 24 | 238 |
| Soldiers sent | 987 | 6,930 |
| Soldiers killed on mission | 343 | 704 |
| Killed after the order | 57 | 172 |
| Of those, killed within ten seconds | 20 | 92 |
| With a move goal | 52 | 160 |
| Killed by guard towers | 8 | 74 |
| Replacement cost on the way back | 3,660 | 12,000 |
| Enemy soldiers killed on the way back | 16 | 33 |
| Their replacement cost | 1,050 | 2,415 |

These are exposures per mission. A soldier can go out more
than once. A town attack normally disbands when the group
center arrives. A raid can disband on the way back, so its
record ends earlier. The files also give the figures for the
previous guard rule. The four withdrawals selected first
accounted for 35 of 57 return deaths,
including 19 in one retreat.

## Changing the return order

On 937 at 6,782,831 ms player two called off a town attack.
Of 38 soldiers sent, the 28 still present received a move
to (70, 66). The home point was (50, 26). About a minute later,
12 survivors were sent to (70, 50) after a move toward
(54, 52). Most deaths on the way back were to troops.
The last order was to (50, 26). Nine made it back.

The ordinary controller gets waypoints from `ai.route` to
avoid remembered defences. It aims each land move at most
14 tiles ahead. The [short legs](../../tools/classic_ai/pilots/recovery/returnleg.patch)
trial keeps the 14-tile moves but always aims toward home.
The [single destination](../../tools/classic_ai/pilots/recovery/returntown.patch)
trial gives the simulation the final destination each time.
Both use the simulation's ordinary movement and leave
the forced retreat in effect. Two more tests keep the
waypoints, either letting the troops [fight on the way](../../tools/classic_ai/pilots/recovery/returnfight.patch)
or [holding formation](../../tools/classic_ai/pilots/recovery/returnpack.patch).

On 937 the short legs brought 25 home and a single destination
brought 24. Holding formation brought seven home. Allowing
combat killed eight pursuing soldiers but lost all 28.
In another battle on 930, allowing combat killed 11 additional
citizens. That group was still fighting at the cutoff.

### Replaying the same withdrawal

We captured saves before each attack, with the full
guard search in the tested seat. All first withdrawals
start with the same party size, at the same time, in every
branch of a given test. The two 937 saves cover separate
battles. Use the first departure in each window. A faster
return can create time for a new attack.

| First four withdrawals | Own dead after order | Opposing soldiers killed | Own replacement cost | Enemy replacement cost |
|---|---:|---:|---:|---:|
| Normal | 35 | 4 | 2,160 | 240 |
| Short legs | 15 | 1 | 960 | 70 |
| Single destination | 11 | 0 | 720 | 0 |
| Fight on the way | 55 | 35 | 3,500 | 2,800 |
| Formation | 35 | 7 | 2,205 | 420 |

See [three battles](results/classic_pressure_retpass_returns.csv)
and [the other attack on 937](results/classic_pressure_retshort_returns.csv).
The corresponding [three games](results/classic_pressure_retpass.csv)
and [earlier window](results/classic_pressure_retshort.csv)
include both towns. One group fighting on the way had
yet to disband. Its losses can still rise.

In [five more withdrawals](results/classic_pressure_retfresh_returns.csv)
short legs cost four soldiers and the usual waypoints cost
12. A single destination cost 15. On 914 alone the single
destination lost ten, while short legs lost none. The usual
route lost four and killed eight. See the
[five game windows](results/classic_pressure_retfresh.csv).

### Did the survivors actually reach town?

A [passive observer](../../tools/classic_ai/pilots/recovery/returnwatch.patch)
sampled each member's position at the order and again
before disband. The [distance check](../../tools/classic_ai/pilots/recovery/return_positions.py)
compares each observer replay with the corresponding rules
without logging. All 27 matched. Every survivor in these
[nine attacks](results/classic_pressure_returnmeters.csv) was within
25 tiles of the rally at disband.

One roster was out of date. On 916 a Longbowman died
at 7,035,569 ms, 171 ms before the retreat. The roster
reported 24, the observer found 23 and the first movement
order selected 23. So the nine orders involved **199 located
soldiers**. Of those, 186 were outside the 25-tile radius
and 35 had half their health or less.

| All nine returns | Normal | Short legs | Single destination |
|---|---:|---:|---:|
| Deaths after the order | 47 | 19 | 26 |
| Soldiers home | 152 | 180 | 173 |
| Within 12 tiles | 147 | 170 | 164 |
| Home at half health or below | 33 | 37 | 35 |
| Total seconds until disband | 783.3 | 623.5 | 644.0 |
| Enemy soldiers killed on the way back | 12 | 1 | 7 |
| Own losses less enemy losses in resources | 2,180 | 1,150 | 1,230 |

Short legs saved 28 soldiers at the cost of 11 fewer enemy
soldiers killed. The single destination trial did well in the
first set but lost more soldiers in the follow-up. These are
deliberately selected withdrawals. A new departure, a raid
at home or an earlier epoch can change the rest of a game.

## Repeating the attack from the opening

We started again from Prehistoric on these eight maps. Only
the tested player changed. The opponent kept the same
script as in the [guard study](CLASSIC_GUARD_RANGE.md).
The control uses the full search at a guard post. All games
use the earlier common sample to compare resources and units.
Outcomes and finish times refer to the actual end of each run.

| Short return legs, change over four games | Citizen combat deaths | Military deaths | Workers | Army | Deposits | Military exchange |
|---|---:|---:|---:|---:|---:|---:|
| [914, 916, 920, 927](results/classic_pressure_returnfall.csv) | −45 | −26 | +9 | +49 | +6,151 | −5,400 |
| [930, 937, 938, 939](results/classic_pressure_returnfort.csv) | −1 | −36 | −10 | +15 | −1,534 | +7,475 |
| [First four from Copper](results/classic_pressure_copperfall.csv) | −86 | +13 | +18 | +19 | +13,449 | −7,410 |
| [Next four from Copper](results/classic_pressure_copperfort.csv) | −4 | −73 | +3 | +12 | +2,747 | +3,550 |

The unrestricted rule lost a win on 939. On this map and
on 927 the first change was in Stone. The
[Copper rule](../../tools/classic_ai/pilots/recovery/turncopper.patch)
changes only the Classic order when the town attack
commander decides to turn back, from Copper onward outside
deathmatch. It leaves enemy avoidance on during the advance.
A separate recall uses the old orders.

On 939 the control won in 105 minutes and the new rule in
83. The other seven games reached the 150-minute cutoff.
The Copper rule saved 90 citizens and 60 soldiers across
eight games but 86 of the citizen saves were on 914 alone.
The army finished 31 larger and the opponent lost 85 more
land citizens. The opponent ended with 86 more soldiers
and our military exchange worsened by 3,860. The one
missing epoch was on 938.

### Sixteen other starts

We switched to `855379d01a` with both seats running the
full guard search. The [new set](results/classic_pressure_turnpre.csv)
was chosen by seed number. Eight of these games changed
at least one of the key totals. A game contributes up to
150 minutes and the comparison ends at the earlier common
sample, even when only one run ended in victory.

| Totals at matched times | Existing | Short legs from Copper |
|---|---:|---:|
| Wins / losses / time limits | 1 / 1 / 14 | 2 / 1 / 13 |
| Citizen combat deaths | 850 | 857 |
| Boat losses | 194 | 206 |
| Workers at end | 2,067 | 2,044 |
| Military deaths | 3,245 | 3,268 |
| Army at end | 770 | 1,081 |
| Enemy land citizens lost | 1,704 | 1,972 |
| Enemy military deaths | 2,805 | 2,904 |
| Enemy workers at end | 1,755 | 1,649 |
| Enemy army at end | 641 | 626 |
| Military exchange | −47,750 | −33,325 |
| Total deposits | 1,707,176 | 1,692,804 |
| Enemy deposits | 1,355,870 | 1,369,285 |
| Net advantage after losses | 332,406 | 330,169 |

Four players ended an epoch further along. None was an
epoch behind. The loss of 14,372 deposits includes 16,262
less wood and 8,672 more gold. We count the opposing land
citizens from the loss counter. It includes departures
such as garrisoning. We track our own confirmed combat
deaths separately. See [spending](results/classic_pressure_turnpre_spend.csv)
and [raids](results/classic_pressure_turnpre_raid_parties.csv).

The [attack records](results/classic_pressure_turnpre_returns.csv)
show a different cost from the nine selected retreats.
Twelve parties retreated with the existing rules and lost
24 soldiers on return. Fourteen retreated with short legs
and lost 35. The new rule killed the same 69 citizens in
these attacks and destroyed 88 completed buildings against
74. The 311 extra soldiers at the cutoff include 151 on
952 alone. A large standing force can be idle.

### An army that spent most of the game returning

On 948 both versions of the AI called off the same attack
at 4,587,704 ms, with 27 soldiers left out of 39. The
original party took 3,303.7 seconds to get home. The short
legs still took 2,331.1 seconds and lost one more soldier.
The next attack left at minute 120 instead of 135. The
short legs won at 8,389,661 ms. The control reached the
time limit without a winner. On 952 one withdrawal took
398.1 seconds. No withdrawal in the previous 32 games
with the new post rule lasted three minutes.

While a town attack is coming home, `push_hold` prevents
a new party from leaving. This makes travel time a
separate problem to solve even if every soldier survives.
We kept the Copper rule as the basis for testing this
delay.

The [follow-up on slow withdrawals](CLASSIC_STALLED_RETURNS.md)
tracks individual destinations and the exact center of
the group. It also checks how many survivors went out
again in the next two raids.

## Reproduction

Use the Bash setup from the [guard comparison](CLASSIC_GUARD_RANGE.md#reproduction).
Keep its `saves` directory for 913 through 928 and `fresh` for
929 through 944. These are the inputs to `centerwide.csv` and
`fortnight.csv`. Rebuild the scripts with the current `prepare.py`.
Use the frozen runner from that study with `EE_AI_EXP=deposits,spending`
and the release builds shown below. As before, the report names
omit the prefix `classic_pressure_`.

```bash
set -eo pipefail
p=tools/classic_ai/pilots/recovery
export EE_AI_EXP=deposits,spending
group_base cede6555d2
controls=(--scores "$work/centerwide.csv" "$work/saves/selfplan" "$work/saves/postcenter"
    --scores "$work/fortnight.csv" "$work/fresh/selfplan" "$work/fresh/postcenter")
python3 -I "$p/raid_parties.py" --returns --pushes "${controls[@]}" >"$work/pushreturn.csv"
python3 -I "$p/raid_parties.py" --returns "${controls[@]}" >"$work/raidreturn.csv"
engine_for() {
    exe=$bin/ee-sim-340e483175
    if (( $1 > 928 )); then exe=$bin/ee-sim-6b139ebb8a; fi
}
capture_attack() {
    local folder=$1 n=$2 seconds=$3
    shift 3
    engine_for "$n"
    mkdir -p "$work/$folder/postcenter"
    python3 -I "$runner/tools/classic_ai/local_duel.py" "$work/$folder/postcenter/$n" \
        --exe "$exe" --seed "$n" --seconds "$seconds" --incumbent "$base" --random-civ \
        --candidate "$work/scripts/postcenter/classic_lua" --candidate-seat "$((1+n%2))" \
        --verify-save-at-ms "$@"
}
attack_branch() {
    local folder=$1 group=$2 n=$3 at=$4 seconds=$5 tag=$6
    local out=$work/$group/$tag/$n
    engine_for "$n"
    mkdir -p "$work/$group/$tag"
    python3 -I "$runner/tools/classic_ai/local_trial.py" "$out" --exe "$exe" \
        --source "$work/$folder/postcenter/$n" --at-ms "$at" --until-seconds "$seconds" \
        --control "$work/scripts/postcenter/classic_lua" --incumbent "$base" \
        --candidate "$work/scripts/$tag/classic_lua" --candidate-seat "$((1+n%2))"
}
save_parties() {
    local out=$work/$1
    shift
    python3 -I tools/classic_ai/territory_rows.py --deposits --withdrawals --fishing \
        "${branches[@]}" >"$out.csv"
    python3 -I "$p/raid_parties.py" --returns "$@" "${branches[@]}" >"${out}_returns.csv"
}
capture_attack shelter 914 4980 3960000
capture_attack shelter 916 7380 6360000
capture_attack shelter 920 4860 4320000
capture_attack shelter 927 7020 6300000
capture_attack shelter 930 5520 4800000
capture_attack shelter 937 7200 4200000 6480000
capture_attack shelter 938 6480 5580000
capture_attack shelter 939 2940 2340000
observe=()
for series in pass short fresh; do
    tags=(returnleg returntown returnfight returnpack)
    case "$series" in
        pass) trials=('920 72 81' '930 80 92' '937 108 120') ;;
        short) trials=('937 70 85') ;;
        fresh) trials=('914 66 83' '916 106 123' '927 105 117' '938 93 108' '939 39 49')
               tags=(returntown returnleg) ;;
    esac
    branches=()
    for spec in "${trials[@]}"; do
        read -r n from until_min <<<"$spec"
        for t in "${tags[@]}"; do
            attack_branch shelter "ret$series" "$n" "$((60000*from))" "$((60*until_min))" "$t"
            branches+=(--trial "$t" "$work/ret$series/$t/$n")
        done
        for t in returnwatch legtrace towntrace; do
            attack_branch shelter "trace$series" "$n" "$((60000*from))" "$((60*until_min))" "$t"
        done
        observe+=(--compare "$work/trace$series" "$work/ret$series" "$n")
    done
    save_parties "ret$series" --pushes
done
python3 -I "$p/return_positions.py" "${observe[@]}" >"$work/returnmeters.csv"
```

For games starting from Prehistoric, use the same controls
as the guard study. The two sets of four used the full
guard search in the selected seat. In the next 16 games
both AIs have it.

```bash
score_attacks() {
    local dir=$1 before=$2 trial=$3 label=$4 module=$5
    local out=$work/$label
    shift 5
    local -a opts=(--label "$trial" --module "$module")
    for n in "$@"; do
        if [[ ! -d $dir/$before/$n ]]; then
            play_pressure "$dir" "$before" "$n" "$((1+n%2))" 9000 2700000
        fi
        play_pressure "$dir" "$trial" "$n" "$((1+n%2))" 9000
        opts+=(--pair "$dir/$before/$n" "$dir/$trial/$n")
    done
    python3 -I "$p/granary_pairs.py" --balances "${opts[@]}" --positions "$out.csv"
    python3 -I "$p/matched_spending.py" "${opts[@]}" >"${out}_spend.csv"
    python3 -I "$p/raid_parties.py" --scores "$out.csv" \
        "$dir/$before" "$dir/$trial" >"${out}_raid_parties.csv"
    python3 -I "$p/raid_parties.py" --returns --pushes --scores "$out.csv" \
        "$dir/$before" "$dir/$trial" >"${out}_returns.csv"
}
engine_for 914
score_attacks "$work/saves" postcenter returnleg returnfall trial_groups.lua 914 916 920 927
score_attacks "$work/saves" postcenter turncopper copperfall army.lua 914 916 920 927
engine_for 930
score_attacks "$work/fresh" postcenter returnleg returnfort trial_groups.lua 930 937 938 939
score_attacks "$work/fresh" postcenter turncopper copperfort army.lua 930 937 938 939
group_base 855379d01a
exe=$bin/ee-sim-855379d01a
score_attacks "$work/live" selfplan turncopper turnpre army.lua {945..960}
lua "$p/push_return_tests.lua" "$work/scripts/turncopper/classic_lua/army.lua"
python3 -I "$p/raid_parties_tests.py"
python3 -I "$p/return_positions_tests.py"
```
