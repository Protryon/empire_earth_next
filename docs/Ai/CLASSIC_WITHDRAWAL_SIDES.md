# Does a retreating crew need two destinations?

**Keep the workers together.** On ten games selected
for large swings in citizen deaths, splitting the group
helped none of the first 31 redirected workers in aggregate.
Three died in two minutes under either rule. Among the
259 workers who kept the original goal, however, deaths
rose from 25 to 67.

Rerouting whole groups saved nine of 87 workers in two
minutes and eight in ten. That rests on just three changed
games. [Repeat it on new maps](CLASSIC_ROLL_DEVELOPMENT.md#keep-the-withdrawal-together-on-fresh-maps)
before deciding whether it belongs in Classic.

## When home is on the other side of the raid

In the [earlier mining test](CLASSIC_MINING_BOTH_SEATS.md#were-workers-moving-to-new-jobs)
Classic sent 32 of the same workers in opposite directions
5.757 seconds apart on 1624 P1 with one extra draw.
We [recorded positions](../../tools/classic_ai/pilots/recovery/roll-sidescan.patch)
on all four draws. The [replays](results/classic_roll_retreat_scan_games.csv)
matched every simulation tick and every gameplay event
after omitting only the added observations.

At 7,582,142 ms, an attack at (36,56) sent 43 workers
home to (24,59). The direction from 42 of those workers
to home pointed toward the mean position of the attackers.
The only qualifying alternative inside the core, (21,50),
pointed away for just three of those 42. An earlier order
had sent the crew to (46,43). That drop was outside the
24-tile core but within 17 tiles of the new hit.

Across [199 large retreats](results/classic_roll_retreat_scan_options.csv)
with more than four raiders on this map, 2,812 of 7,682
worker selections pointed toward the attackers. Even
choosing the best available safe drop for that count
inside the core could turn just 351 of the 2,812 away.
Workers can be selected repeatedly. These are directions
from the worker's current tile, with no assumption about
the path the unit actually took. A clear endpoint does
not establish a safe journey.

## Same attack, same workers

The first change under [two destinations](../../tools/classic_ai/pilots/recovery/roll-twoways.patch)
in the full game came over 42 minutes before this raid.
To measure this attack, [delay the rule](../../tools/classic_ai/pilots/recovery/roll-atraid.patch)
until the first withdrawal in the sequence. Keep this
diagnostic out of the ten-game totals. On the extra-draw
case, all 61,673 prior gameplay events matched through
the start of the turn at 7,582,142 ms. The first differing
tick check was at 7,582,541 ms. Both interventions saw
the same 43 workers.

| Where the workers went | Deaths among the 43 in two minutes | In ten minutes | Deposited by the 43 in ten minutes | All town deaths in ten minutes |
| --- | ---: | ---: | ---: | ---: |
| All 43 home | 25 | 30 | 509 | 56 |
| 38 to the drop, five home | 40 | 40 | 144 | 67 |
| All 43 to the drop | 22 | 26 | 776 | 49 |

All 38 sent separately to the drop died within two
minutes. Just sending more workers there could not
explain this. The subsequent orders also changed. When
the crew stayed together the next two reroutings sent
32 and 30 workers toward that drop again. Both split
and whole withdrawals eventually sent more workers
home under pressure. See the [groups](results/classic_roll_retreat_at_groups.csv),
[orders and losses](results/classic_roll_retreat_at_losses.csv)
and [game results](results/classic_roll_retreat_at_games.csv).
The zero-draw companion first split a different crew at
7,765,169 ms. It had no change under the whole-group rule.

## Test the rule throughout each game

Use the [registered choices](CLASSIC_ROLL_DEVELOPMENT.md#retreating-on-either-side-of-a-raid)
on 1624 P1 at 0, 1, 5 and 10 draws and on 1620 P2, 1627
P1 and 1630 P1 at 0 and 5. Both players are Classic
starting in Prehistoric, Low Continental, random
civilizations. The measured seat always uses the frozen
earlier mining rule. The opponent uses ordinary research.

Keep any chosen shelter tower. For home withdrawals with
at least 20 exposed workers and more than four raiders,
consider completed drops over ten and at most 24 tiles
from the hit. Require a land connection, no current danger
there and no visible armed enemy within eight tiles.
Consider only groups whose ordinary direction points
toward the attackers. Choose the nearest qualifying
alternative pointing away.

* `twoways` considers the subset headed toward the
  raiders based on individual positions. Only redirect
  workers for whom the new destination points away.
  Keep the original order of the idle list.
* [`oneway`](../../tools/classic_ai/pilots/recovery/roll-oneway.patch)
  tests the direction for the whole selected crew at
  its mean position. All move together.

[Match the workers](results/classic_roll_retreat_sides_groups.csv)
at the first changed withdrawal in each pair. Require
the same original roster and an exact partition on a
split. The columns have different denominators. Values
are totals within each column.

| Measure | Ordinary → split | Ordinary → whole group |
| --- | ---: | ---: |
| Changed games of ten | 9 | 3 |
| Workers at first change | 290 | 87 |
| Of those, rerouted | 31 | 87 |
| Deaths in that crew by two minutes | 28 → 70 | 37 → 28 |
| Deaths by ten minutes | 41 → 85 | 42 → 34 |
| Deposits by that crew in ten minutes | 10,873 → 9,226 | 1,657 → 2,428 |
| [Town deaths in those ten minutes](results/classic_roll_retreat_sides_losses.csv) | 140 → 185 | 75 → 63 |

All [30 games](results/classic_roll_retreat_sides_games.csv)
were undecided at 150 minutes. Compare at the last common
report per map. The map averages weight the four maps
equally despite the different draw counts.

| Measure | Ordinary | Split | Whole group |
| --- | ---: | ---: | ---: |
| Citizen deaths | 1,397 | 1,427 | 1,316 |
| Workers left | 1,046 | 1,008 | 1,086 |
| Troops left | 186 | 187 | 234 |
| Deliveries | 795,904 | 784,187 | 812,618 |
| Opponent deliveries | 1,408,893 | 1,387,983 | 1,406,851 |
| Military exchange | +51,395 | +54,870 | +48,955 |
| Mean map change in delivery lead after unit losses | — | +1,109 | +2,599 |
| Median map change | — | +1,327 | +768 |
| Median pair change | — | −675 | 0 |

On 1627 +5 alone, the whole-group policy saved 56 of the
81 lives and gained 18,347. On 1624 +1 the earlier split
saved 117 lives by the cutoff even though splitting at the
specific attack was disastrous. An early change can avert
the entire later battle. Keep both comparisons.

## Reproduction

Use the [mining setup](CLASSIC_MINING_REPLAY.md#reproduction)
through `game` and a fresh directory. Use the [guided build](CLASSIC_GUIDED_BUILDS.md#build-notes)
of `7284b8dc55`. The ten mining games can be reused from
the two-seat test. The `clearway` overlay is the version
for the next test with split handling removed. Check the
same geometric conditions in isolation.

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
make_arm sidescan roll-mining roll-sidescan
make_arm twoways roll-mining roll-twoways
make_arm oneway roll-mining roll-twoways roll-oneway
make_arm hitfork roll-mining roll-twoways roll-atraid
make_arm hithome roll-mining roll-twoways roll-oneway roll-atraid
make_arm clearway roll-clearway
for a in oneway twoways clearway; do
    lua5.4 "$p/retreat_sides_tests.lua" "$work/arms/rng${a}00/militia.lua" "$a"
done
for n in 1624 1620 1627 1630; do
    draws=(00 05)
    if [[ $n == 1624 ]]; then draws=(00 01 05 10); fi
    s=1
    if [[ $n == 1620 ]]; then s=2; fi
    for i in "${draws[@]}"; do
        for tag in mining twoways oneway; do
            game "$work/sides" "rng$tag$i" "$n" "$s" 9000
        done
    done
done
for i in 00 01 05 10; do
    game "$work/sides" "rngsidescan$i" 1624 1 9000
done
for i in 00 01; do
    game "$work/sides" "rnghitfork$i" 1624 1 9000
    game "$work/sides" "rnghithome$i" 1624 1 9000
done

bank="$work/sides"
python3 -I "$p/copper_raid_sides.py" "$bank" "$work/sideAll" 1624 1
out="$work/sidesTrial"
mkdir -p "$out"
python3 -I "$p/copper_panel.py" score "$bank" "$out/main" 1624 --offsets 0 1 5 10 --arm mining:research --arm twoways:research,militia --arm oneway:research,militia --versus mining
python3 -I "$p/copper_panel.py" score "$bank" "$out/extra" 1620 1627 1630 --offsets 0 5 --arm mining:research --arm twoways:research,militia --arm oneway:research,militia --versus mining
{
 head -1 "$out/main/games.csv"
 tail -n +2 "$out/main/games.csv"
 tail -n +2 "$out/extra/games.csv"
} > "$out/games.csv"
python3 -I "$p/copper_casualties.py" "$out/losses.csv" "$out/games.csv" --orders --base mining --roots "$bank"
python3 -I "$p/copper_outcomes.py" "${bank}_long" --pair "$bank" "$out/games.csv" mining twoways --pair "$bank" "$out/games.csv" mining oneway --plan > "$out/plan"
test ! -s "$out/plan"
python3 -I "$p/copper_exit_cohorts.py" "$bank" "$out"
out="$work/hitTest"
python3 -I "$p/copper_panel.py" score "$bank" "$out" 1624 --offsets 0 1 --arm mining:research --arm hitfork:research,militia --arm hithome:research,militia --versus mining
python3 -I "$p/copper_casualties.py" "$out/losses.csv" "$out/games.csv" --orders --base mining --roots "$bank"
python3 -I "$p/copper_outcomes.py" "${bank}_long" --pair "$bank" "$out/games.csv" mining hitfork --pair "$bank" "$out/games.csv" mining hithome --plan > "$out/plan"
test ! -s "$out/plan"
python3 -I "$p/copper_exit_cohorts.py" "$bank" "$out"
for i in 00 01; do
    cmp "$bank/rnghithome$i/1624/ticks" "$bank/rngoneway$i/1624/ticks"
done
cmp "$work/sideAll/games.csv" docs/Ai/results/classic_roll_retreat_scan_games.csv
cmp "$work/sideAll/decisions.csv" docs/Ai/results/classic_roll_retreat_scan_options.csv
cmp "$work/sidesTrial/games.csv" docs/Ai/results/classic_roll_retreat_sides_games.csv
cmp "$work/sidesTrial/losses.csv" docs/Ai/results/classic_roll_retreat_sides_losses.csv
cmp "$work/sidesTrial/groups.csv" docs/Ai/results/classic_roll_retreat_sides_groups.csv
cmp "$work/hitTest/games.csv" docs/Ai/results/classic_roll_retreat_at_games.csv
cmp "$work/hitTest/losses.csv" docs/Ai/results/classic_roll_retreat_at_losses.csv
cmp "$work/hitTest/groups.csv" docs/Ai/results/classic_roll_retreat_at_groups.csv
```
