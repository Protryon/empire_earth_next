# When should Classic stop sending builders to a farm?

The [playtest map](CLASSIC_FARM_PAUSE.md) is unusually
dangerous. In four Low starts the earliest pause prevented
150 of 161 repeat deaths on the way to an unfinished plot.
It also saved 121 citizens in the wider game. Waiting for a
replacement to die saved 70 repeat deaths but **cost 76
extra citizen deaths in total**. On High the same delay
saved 147 citizens in total. These are different games
after the first change. Deaths in later fights count as
costs without proving that the farm order caused them.

## Three triggers

The [first rule](../../tools/classic_ai/pilots/recovery/roll-fallow.patch)
records a worker dispatched to an unfinished farm. A death
with a killer within two minutes, while the farm is still
unfinished, suspends new assignments within squared tile
distance 32 for two minutes. Existing builders carry on.
The [second rule](../../tools/classic_ai/pilots/recovery/roll-confirmed.patch)
requires a second such death nearby during that warning.
Two workers dispatched together can satisfy it. The
[third rule](../../tools/classic_ai/pilots/recovery/roll-retry.patch)
requires a new assignment after the first death and before
the warning expires. The replacement has its own two
minutes from dispatch. In the tables these are called
`fallow`, `twice` and `retry`.

To measure the problem across all arms, count a repeat
only if the [stricter retrospective test](CLASSIC_PLOT_RISK.md)
can establish the order before first contact, the later
loss of the unfinished plot and a preceding such death
nearby in the two minutes before dispatch. A pause can
still trigger when the site will survive, or when the
worker is called elsewhere before dying. This is why
a live trigger can fire even on a map with no repeats
in [the measured history](results/classic_roll_farm_return_games.csv).
A pause notice is a check of one possible job. Several
notices can concern the same worker or plot. Measure
intervention by the first order that actually changed.

## One playtest map under two budgets

Play P2 against the same P1 spear bonuses. Start at
Prehistoric and add 0, 1, 5 or 10 draws at Copper.
Compare the policy with its own research control and use
a shared sample across all four draws in each comparison.
The ordinary High games saw three order changes per rule.
All four games changed on Low and with early mining on High.

| Start and trigger | Repeat deaths | All citizen deaths | Workers left, change | Army left, change | Mean lead change | Median draw |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Low, first | 161 → 11 | 866 → 745 | +79 | +19 | +2,365 | −46 |
| Low, second | 158 → 42 | 693 → 783 | −81 | −14 | −7,475 | −4,157 |
| Low, replacement | 158 → 88 | 701 → 777 | −99 | −19 | −4,315 | −831 |
| High, first | 94 → 9 | 579 → 559 | +14 | +24 | +8,068 | +4,030 |
| High, second | 94 → 13 | 579 → 460 | +104 | +83 | +4,685 | +3,977 |
| High, replacement | 94 → 15 | 579 → 432 | +108 | +35 | +2,734 | +3,291 |
| High with mining, first | 123 → 9 | 656 → 516 | +24 | +40 | +13,489 | +14,116 |

Counts and force sizes are totals. The last two columns
measure the change in receipts less list-price unit losses
relative to the opponent, per game. Rounded halves go away
from zero. On Low the shorter common clocks for the two
later triggers (135 and 135.5 minutes) exclude some late
losses. A comparison of totals **between** rows would be
misleading. Compare each row with its own control.

The stronger result on High with mining includes +2,343 food
and +13,358 wood delivered and +3,660 in military trade.
The High replacement rule saved the most citizens but
military trade fell by 4,255. On Low the first trigger
gained 13,969 food but military trade fell by 15,485.
Only one of the four Low controls reached Bronze by its
matched sample. The first two triggers
lost that one Bronze transition. The replacement rule kept
it, 1.81 minutes earlier. Every High game reached Bronze. The budget changes the path
to Copper as well as later play.

In the [ten minutes from the first changed assignment](results/classic_roll_farm_return_windows.csv),
deaths with the replacement rule went from 81 to 99 on
Low and 109 to 46 on High. On Low three replacement-rule
games ended in defeat by 150 minutes. The same three
[controls lost later](results/classic_roll_farm_return_extensions.csv).
The rule requiring two deaths also lost earlier than the
control twice. A cap means the result is unresolved.

