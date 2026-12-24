# What happens to citizens after a raid?

**Almost everyone who lived got another job. The wait
for a delivery was much longer.** In ordinary Classic
the worker deposited something within two minutes of
6.5% of withdrawals on one set of maps and 5.8% on a
second. With five minutes to watch, 58% and 62% made
a delivery. The cases worth investigating are workers
who start gathering and get stopped again.

The [combined defense test](#do-the-guard-and-repair-rules-add-up)
explains why the two candidate rules are still being
checked separately. Adding the guard rule to the repair
rule cost 317 citizens across 32 draws and gained only
54 on average in economic lead.

## Follow the worker who was ordered away

Use the [registered windows](CLASSIC_ROLL_DEVELOPMENT.md#when-does-a-worker-get-to-safety)
on [1649–1656](CLASSIC_FRESH_DEFENSE.md) and then the
ordinary games from [1657–1664](CLASSIC_JOINT_REPEAT.md).
Each set uses the same pinned Classic build with one
tested seat per map and 0, 1, 5 and 10 extra random
draws at Copper. Use that set's own matched cutoff.
Keep the policies separate. These workers share battles
and origins, so their results are correlated.

[Match the admitted move rosters](../../tools/classic_ai/pilots/recovery/copper_returners.py)
to the militia's announcements from Copper. Follow
a selection if the same citizen had no withdrawal in
the last 120 seconds, including automatic recalls.
Count full windows. The same worker can appear again
after a new quiet period. Ignore commands and deposits
on the start tick. Include hits recorded on that tick
in the prior twelve seconds. Kills are enemy combat
kills of land citizens. Some other workers can disappear
through conversion or garrisoning. A new job can be
gathering, building, repairing or working on a wall.
Count a deposit only when that worker delivers a
positive amount. A worker can deliver and then die.

| Ordinary Classic | [First eight maps](results/classic_roll_jobs_selections.csv) | [Next eight](results/classic_roll_jobs_other_selections.csv) |
|---|---:|---:|
| Accepted group or individual moves | 1,141 | 880 |
| Workers selected, including repeats | 11,258 | 9,508 |
| Prior withdrawal within two minutes | 6,346 | 5,620 |
| Too near the cutoff | 106 | 122 |
| Full two-minute windows | 4,806 | 3,766 |
| Delivered in previous two minutes | 3,173 | 2,583 |
| Killed in twelve seconds | 296 | 177 |
| Killed in two minutes | 620 | 427 |
| New job within one minute | 3,037 | 2,475 |
| New job within two minutes | 4,208 | 3,286 |
| Gather order within two minutes | 4,027 | 3,159 |
| Another withdrawal within two minutes | 2,556 | 1,954 |
| Positive delivery within two minutes | 311 | 219 |
| No delivery, recorded kill or new job | 34 | 91 |

The [first set](results/classic_roll_jobs_withdrawals.csv)
and [second set](results/classic_roll_jobs_other_withdrawals.csv)
tell a similar story about risk. Soldiers are those
reported by the militia. They may be busy or far from
the particular worker. Food surplus requires Copper,
eight staffed plots and food for 15 citizens delivered
in five minutes at that player's price. Use the most
recent sample strictly before the order.

| Enemy kills in two minutes | First set | Second set |
|---|---:|---:|
| No soldiers reported | 485 / 2,984 | 273 / 1,841 |
| Some soldiers reported | 135 / 1,822 | 154 / 1,925 |
| Hit within twelve seconds before the move | 241 / 500 | 189 / 426 |
| No recent hit | 379 / 4,306 | 238 / 3,340 |
| With food surplus | 423 / 3,624 | 374 / 3,472 |
| Without food surplus | 197 / 1,182 | 53 / 294 |
| One through seven ordered out | 283 / 1,087 | 211 / 853 |
| Eight through nineteen | 270 / 2,830 | 171 / 2,002 |
| Twenty or more | 67 / 889 | 45 / 911 |

Among workers without a recorded kill by twelve seconds,
compare the next withdrawal within that span with the
original one. In the remaining 108 seconds the first
set lost 133 of 1,032 with the same destination, 51
of 465 with a different destination and 140 of 3,013
without another withdrawal. The second set lost 129
of 877, 37 of 388 and 84 of 2,324 respectively.
Both forms of repeated retreat indicate danger. Neither
shows the order caused the loss. [Forcing fewer turns](CLASSIC_RETREAT_TURNS.md)
had already failed to save the affected workers.

## Beyond the first two minutes

Follow those same starts when five full minutes remain.
These longer windows can overlap. The five-minute follow-up
was added after seeing the low two-minute rates.

| Ordinary Classic | [1649–1656](results/classic_roll_jobs_returns.csv) | [1657–1664](results/classic_roll_jobs_other_returns.csv) |
|---|---:|---:|
| Five full minutes available | 4,656 | 3,511 |
| Delivered by minute two | 298 | 193 |
| By minute three | 917 | 663 |
| By minute four | 1,989 | 1,640 |
| By minute five | 2,705 | 2,191 |
| Killed before or on first delivery, or without one | 767 | 484 |
| Assigned to gather by minute two before delivering | 3,897 | 2,928 |
| Next command was stop before a delivery | 821 | 642 |
| Of those, delivered by minute five | 412 | 356 |
| Next command was another withdrawal before a delivery | 1,003 | 583 |
| Of those, delivered by minute five | 400 | 295 |

The last four rows classify the first subsequent command
strictly after the gathering order and before a positive
delivery, through minute five. This gives an interrupted
job more time to appear when a worker has a long walk.
The travel, harvesting and waiting times cannot be
separated from those receipts alone. Test [giving the
returning gatherer time](CLASSIC_ROLL_DEVELOPMENT.md#give-a-returning-gatherer-time-to-finish)
by checking the worker whose order would actually change.

## Do the guard and repair rules add up?

Play the [planned combination](CLASSIC_ROLL_DEVELOPMENT.md#do-the-guard-and-repair-changes-work-together)
of [protecting nearby workers when limiting pursuit](CLASSIC_GUARD_WORKERS.md)
and [skipping exposed repairs when well fed](CLASSIC_FOOD_REPAIRS.md).
Both choices affected the first eight comparisons.
Use one common cutoff per map on 1649–1656 for all
four policies and all four rolls. The guard won on
1656 P1 with ten extra draws at 128.4 minutes, both
with and without the repair change. That brings forward
the shared cutoff for all policies on that map. It
changes the repair-only result from the [two-policy
repeat](CLASSIC_FRESH_DEFENSE.md). For the same draw,
[ordinary Classic and the repair rule](results/classic_roll_defense_extensions.csv)
were both still playing at 300 minutes. All policies
lost the four draws on 1651. The other games reached
the ordinary time limit.

| Combination compared with | [Ordinary](results/classic_roll_defense_main.csv) | [Repairs only](results/classic_roll_defense_over_repairs.csv) | [Guards only](results/classic_roll_defense_over_guards.csv) |
|---|---:|---:|---:|
| Mean change in delivery lead after unit costs | +5,153 | +54 | +728 |
| Median map | +4,100 | +249 | −898 |
| Median paired draw | +4,232 | 0 | 0 |
| Median changed draw | +8,198 | −947 | +864 |
| Better / worse maps | 4 / 3 | 4 / 3 | 3 / 4 |
| Better / worse draws | 19 / 9 | 12 / 15 | 11 / 11 |
| Smallest mean dropping one map | +2,468 | −4,138 | −733 |
| Largest mean dropping one map | +6,878 | +3,070 | +1,382 |
| Mean at [zero surplus food value](results/classic_roll_defense_value.csv) | +2,393 | +379 | −159 |
| Median map at zero surplus value | −267 | −1,407 | −978 |

The next rows are total differences across all 32 pairs
from the [game](results/classic_roll_defense_games.csv),
[delivery](results/classic_roll_defense_supplies.csv),
[spending](results/classic_roll_defense_payments.csv)
and [building](results/classic_roll_defense_buildings.csv)
ledgers. Military exchange favors us when positive.
The building counts exclude unfinished sites and barriers.

| Combination compared with | Ordinary | Repairs only | Guards only |
|---|---:|---:|---:|
| Own deliveries | +76,751 | −5,708 | +26,988 |
| Food | +93,311 | +40,777 | +28,887 |
| Wood | −22,876 | −24,365 | +1,952 |
| Gold and iron | +5,960 | −20,308 | −935 |
| Enemy deliveries | −86,937 | −22,147 | −14,230 |
| Citizens killed on our side | +96 | +317 | +49 |
| Citizens killed on their side | +232 | +4 | −45 |
| Workers left | +145 | −72 | −40 |
| Soldiers left | +288 | −7 | −95 |
| Our strength | −2,374,088 | −8,814,153 | −1,622,818 |
| Spent on soldiers | +4,359 | −38,053 | +8,411 |
| Military exchange | −20,795 | −7,805 | −17,145 |
| Own completed buildings lost | +56 | +141 | +49 |
| Enemy completed buildings lost | +156 | +63 | +36 |

Relative to repairs alone, 255 of the 317 extra
[deaths](results/classic_roll_defense_food.csv)
occurred with strong food income. Even if the food
is cheap, the combination lost workers, strength,
wood and metal. It also exposed more workers to
fighting. The repair rule alone had 3,795 full
withdrawal windows with 502 enemy kills. The
combination had 4,852 windows with 736 kills. Keep
the two [mirrored tests](CLASSIC_ROLL_PROTOCOL.md#frozen-repair-check)
separate. There is little support for adding both
rules together.

## Reproduction

Use the [mining setup](CLASSIC_MINING_REPLAY.md#reproduction)
through `game` with the [guided executable](CLASSIC_GUIDED_BUILDS.md).
The second set needs only the ordinary games and the
matched clocks from the [upgrade repeat](CLASSIC_JOINT_REPEAT.md).
For existing logs, start at `bank=` after setting up
the same directories. The three scoring passes change
which policy supplies the reference orders.

```bash
make_arm() {
    local name=$1
    shift
    local off path patch file
    for off in 00 01 05 10; do
        path="$work/arms/rng$name$off"
        mkdir -p "$path/classic_lua"
        cp "$work/arms/rnghome$off/main.lua" "$path/classic_lua/"
        for patch in "$@"; do
            while read -r file; do
                if [[ ! -f $path/$file ]]; then
                    mkdir -p "$path/$(dirname "$file")"
                    cp "$work/classic/${file#classic_lua/}" "$path/$file"
                fi
            done < <(awk '/^--- a\/classic_lua\// {print substr($2,3)}' "$p/$patch.patch")
            (cd "$path" && git apply --no-index --whitespace=error "$p/$patch.patch")
        done
        for file in "$path/classic_lua/"*; do mv "$file" "$path/"; done
        rmdir "$path/classic_lua"
    done
}
make_arm fed fixwatch fixfire fixguard shorecover roll-fed
make_arm nearhand roll-boundary roll-nearhand
make_arm mendguard fixwatch fixfire fixguard shorecover roll-fed roll-boundary roll-nearhand
for n in {1649..1656}; do
    for off in 00 01 05 10; do
        for tag in home fed nearhand mendguard; do
            game "$work/repeat" "rng$tag$off" "$n" "$((1 + n % 4 / 2))" 9000
        done
    done
done
for tag in home fed; do game "$work/repeat_long" "rng${tag}10" 1656 1 18000; done
for n in {1657..1664}; do
    for off in 00 01 05 10; do
        game "$work/polish" "rnghome$off" "$n" "$((1 + n % 4 / 2))" 9000
    done
done

bank="$work/repeat"
out="$work/comboGuard"
arms=(--arm home --arm fed:civ --arm nearhand:lib/groups --arm mendguard:civ,lib/groups)
for base in home fed nearhand;do
 d="$out/$base"
 python3 -I "$p/copper_panel.py" score "$bank" "$d" {1649..1656} --offsets 0 1 5 10 "${arms[@]}" --versus "$base" --observation repair.supply
 awk -F, '$3=="mendguard" {n+=1} END {print n,"pairs"}' "$d/games.csv"
done
pairs=()
for key in home fed nearhand;do
 d="$out/$key"
 pairs+=(--pair "$bank" "$out/home/games.csv" "$key" mendguard)
 python3 -I "$p/copper_influence.py" "$d" --games "$d/games.csv" --base "$key" --trial mendguard
done
python3 -I "$p/copper_outcomes.py" "${bank}_long" "${pairs[@]}" >"$out/extensions.csv"
d="$out/home"
python3 -I "$p/copper_structures.py" "$bank" "$d/games.csv" "$out/structures.csv" --completed --both
python3 -I "$p/copper_sorties.py" "$bank" "$d"
python3 -I "$p/copper_food_losses.py" "$out/food" --study combine "$bank" "$d/games.csv" home -
python3 -I "$p/copper_supplies.py" "$bank" "$d" --payments
python3 -I "$p/copper_surplus.py" "$out/value" --study standard "$bank" "$d/games.csv" home - \
    --study repair "$bank" "$d/games.csv" fed - --study worker "$bank" "$d/games.csv" nearhand -
python3 -I "$p/copper_returners.py" "$bank" "$out/home"
mkdir "$work/freshThree"
cp docs/Ai/results/classic_roll_timber_repeat_games.csv "$work/freshThree/games.csv"
python3 -I "$p/copper_returners.py" "$work/polish" "$work/freshThree" --policy home
cmp "$work/comboGuard/home/games.csv" docs/Ai/results/classic_roll_defense_games.csv
cmp "$work/comboGuard/home/influence.csv" docs/Ai/results/classic_roll_defense_main.csv
cmp "$work/comboGuard/fed/influence.csv" docs/Ai/results/classic_roll_defense_over_repairs.csv
cmp "$work/comboGuard/nearhand/influence.csv" docs/Ai/results/classic_roll_defense_over_guards.csv
cmp "$work/comboGuard/extensions.csv" docs/Ai/results/classic_roll_defense_extensions.csv
cmp "$work/comboGuard/structures.csv" docs/Ai/results/classic_roll_defense_buildings.csv
cmp "$work/comboGuard/home/sorties.csv" docs/Ai/results/classic_roll_defense_raids.csv
cmp "$work/comboGuard/home/payments.csv" docs/Ai/results/classic_roll_defense_payments.csv
cmp "$work/comboGuard/home/supplies.csv" docs/Ai/results/classic_roll_defense_supplies.csv
cmp "$work/comboGuard/food/summary.csv" docs/Ai/results/classic_roll_defense_food.csv
cmp "$work/comboGuard/value/pairs.csv" docs/Ai/results/classic_roll_defense_pairs.csv
cmp "$work/comboGuard/value/results.csv" docs/Ai/results/classic_roll_defense_value.csv
cmp "$work/comboGuard/home/selections.csv" docs/Ai/results/classic_roll_jobs_selections.csv
cmp "$work/freshThree/selections.csv" docs/Ai/results/classic_roll_jobs_other_selections.csv
cmp "$work/comboGuard/home/withdrawals.csv" docs/Ai/results/classic_roll_jobs_withdrawals.csv
cmp "$work/freshThree/withdrawals.csv" docs/Ai/results/classic_roll_jobs_other_withdrawals.csv
cmp "$work/comboGuard/home/returns.csv" docs/Ai/results/classic_roll_jobs_returns.csv
cmp "$work/freshThree/returns.csv" docs/Ai/results/classic_roll_jobs_other_returns.csv
```
