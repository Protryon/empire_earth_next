# What changed when we replayed close decisions?

We found one repeatable failure and a promising change to repairs.
On **997**, calling the army early cost more citizens and lost
sooner on all four rolls. Avoiding long walks to repair a wall
under fire saved 37 citizens during the first ten minutes after
a changed order on two other maps. The latter result depended
mostly on one game. The [fresh screen](CLASSIC_ROLL_PROTOCOL.md)
tests these ideas on different maps.

## What the historical games test

The [protocol](CLASSIC_ROLL_PROTOCOL.md) named these six maps
because of earlier games. We replayed them from Prehistoric with
the single hospital on **both** sides, `ccd7dcb191` and the
frozen simulator `21cd0102dd`. The two sides used Classic with
normal random civilizations on Low Continental. On each seed
we changed just one seat and discarded 0, 1, 5 or 10 of that
player's draws at the first Copper update. The zero-draw control
on 989 repeated with and without the diagnostic code.

These are 24 pairs on six selected maps. We compare each policy
with its control at the same draw count. An order changed when
a recorded command first differed in time or content. Early
counts cover both sides of the pair over the same two or ten
minutes after that command. They include all citizen combat
deaths in the town and outposts. We added the two-minute view
after seeing the longer totals to check whether a delayed collapse
could conceal a better first response.

| Change | Changed pairs | First 2 minutes | First 10 minutes | Deaths by shared sample | Lost troops Δ | Workers left Δ | Army left Δ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| [Earlier call](results/classic_roll_calls.csv) | 8/8 | 23 → 17 | 134 → 161 | 899 → 1,176 | +25 | −260 | −61 |
| [Half the raid](results/classic_roll_halves.csv) | 4/8 | 0 → 0 | 6 → 3 | 259 → 258 | +99 | −37 | −81 |
| [Delay a repair](results/classic_roll_repairs.csv) | 5/8 | 44 → 20 | 100 → 63 | 774 → 756 | +104 | +23 | −1 |