## Eight other towns

Use the [four selected Low maps](CLASSIC_PLOT_RISK.md)
and four neighboring High seeds with the same two
civilizations as the playtest. All comparisons keep all
16 draws per group. The median draw is zero throughout.
The median map uses the four map averages. Deaths and
workers are changes in totals.

| Start and trigger | Changed orders in games | Mean lead change | Median map | Citizen deaths | Workers | Food delivered |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Low, first | 7/16 | −2,217 | −1,381 | −118 | −71 | −2,859 |
| Low, second | 4/16 | −3,611 | −2,814 | +18 | −38 | −9,383 |
| Low, replacement | 2/16 | +154 | 0 | −20 | −30 | −3,651 |
| High, first | 5/16 | +821 | +346 | −26 | −45 | −3,764 |
| High, second | 3/16 | +880 | +672 | −10 | +37 | −5,226 |
| High, replacement | 1/16 | +575 | 0 | −22 | +11 | +1,557 |

The [results](results/classic_roll_farm_return_results.csv)
show no strict repeat loss on any of these controls by the
shared clock. The earliest trigger reduced total deaths on
both sets but left fewer workers and less food. On 1566
at five draws defeat came at minute 135.58 instead of
191.95. The replacement trigger improved the lead in its
three affected games. That is only two maps and the Low
games lost 30 workers between them. Keep all three rules
experimental. Check survival on the original map and
look for independent cases of repeated dispatches.

## Reproduction

