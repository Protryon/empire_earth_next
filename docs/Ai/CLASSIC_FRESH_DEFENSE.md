# Which defense changes held up on eight fresh maps?

**Keep testing the repair rule and the guard exception.
Drop the direct step home.** Skipping some exposed repairs
helped the economy again. This time it also saved citizens
and left more workers in town. The guard change helped in
the first ten minutes, then gave back those lives and more.
The retreat change failed its most direct test. Fewer of
the same soldiers got home.

## Test setup

Use the [planned repair and retreat repeat](CLASSIC_ROLL_DEVELOPMENT.md#fresh-test-of-the-food-check-and-first-retreat-move)
and [guard repeat](CLASSIC_ROLL_DEVELOPMENT.md#retest-guards-who-can-still-protect-a-nearby-worker).
Classic versus Classic from Prehistoric, Low Continental,
random civilizations, `7284b8dc55`. Use one rotating seat
per map on 1649–1656. Repeat with 0, 1, 5 and 10 extra draws
at Copper. Each rule gets its own comparison with the
same 32 ordinary games.

Match all four rolls and both policies on each map to
the last common sample through minute 150. An earlier
outcome shortens the scoring window for that entire map
in that comparison only. The four losses on 1651 happened
before any of these changes took effect. Keep them in the
results. Eight maps give little precision about performance
on new terrain, especially with only one seat per map.

| Change from ordinary Classic | [Repair](results/classic_roll_fresh_fed_influence.csv) | [Guard](results/classic_roll_fresh_nearhand_influence.csv) | [Retreat](results/classic_roll_fresh_slip_influence.csv) |
|---|---:|---:|---:|
| Changed orders out of 32 | 20 | 28 | 21 |
| Mean lead after unit losses | +4,546 | +4,425 | +128 |
| Median map | +5,979 | +1,889 | −332 |
| Median draw | 0 | +4,830 | 0 |
| Median among changed draws | +4,406 | +6,370 | +26 |
| Positive / negative maps | 6 / 1 | 5 / 2 | 2 / 5 |
| Positive / negative draws | 15 / 5 | 17 / 11 | 11 / 10 |
| Mean without added draws | +10,050 | −517 | +52 |
| Lowest mean after dropping one map | +3,176 | +1,329 | −1,412 |
| Highest mean after dropping one map | +6,606 | +6,146 | +1,995 |
| Mean at zero surplus food value | +1,844 | +2,198 | −1,503 |
| Median map at zero surplus value | +2,548 | −189 | −441 |
| Mean without the plot requirement at zero | +1,645 | +2,139 | −1,761 |
| Median map without the plot requirement at zero | +2,536 | +79 | −406 |

Lead is our deliveries less unit charges minus the enemy's
equivalent, differenced within a pair. Take the mean of four
paired draws per map before the median of maps. The two
[food](CLASSIC_FOOD_SURPLUS.md) [valuations](CLASSIC_FOOD_INCOME.md)
change only the score. The direct checks below help explain
how much of the gain came from continuing to work, taking
fewer losses or disrupting the other town.

## What was left

The following are total differences across 32 pairs. A
positive military exchange means more enemy military value
lost relative to our own. Completed building losses exclude
barriers. The age rows count games that reached the age by
the matched sample.

| Difference | [Repair](results/classic_roll_fresh_fed_games.csv) | [Guard](results/classic_roll_fresh_nearhand_games.csv) | [Retreat](results/classic_roll_fresh_slip_games.csv) |
|---|---:|---:|---:|
| Our deliveries | +83,069 | +49,763 | +3,204 |
| Enemy deliveries | −46,488 | −72,707 | −20,608 |
| Citizens killed on our side | −218 | +47 | +72 |
| Enemy citizens killed | +180 | +277 | −69 |
| Own land workers remaining | +212 | +185 | +163 |
| Enemy land workers remaining | −107 | −195 | +92 |
| Own soldiers remaining | +289 | +383 | +361 |
| Enemy soldiers remaining | −298 | −101 | −42 |
| Our strength | +5,833,642 | −751,270 | +812,963 |
| Military exchange | −10,785 | −3,650 | −19,130 |
| Our completed buildings lost | −96 | +7 | +9 |
| Enemy completed buildings lost | +74 | +120 | +60 |
| Games reaching Bronze | 0 | +1 | 0 |
| Games reaching the Middle Ages | +6 | +2 | 0 |
| Net age steps, us / enemy | +6 / −5 | +3 / −7 | −3 / −2 |

Every trial and ordinary play lost all four draws on
1651. Every other game hit the time limit except 1656
at ten extra draws with the guard exception. The guard
won at 128.4 minutes. The [ordinary game](results/classic_roll_fresh_nearhand_extensions.csv)
still had no winner at 300 minutes. Its replay matched
10,544 earlier ticks and 75,320 events. Ordinary play had
155 workers and 240 soldiers against 38 and 32 by then.
This is evidence of an earlier victory in one draw.

## Before and after the first ten minutes

Count from the first changed command, once per affected
pair. All three rules had a full ten minutes in every
affected case. Subtract the short window from the totals
above to get the later differences.

| Ten minutes / later | [Repair](results/classic_roll_fresh_fed_places.csv) | [Guard](results/classic_roll_fresh_nearhand_places.csv) | [Retreat](results/classic_roll_fresh_slip_places.csv) |
|---|---:|---:|---:|
| Our deposits | +6,171 / +76,898 | +2,370 / +47,393 | +1,025 / +2,179 |
| Enemy deposits | −6,481 / −40,007 | +1,144 / −73,851 | −959 / −19,649 |
| Our citizen deaths | −26 / −192 | −19 / +66 | +21 / +51 |
| Within 12 of town | 0 / −65 | −3 / +23 | +9 / −8 |
| From 13 through 24 | −19 / −133 | −8 / −19 | +5 / −8 |
| Beyond 24 | −7 / +6 | −8 / +62 | +7 / +67 |
| Killed while walking | −27 / −120 | −15 / +82 | +12 / +52 |
| Deaths outside food surplus, both periods | −56 | +24 | −5 |
| Deaths during food surplus, both periods | −162 | +23 | +77 |

The food rows use the player's own last sample before
death, as in the [citizen comparison](CLASSIC_CITIZEN_VALUES.md).
The score above requires that player to qualify in both
games. Neither measure changes the actual losses.

## Repair when someone can cover the worker

With [the food check](CLASSIC_FOOD_REPAIRS.md), the
AI skips a repair on a land building under attack when
nobody can cover the helper, eight farms are staffed,
income over 60 AI steps covers three citizens and the
town has food for five more. It can assign that worker
to another job. The stock and staffing checks still
apply in the games priced by income alone.

Across the 20 [first changed orders](results/classic_roll_fresh_fed_builders.csv),
deaths of those particular workers in ten minutes fell
from seven to one. Losses of the intended buildings
rose from eight to ten. Overall citizen deaths fell
from 75 to 49 and food received rose from 74,605 to
76,819. By the matched cutoff the town had lost 52
fewer completed farms and six fewer granaries. This
improves on the first eight maps where the lead rose
but the workforce shrank. Both tests left more troops.
The weaker military exchange here still needs checking.

## What the guard protected

The [guard rule](CLASSIC_GUARD_WORKERS.md) limits
pursuit beyond the town claim, except when an armed
enemy is within its weapon range plus three tiles of
a worker. On the first eight maps this exception gained
5,671 on average over ordinary play and improved the
military exchange by 22,695 in total. On these eight
the economic lead held but military exchange and
strength fell. The mean lead on the four draws is also
much better than on the ordinary draw alone.

Look at 1654 P2. The four changes in deaths were +84,
−32, −29 and +123. On this map there were 146 extra
deaths, 126 extra while moving, and [131 extra after
a withdrawal order while moving](results/classic_roll_fresh_nearhand_escapes.csv).
There were 80 extra cases with consecutive withdrawals
to the same tile. Excluding the map would turn the
overall +47 into −99. This is a reason to trace
withdrawal orders, including survivors. Deaths alone
cannot tell whether the orders helped. On the same
map the repair policy saved 94 citizens in total.

## The retreat change failed at its immediate goal

The [first test](CLASSIC_GUARD_AND_RETREAT.md#did-soldiers-really-get-home)
brought six more of 254 soldiers home. This time the
[first changed retreats](results/classic_roll_fresh_slip_arrivals.csv)
had 348 soldiers with five already home. The observer
checked the same roster, target and radius in each
pair and reproduced the original ticks and gameplay
events. It checks for up to five minutes at intervals
of at least five seconds, so a brief visit can be missed.

| First affected withdrawals, 21 pairs | Ordinary | Direct first step |
|---|---:|---:|
| Outside at start | 343 | 343 |
| Entered within a minute | 283 | 280 |
| Entered within five minutes | 309 | 307 |
| Missing before entry | 34 | 36 |
| Still outside after five minutes | 0 | 0 |

Three parties improved, nine tied and nine worsened.
One party accounted for five of the seven individual
gains. The [full raid records](results/classic_roll_fresh_slip_sorties.csv)
include 232 ordinary and 222 experimental raids from
Copper. Count losses after withdrawal only until release
from the group. The value of our losses went from 12,650
to 13,875 and enemy losses went from 2,270 to 2,630.
Across the entire raids, citizens killed fell from
661 to 499, including 93 to 71 current or recent metal
workers. Leave the ordinary retreat in place.

Test [repairs and guards from both seats](CLASSIC_ROLL_PROTOCOL.md#frozen-repair-check).
The [combined defense trial](CLASSIC_ROLL_DEVELOPMENT.md#do-the-guard-and-repair-changes-work-together)
uses these same maps and is exploratory.

## Reproduction

Follow the [pinned setup](CLASSIC_MINING_REPLAY.md#reproduction)
through `game` with the [profile-guided executable](CLASSIC_GUIDED_BUILDS.md)
and a fresh work directory. Use 128 original games, one
continuation for the only unequal timeout and 42 observed
retreats. The ordinary reference is `home`, the guard
comparison uses `follow` in the surplus table.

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
make_arm slip raidlate
make_arm journey roll-arrivals
make_arm return raidlate roll-arrivals
for n in {1649..1656}; do
    for off in 00 01 05 10; do
        for tag in home fed nearhand slip; do
            game "$work/repeat" "rng$tag$off" "$n" "$((1 + n % 4 / 2))" 9000
        done
    done
done
game "$work/repeat_long" rnghome10 1656 1 18000
while read -r n seat off; do
    for tag in journey return; do
        game "$work/recheck" "rng$tag$off" "$n" "$seat" 9000
    done
done <<'OBS'
1649 1 00
1649 1 01
1649 1 05
1649 1 10
1650 2 00
1650 2 05
1650 2 10
1652 1 00
1652 1 05
1653 1 00
1653 1 01
1653 1 05
1653 1 10
1654 2 10
1655 2 00
1655 2 05
1655 2 10
1656 1 00
1656 1 01
1656 1 05
1656 1 10
OBS

bank="$work/repeat"
for tag in fed nearhand slip; do
    out="$work/redo_$tag"
    module=lib/groups
    options=()
    label=$tag
    if [[ $tag == fed ]]; then
        module=civ
        options=(--observation repair.supply)
    elif [[ $tag == nearhand ]]; then
        label=follow
    fi
    python3 -I "$p/copper_panel.py" score "$bank" "$out" {1649..1656} \
        --offsets 0 1 5 10 --arm home --arm "$tag:$module" --versus home "${options[@]}"
    python3 -I "$p/copper_outcomes.py" "$work/repeat_long" \
        --pair "$bank" "$out/games.csv" home "$tag" >"$out/extensions.csv"
    python3 -I "$p/copper_structures.py" "$bank" "$out/games.csv" "$out/structures.csv" --completed --both
    python3 -I "$p/copper_influence.py" "$out" --games "$out/games.csv" --trial "$tag"
    python3 -I "$p/copper_casualties.py" "$out/losses.csv" "$out/games.csv" --orders --base home --roots "$bank"
    python3 -I "$p/copper_food_losses.py" "$out/food" --study "$tag" "$bank" "$out/games.csv" home -
    python3 -I "$p/copper_loss_places.py" "$bank" "$out"
    python3 -I "$p/copper_surplus.py" "$out" --study "$label" "$bank" "$out/games.csv" home -
    python3 -I "$p/copper_surplus.py" "$out/income" --income-only --study "$tag" "$bank" "$out/games.csv" home -
    python3 -I "$p/copper_escape_losses.py" "$bank" "$out"
done
python3 -I "$p/copper_builders.py" "$bank" "$work/redo_fed" fed --base home
python3 -I "$p/copper_sorties.py" "$bank" "$work/redo_slip"
python3 -I "$p/copper_arrivals.py" "$bank" "$work/recheck" "$work/redo_slip"
cmp "$work/redo_fed/games.csv" docs/Ai/results/classic_roll_fresh_fed_games.csv
cmp "$work/redo_fed/influence.csv" docs/Ai/results/classic_roll_fresh_fed_influence.csv
cmp "$work/redo_fed/structures.csv" docs/Ai/results/classic_roll_fresh_fed_structures.csv
cmp "$work/redo_fed/losses.csv" docs/Ai/results/classic_roll_fresh_fed_losses.csv
cmp "$work/redo_fed/places.csv" docs/Ai/results/classic_roll_fresh_fed_places.csv
cmp "$work/redo_fed/escapes.csv" docs/Ai/results/classic_roll_fresh_fed_escapes.csv
cmp "$work/redo_fed/pairs.csv" docs/Ai/results/classic_roll_fresh_fed_pairs.csv
cmp "$work/redo_fed/results.csv" docs/Ai/results/classic_roll_fresh_fed_results.csv
cmp "$work/redo_fed/food/summary.csv" docs/Ai/results/classic_roll_fresh_fed_food_summary.csv
cmp "$work/redo_fed/income/results.csv" docs/Ai/results/classic_roll_fresh_fed_income_results.csv
cmp "$work/redo_fed/builders.csv" docs/Ai/results/classic_roll_fresh_fed_builders.csv
cmp "$work/redo_nearhand/games.csv" docs/Ai/results/classic_roll_fresh_nearhand_games.csv
cmp "$work/redo_nearhand/influence.csv" docs/Ai/results/classic_roll_fresh_nearhand_influence.csv
cmp "$work/redo_nearhand/structures.csv" docs/Ai/results/classic_roll_fresh_nearhand_structures.csv
cmp "$work/redo_nearhand/losses.csv" docs/Ai/results/classic_roll_fresh_nearhand_losses.csv
cmp "$work/redo_nearhand/places.csv" docs/Ai/results/classic_roll_fresh_nearhand_places.csv
cmp "$work/redo_nearhand/escapes.csv" docs/Ai/results/classic_roll_fresh_nearhand_escapes.csv
cmp "$work/redo_nearhand/pairs.csv" docs/Ai/results/classic_roll_fresh_nearhand_pairs.csv
cmp "$work/redo_nearhand/results.csv" docs/Ai/results/classic_roll_fresh_nearhand_results.csv
cmp "$work/redo_nearhand/food/summary.csv" docs/Ai/results/classic_roll_fresh_nearhand_food_summary.csv
cmp "$work/redo_nearhand/income/results.csv" docs/Ai/results/classic_roll_fresh_nearhand_income_results.csv
cmp "$work/redo_nearhand/extensions.csv" docs/Ai/results/classic_roll_fresh_nearhand_extensions.csv
cmp "$work/redo_slip/games.csv" docs/Ai/results/classic_roll_fresh_slip_games.csv
cmp "$work/redo_slip/influence.csv" docs/Ai/results/classic_roll_fresh_slip_influence.csv
cmp "$work/redo_slip/structures.csv" docs/Ai/results/classic_roll_fresh_slip_structures.csv
cmp "$work/redo_slip/losses.csv" docs/Ai/results/classic_roll_fresh_slip_losses.csv
cmp "$work/redo_slip/places.csv" docs/Ai/results/classic_roll_fresh_slip_places.csv
cmp "$work/redo_slip/escapes.csv" docs/Ai/results/classic_roll_fresh_slip_escapes.csv
cmp "$work/redo_slip/pairs.csv" docs/Ai/results/classic_roll_fresh_slip_pairs.csv
cmp "$work/redo_slip/results.csv" docs/Ai/results/classic_roll_fresh_slip_results.csv
cmp "$work/redo_slip/food/summary.csv" docs/Ai/results/classic_roll_fresh_slip_food_summary.csv
cmp "$work/redo_slip/income/results.csv" docs/Ai/results/classic_roll_fresh_slip_income_results.csv
cmp "$work/redo_slip/sorties.csv" docs/Ai/results/classic_roll_fresh_slip_sorties.csv
cmp "$work/redo_slip/arrivals.csv" docs/Ai/results/classic_roll_fresh_slip_arrivals.csv
```