The first two windows use the changed pairs. The remaining
columns total all eight pairs for each policy. The shared clock
was 95 minutes on 997 and 150 on the other five maps. At the
same clocks we measured the following changes in resources.
[Balance](CLASSIC_ROLL_COMPARISONS.md#results) compares the two
economies after subtracting the list prices of combat losses.

| Change | Deliveries | Enemy deliveries | Military exchange | Balance | Buildings lost |
| --- | ---: | ---: | ---: | ---: | ---: |
| Earlier call | −42,961 | +7,557 | +2,425 | −64,743 | +25 |
| Half the raid | −14,968 | +49,736 | +6,945 | −69,309 | +30 |
| Delay a repair | +6,829 | +651 | −6,295 | +108 | −42 |

## When a quicker dispatch helps the next enemy raid

The [large raid pilot](CLASSIC_LARGE_RAIDS.md) looks for six or
more visible raiders near home and at least three citizens close
to one of them. With fewer than three soldiers near that target
and at least two idle in the available pool, it can send three
to eight mobile soldiers toward that one raider.

On 989 P1, the change saved five citizens in the first two
minutes across four games and none by ten minutes. At the end
it had saved seven. The per-roll differences in deaths were
−33, +160, −36 and −98. Two games in which the ten-minute
figures improved ended 160 deaths worse and 98 better.

On 997 P1, the earlier response saved **one** citizen in the
first two minutes. The [extended game](results/classic_roll_past_end.csv)
confirms that the control on roll zero lost at minute 171.1.
The first 10,544 ticks and 68,309 events matched the original
timeout.

| Roll | First call at minute | Citizen combat deaths in 10 minutes | Extra deaths by minute 95 | Workers Δ | Loss at minute |
| --- | ---: | ---: | ---: | ---: | ---: |
| 0 | 53.3 | 9 → 13 | +156 | −124 | 171.1 → 126.6 |
| 1 | 65.9 | 5 → 4 | +39 | −60 | 144.4 → 116.1 |
| 5 | 59.0 | 71 → 70 | +60 | −26 | 109.2 → 95.4 |
| 10 | 73.1 | 22 → 47 | +29 | −14 | 118.0 → 112.8 |

On roll zero both towns initially evacuated 15 of the same 31
workers. The early call sent all eight available soldiers just
under five seconds before that evacuation. Neither town lost a
citizen in those first two minutes. In the control the next
enemy raid left with 37 soldiers and returned 15. The enemy
waited until minute 76.6 to launch again. With the call the
next raid left with 38 and brought back 23. Another 28 left at
58.5, followed by 16 at 63.2. This is a plausible path to the
later collapse. One pair cannot identify the effect of a single
soldier's orders after the two battles diverge.

## Leaving more soldiers home

[Halving a raid](CLASSIC_RAID_GUARD.md) for a minute after a
citizen was hit within 24 tiles of home changed only roll one
on 908 P2 and all but roll ten on 912 P1. Enemy deliveries rose
by 2,156 on 908 and by 18,379, 10,637 and 18,564 respectively
on 912. Across all eight games our side launched eight fewer
raids. The improved military exchange and one fewer citizen
death are small compensation for that much enemy production.

## The workers sent to a burning wall

The [original repair trial](CLASSIC_REPAIR_CREWS.md) withheld
trips over 12 tiles when a visible attacker was still firing in
range. We repeated the controls with a passive observer to
identify the worker and building. The eight observers repeated
the uninstrumented actions and ticks after we removed the extra
prints. A linked death means the last accepted job before first
contact or a related recall was the recorded repair. It cannot
tell us whether that job caused the death.

Across the [eight pairs](results/classic_roll_wall_trips.csv)
the ordinary rule issued 76 successful jobs, including 51
under fire. Waiting reduced that to 26 and four respectively.
The 70 waits count repeated checks. The number of
distinct deaths linked to these repairs fell from **28 to two**,
and deaths elsewhere rose from 746 to 754.

In the five changed games the first withheld trip always had
a matching accepted order in the control. Here are the attacker
recorded on that trip, deaths linked to *any* accepted repair
order on a completed wall or gate, and the fate of that structure.

| Map and roll | Attacker | Linked deaths | First disputed structure lost at minute | Other citizen combat deaths |
| --- | --- | ---: | ---: | ---: |
| 1124 P2, 0 | Elephant Archer | 6 → 0 | 120.6 → 141.2 | 72 → 89 |
| 1124 P2, 1 | Phalanx | 11 → 0 | 104.1 → 104.4 | 85 → 88 |
| 1124 P2, 10 | Long Bow | 5 → 1 | Held → 140.6 | 30 → 31 |
| 1135 P1, 5 | Renaissance Frigate | 4 → 1 | 145.1 → 144.6 | 209 → 211 |
| 1135 P1, 10 | Middle Age Frigate | 2 → 0 | Held in both | 127 → 112 |

The last row alone accounts for 31 of the 37 citizens saved
in the first ten minutes. Only two control deaths in the whole
game were linked to a repair. It would be a mistake to assign
all 31 to the avoided walk. The fall in linked deaths across
all five cases is the reason to continue testing, particularly
whether a worker already near the wall can do the job.

## What if the army guards the scout's gains?

This is an additional challenge on the original **1194 P2**
position. The other seat is still `a0f71d8ec4`. See the
[development log](CLASSIC_ROLL_DEVELOPMENT.md) for the conditions.
Each line sums four games at minute 150. The three rolls with
a reserve scout purchase were 1, 3 and 4. Roll zero checks what
happens without a purchase.

| Policy | Citizen deaths | Military deaths | Workers left | Soldiers left | Deliveries | Enemy deliveries | Military exchange | Balance |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| [One hospital](results/classic_roll_guard.csv) | 138 | 625 | 404 | 79 | 421,154 | 499,995 | +19,780 | −65,386 |
| With earlier calls | 138 | 699 | 419 | 118 | 434,628 | 471,396 | +21,775 | −16,443 |
| [Also buy the scout](results/classic_roll_scout_guard.csv) | 193 | 710 | 411 | 134 | 431,854 | 486,244 | +21,125 | −37,665 |
| With earlier calls | 98 | 803 | 470 | 250 | 476,976 | 435,899 | +14,740 | +63,342 |

The raid size rule changed no orders in these eight tests.
The unrelated commands and ticks matched exactly. The same
was true for the three comparisons without a scout purchase.

On roll one the [extra dog](CLASSIC_ROLL_STRATEGIES.md#what-the-scout-found)
previously preceded a late collapse. The earlier response
sent eight of nine available soldiers at minute 66½. In the
next ten minutes **five** citizens died against **three**.
By minute 150, only 12 had died against 98. The army
ended 109 soldiers larger and the balance rose by 58,841.
In contrast, on roll three there were no deaths against
two during the ten minutes. The final toll rose from 14 to
36. Roll four cut the first two minutes from 20 deaths to
six and the full game from 41 to 32.

All four balances improved with the scout and earlier call,
including the roll with no purchase. The four games
without extra scouting had two gains and two declines from
the call. None of these 24 games ended by minute 150. The
contradiction with 997 is why we will keep the earlier response experimental.

## Reproduction

Use the same Bash session as the [army and scouting tests](CLASSIC_ROLL_STRATEGIES.md#reproduction).
Keep the original `$work/regular` games from that study. The
interaction uses its earlier opponent, while the historical
games use the single hospital on both sides.

```bash
old=$base
base=$work/hospital
mkdir -p "$base/lib"
git archive ccd7dcb191:data/ai/classic_lua | tar -xf - -C "$base"
git show ccd7dcb191:data/ai/lib/groups.lua >"$base/lib/groups.lua"
campaign_arm() {
    local arm=$1 module=$2 focus=$3 tmp stage offset file
    shift 3
    tmp=$(mktemp -d)
    mkdir "$tmp/classic_lua"
    if [[ $module != none ]]; then
        cp "$base/$module.lua" "$tmp/classic_lua/"
        for file in "$@"; do
            (cd "$tmp" && git apply --no-index --whitespace=error "$p/$file.patch")
        done
    fi
    for offset in 00 01 05 10; do
        stage="$scripts/rng$arm$offset"
        python3 -I "$p/copper_roll.py" "$base/main.lua" "$stage/main.lua" "$offset" --focus "$focus"
        if [[ $module != none ]]; then cp "$tmp/classic_lua/$module.lua" "$stage/"; fi
    done
    if [[ $module != none ]]; then unlink "$tmp/classic_lua/$module.lua"; fi
    rmdir "$tmp/classic_lua" "$tmp"
}
campaign_arm home none all
cp -R "$scripts/rnghome00" "$scripts/rnghomeagain"
campaign_arm call militia all earlycall earlyanchor earlysevere
campaign_arm half army all nearhalf
campaign_arm hold civ all breachwatch breachfire
campaign_arm watch civ all breachwatch
past=$work/past
for arm in selfplan rnghomeagain; do run_game "$past" "$arm" 989 1 9000; done
for n in 989 997 908 912 1124 1135; do
    seat=1
    if [[ $n == 908 || $n == 1124 ]]; then seat=2; fi
    case "$n" in
        989|997) arms=(home call);;
        908|912) arms=(home half);;
        1124|1135) arms=(home hold watch);;
    esac
    for off in 00 01 05 10; do
        for arm in "${arms[@]}"; do
            run_game "$past" "rng$arm$off" "$n" "$seat" 9000
        done
    done
done
run_game "$work/past_long" rnghome00 997 1 18000
(
    base=$old
    for off in 00 01 03 04; do
        for arm in ward claim; do
            for addon in alarm shield; do
                tag="rng$addon$arm$off"
                cp -R "$scripts/rng$arm$off" "$scripts/$tag"
                if [[ $addon == alarm ]]; then
                    cp "$scripts/rngcall00/militia.lua" "$scripts/$tag/"
                else
                    cp "$scripts/rnghalf00/army.lua" "$scripts/$tag/"
                fi
                run_game "$work/regular" "$tag" 1194 2 9000
            done
        done
    done
)
scores "$past" 989 --arm home --offsets 0 --repeat --original "$past/selfplan" >/dev/null
hist() {
    scores "$past" "$@" --training --offsets 0 1 5 10 --versus home
}
hist 989 997 --arm home --arm call:militia >"$work/calls.csv"
hist 908 912 --arm home --arm half:army >"$work/halves.csv"
hist 1124 1135 --arm home --arm hold:civ >"$work/repairs.csv"
python3 -I "$p/copper_walls.py" "$past" "$work/repairs.csv" >"$work/wall_trips.csv"
python3 -I "$p/copper_outcomes.py" "$work/past_long" \
    --pair "$past" "$work/calls.csv" home call --pair "$past" "$work/halves.csv" home half \
    --pair "$past" "$work/repairs.csv" home hold >"$work/past_end.csv"
for arm in ward claim; do
    modules=build,civ
    name=guard
    if [[ $arm == claim ]]; then modules+=,explore; name=scout_guard; fi
    scores "$work/regular" 1194 --training --offsets 0 1 3 4 --versus "$arm" \
        --arm "$arm:$modules" --arm "alarm$arm:$modules,militia" \
        --arm "shield$arm:$modules,army" >"$work/$name.csv"
done
for label in calls halves repairs wall_trips past_end guard scout_guard; do
    cmp "$work/$label.csv" "docs/Ai/results/classic_roll_$label.csv"
done
```