Use the [pinned setup](CLASSIC_MINING_REPLAY.md#reproduction)
through the `game` function, with the [guided 7284b8dc55
executable](CLASSIC_GUIDED_BUILDS.md) and an empty work
directory. The command below prepares 168 ordinary games.
The same control may appear at different scoring clocks.
That gives 124 paired comparisons, with 47 first changes.
For pairs with one cap, rerun the unfinished game to five
hours and require its checksums and decisions to match
through the original cutoff. The six continuation rows
cover four games. Run the [plot tests](../../tools/classic_ai/pilots/recovery/plot_tests.lua)
with the resource script and `near`, `confirmed` or `retry`
respectively.

```bash
arm() {
    local name=$1
    shift
    local staging="$work/patch-$name" off dir
    mkdir -p "$staging/classic_lua"
    for patch in "$@"; do
        while read -r file; do
            if [[ ! -f $staging/$file ]]; then cp "$work/classic/${file##*/}" "$staging/$file"; fi
        done < <(awk '/^--- a\/classic_lua\// {print substr($2,3)}' "$p/$patch.patch")
        (cd "$staging" && git apply --no-index --whitespace=error "$p/$patch.patch")
    done
    for off in 00 01 05 10; do
        dir=$work/arms/rng$name$off
        mkdir "$dir"
        cp "$work/arms/rnghome$off/main.lua" "$staging/classic_lua/"*.lua "$dir/"
    done
}
arm fallow roll-fallow
arm twice roll-fallow roll-confirmed
arm retry roll-fallow roll-confirmed roll-retry
arm fallowm roll-fallow roll-mining
duel() {
    local bank=$1 tag=$2 seed=$3 seconds=$4
    local settings=(--random-civ)
    case "$bank" in
        budget*) settings=(--resources low --opponent-civ "Byzantine Rome" --local-player-limits) ;;
        terraces*|hamlets*) settings=(--resources high --opponent-civ "Byzantine Rome" --local-player-limits) ;;
    esac
    local path="$work/$bank/$tag"
    mkdir -p "$path"
    python3 -I "$live/tools/classic_ai/local_duel.py" "$path/$seed" \
        --exe "$exe" --seed "$seed" --seconds "$seconds" "${settings[@]}" \
        --incumbent "$work/classic" --candidate "$work/arms/$tag" --candidate-seat 2
}
compare() {
    local bank=$1 label=$2 trial=$3
    shift 3
    local path="$work/$bank" out="$work/$label"
    local base=home original=home modules=resource,econ,build,militia
    if [[ $trial == fallowm ]]; then
        base=mining
        original=mining:research
        modules=$modules,research
    fi
    python3 -I "$p/copper_panel.py" score "$path" "$out" "$@" --versus "$base" \
        --arm "$original" --arm "$trial:$modules" --observation field.loss
    python3 -I "$p/copper_supplies.py" "$path" "$out"
    python3 -I "$p/copper_structures.py" "$path" "$out/games.csv" "$out/structures.csv" --completed --both
    python3 -I "$p/copper_casualties.py" "$out/losses.csv" "$out/games.csv" --orders --base "$base" --roots "$path"
    python3 -I "$p/copper_builders.py" "$path" "$out" "$trial" --base "$base"
    local pair=(--pair "$path" "$out/games.csv" "$base" "$trial")
    python3 -I "$p/copper_outcomes.py" "$path"_long "${pair[@]}" --plan >"$out/plan"
    while read -r n s i tag; do
        printf -v arm 'rng%s%02d' "$tag" "$i"
        if [[ ! -e "$path"_long/"$arm/$n/report.json" ]]; then
            duel "$bank"_long "$arm" "$n" 18000
        fi
    done <"$out/plan"
    python3 -I "$p/copper_outcomes.py" "$path"_long "${pair[@]}" >"$out/extensions.csv"
}
series() {
    local bank=$1 tags=$2
    shift 2
    for n in "$@"; do
        for i in 00 01 05 10; do
            for tag in $tags; do duel "$bank" "rng$tag$i" "$n" 9000; done
        done
    done
}
series budget "home fallow twice retry" 1323416794
series terraces "home fallow twice retry mining fallowm" 1323416794
series plots "home fallow twice retry" 1546 1547 1566 1570
series hamlets "home fallow twice retry" {1323416795..1323416798}
compare budget budgetCheck fallow 1323416794
compare budget twiceLean twice 1323416794
compare terraces ringHigh fallow 1323416794
compare terraces twiceRich twice 1323416794
compare terraces ringHighM fallowm 1323416794
compare plots lowCheck fallow 1546 1547 1566 1570
compare plots twiceTowns twice 1546 1547 1566 1570
compare hamlets hamletCheck fallow {1323416795..1323416798}
compare hamlets twiceFixed twice {1323416795..1323416798}
compare budget retryLean retry 1323416794
compare terraces retryRich retry 1323416794
compare plots retryTowns retry 1546 1547 1566 1570
compare hamlets retryFixed retry {1323416795..1323416798}
python3 -I "$p/copper_field_panels.py" "$work/farmLedger" --panel play_low "$work/budget" "$work/budgetCheck" home fallow \
    --panel play_low "$work/budget" "$work/twiceLean" home twice \
    --panel play_high "$work/terraces" "$work/ringHigh" home fallow \
    --panel play_high "$work/terraces" "$work/twiceRich" home twice \
    --panel play_mining "$work/terraces" "$work/ringHighM" mining fallowm \
    --panel selected "$work/plots" "$work/lowCheck" home fallow \
    --panel selected "$work/plots" "$work/twiceTowns" home twice \
    --panel neighbors "$work/hamlets" "$work/hamletCheck" home fallow \
    --panel neighbors "$work/hamlets" "$work/twiceFixed" home twice \
    --panel play_low "$work/budget" "$work/retryLean" home retry \
    --panel play_high "$work/terraces" "$work/retryRich" home retry \
    --panel selected "$work/plots" "$work/retryTowns" home retry \
    --panel neighbors "$work/hamlets" "$work/retryFixed" home retry
cmp "$work/farmLedger/games.csv" docs/Ai/results/classic_roll_farm_return_games.csv
cmp "$work/farmLedger/results.csv" docs/Ai/results/classic_roll_farm_return_results.csv
cmp "$work/farmLedger/windows.csv" docs/Ai/results/classic_roll_farm_return_windows.csv
cmp "$work/farmLedger/extensions.csv" docs/Ai/results/classic_roll_farm_return_extensions.csv
```
