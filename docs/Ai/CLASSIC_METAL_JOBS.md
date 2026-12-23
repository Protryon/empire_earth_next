# Can a scout tell when the town already has enough mines?

**The extra search got more iron on five selected maps.**
The survey that checked job openings also left the scout
alone in all six games on two well-supplied maps. That
makes it worth a [fresh comparison](CLASSIC_ROLL_DEVELOPMENT.md#test-the-job-check-on-new-maps).
It remains a pilot. Early gold deliveries fell and the
military exchange got worse.

## What the scout knows

[The existing survey trial](CLASSIC_ROLL_REFINEMENTS.md)
looks for an idle land explorer when a town in Copper
or Bronze needs a metal and has fewer than three crews
assigned to it. The standard limit is six per mine.
This trial (`third`) can send the explorer across town
even with a known mine waiting for more workers.

We registered [two alternatives](CLASSIC_ROLL_DEVELOPMENT.md#distance-and-open-jobs-on-a-metal-survey).

* [`arc`](../../tools/classic_ai/pilots/recovery/roll-arc.patch)
  minimizes the sum of squared distances to town and to
  the explorer among up to four eligible destinations.
* [`quarry`](../../tools/classic_ai/pilots/recovery/roll-quarry.patch)
  keeps the `third` route. It [counts metal jobs](../../tools/classic_ai/pilots/recovery/roll-room.patch)
  within 40 tiles of town, in active resource centers.
  A known, accessible open site counts for a full crew.
  A site under threat counts only workers already there.
  Empty or inactive sites count for zero. Check iron and
  gold independently. The scout goes only when a needed
  metal lacks both miners and known jobs.

All three trials leave normal exploration available. None
of these rules knows where a resource is hidden.

## First two offsets

Use 1194 P2, 1207 P2, 1211 P2, 1228 P1 and 1238 P2 at
offsets zero and five. We chose these for past shortages,
long trips or repeated crossings. The last two columns
use the final sample shared by each map's games.

| Across ten games | Survey orders | Tiles requested | New iron sites nearby that filled | Iron delivered | Gold delivered |
| --- | ---: | ---: | ---: | ---: | ---: |
| Normal explorer | 0 | 0 | — | 63,588 | 89,295 |
| Third crew | 35 | 899.0 | 8 | 87,112 | 96,815 |
| Shorter route | 37 | 848.6 | 7 | 93,913 | 95,087 |
| Check jobs | 33 | 876.4 | 8 | 89,652 | 98,697 |

The [distances](results/classic_roll_ore_first_distances.csv)
are straight lines to each requested tile. A later command
does not prove arrival. One order per variant had no later
command in the log. The summed waits for the rest were
41.0, 38.1 and 39.5 minutes respectively. A [nearby site](results/classic_roll_ore_first_sites.csv)
first appeared within eight tiles of the requested goal
and three minutes of the order, then filled before the
end of the first half hour of Copper. Another unit can
reveal the deposit. Use the [full games](results/classic_roll_ore_first_games.csv)
to compare all mines, including the controls.

On 1194 with no extra draws, the shorter route cut the
[requested distance](results/classic_roll_ore_first_orders.csv)
from 106.4 to 31.6 tiles. On 1238 it increased that
distance from 121.6 to 144.4. No nearby iron site filled
on that offset under `arc`. We kept the job check and
dropped the new route.

## All four offsets on the same maps

The [twenty games per policy](results/classic_roll_ore_all_games.csv)
include those ten. Recompute the common cutoff using all
four rolls. The first half hour starts at the Copper
callback and stops early if the shared sample comes first.
Three full crews requires three sites at their worker
limit in the same supply report.

| Measure | Normal | Third crew | Check jobs |
| --- | ---: | ---: | ---: |
| Survey orders | 0 | 68 | 63 |
| Games with three full iron crews | 6 | 15 | 15 |
| Games with three full gold crews | 17 | 13 | 13 |
| New iron sites that filled in the first half hour | 3 | 15 | 16 |
| Iron delivered in the first half hour | 34,214 | 41,329 | 41,457 |
| Gold delivered in the first half hour | 50,438 | 47,679 | 47,822 |
| Iron delivered through cutoff | 141,786 | 176,042 | 186,218 |
| Gold delivered through cutoff | 184,587 | 194,404 | 198,812 |
| Deposits | 1,691,065 | 1,861,340 | 1,869,338 |
| Enemy deposits | 2,243,936 | 2,161,206 | 2,137,735 |
| Military exchange | +76,515 | +55,985 | +44,160 |
| Deposit lead after losses | −553,906 | −303,431 | −276,662 |
| Workers left | 1,624 | 1,871 | 1,850 |
| Army left | 630 | 570 | 669 |
| Citizen combat deaths | 1,799 | 1,594 | 1,582 |
| Military losses | 3,147 | 3,078 | 3,386 |
| Reached Bronze | 15 | 16 | 16 |

[Compared to the ordinary player](results/classic_roll_ore_all_home.csv),
the job check increased iron deliveries on average on all
five maps. The adjusted deposit lead rose in 15 pairs,
fell in four and was unchanged in one. The mean change
was +13,862 per game, versus +11,039 on ordinary rolls.
Dropping any one map gave +7,425 to +16,195. Resampling
the five maps gave a descriptive 95% interval of +5,846
to +27,000. The weakest roll per map gained 15,977 on
average. Deaths rose on two maps, including 65 additional
citizens on 1211.

**Most of the benefit is already present in the first
survey.** [Against `third` alone](results/classic_roll_ore_all_third.csv)
the job check changed the score on only two maps. The
mean gain of 1,338 hides a loss of 5,240 on ordinary draws
and a loss of 370 in the mean of the weakest rolls.
It [removed five trips](results/classic_roll_ore_all_distances.csv)
and preserved all 15 [nearby iron sites](results/classic_roll_ore_all_sites.csv)
that reached full staffing by the early cutoff.

All three policies lost three games on 1228 with 17 games
unresolved across the five maps. The [two extensions](results/classic_roll_ore_all_extensions.csv)
on that map lost at minute 152.45 after matching every
earlier tick and gameplay event. No policy won outright.

## What if the mines are already staffed?

On [1217 P1 and 1218 P2](results/classic_roll_ore_supplied_games.csv)
at offsets 0, 5 and 10 the original survey made just
[one diversion](results/classic_roll_ore_supplied_orders.csv).
The next explorer order came 61.56 seconds later. On 1217
with five extra draws the diversion actually helped the
adjusted score by 6,648 despite no new nearby mine. The
job check kept all six games identical to ordinary play.
Both sides of each comparison won four times and reached
the limit twice.

## Reproduction

Start with the [first screen](CLASSIC_ROLL_SCREEN.md#reproduction)
through the overlay functions. Keep the same two hospital
players, engine and maps. The following Bash commands use an
empty directory. Reuse a matching game if it has already run.

```bash
campaign_arm third explore all roll-clear roll-third
campaign_arm arc explore all roll-clear roll-third roll-arc
campaign_arm room resource all roll-room
campaign_arm quarry explore all roll-clear roll-third roll-quarry
for off in 00 01 05 10; do
    cp "$scripts/rngroom$off/resource.lua" "$scripts/rngquarry$off/"
done
bank=$work/metal
long=$work/metal_long
short=(1194 1207 1211 1228 1238)
for n in "${short[@]}" 1217 1218; do
    seat=$((1 + n%4/2))
    offsets=(00 01 05 10)
    if [[ $n = 1217 || $n = 1218 ]]; then offsets=(00 05 10); fi
    for off in "${offsets[@]}"; do
        arms=(home third quarry)
        if [[ $n != 1217 && $n != 1218 && ( $off = 00 || $off = 05 ) ]]; then arms+=(arc); fi
        for arm in "${arms[@]}"; do run_game "$bank" "rng$arm$off" "$n" "$seat" 9000; done
    done
done
compare_mines() {
    local label=$1 d=$work/metal_$1 n seat i arm off name
    shift
    local mode=--jobs
    local variants=(--arm home --arm third:explore)
    local pairs=(--pair "$bank" "$d/games.csv" home third)
    if [[ $label = first ]]; then
        mode=--metals
        variants+=(--arm arc:explore)
        pairs+=(--pair "$bank" "$d/games.csv" home arc)
    fi
    variants+=(--arm quarry:explore,resource)
    pairs+=(--pair "$bank" "$d/games.csv" home quarry)
    python3 -I "$p/copper_panel.py" score "$bank" "$d" "$@" "${variants[@]}" --versus home
    python3 -I "$p/copper_routes.py" "$bank" "$d/games.csv" "$d" "$mode"
    python3 -I "$p/copper_outcomes.py" "$long" "${pairs[@]}" --plan > "$d/plan"
    while read -r n seat i arm; do
        printf -v off '%02d' "$i"
        if [[ ! -s $long/rng$arm$off/$n/report.json ]]; then
            run_game "$long" "rng$arm$off" "$n" "$seat" 18000
        fi
    done < "$d/plan"
    python3 -I "$p/copper_outcomes.py" "$long" "${pairs[@]}" > "$d/extensions.csv"
    for name in games distances sites orders; do
        cmp "$d/$name.csv" "docs/Ai/results/classic_roll_ore_${label}_$name.csv"
    done
    if [[ $label = supplied ]]; then test ! -s "$d/extensions.csv"
    else cmp "$d/extensions.csv" "docs/Ai/results/classic_roll_ore_${label}_extensions.csv"; fi
}
compare_mines first "${short[@]}" --offsets 0 5
compare_mines all "${short[@]}" --offsets 0 1 5 10
compare_mines supplied 1217 1218 --offsets 0 5 10
for original in home third; do
    python3 -I "$p/copper_stability.py" "$original" quarry "$work/metal_all/games.csv" > "$work/$original.csv"
    cmp "$work/$original.csv" "docs/Ai/results/classic_roll_ore_all_$original.csv"
done
```
