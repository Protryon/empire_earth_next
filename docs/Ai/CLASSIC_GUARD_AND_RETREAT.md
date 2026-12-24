# What happens when guards stop chasing and raiders turn home?

**Keep the existing pursuit rule.** Limiting the chase improved
military exchange and cost 394 extra citizen deaths in 32
comparisons. Discounting the food needed to replace those
citizens can turn the average resource lead positive. The
workforce, army and buildings still suffered. Changing the first
step of a retreat has a stronger case for a fresh test.

## Common conditions

Use [the eight planned maps](CLASSIC_ROLL_DEVELOPMENT.md#test-pursuit-and-the-first-raid-step-with-current-guards)
1633–1640, Low Continental, random civilizations and Classic on
both sides from Prehistoric. Rotate the tested seat between maps.
Use the same 32 ordinary games as the [repair experiment](CLASSIC_FOOD_REPAIRS.md).
Both players use the current guard and dock rules of `7284b8dc55`.
Both new decisions apply from Copper outside Deathmatch.

For each comparison, take the last sample common to all four
draws and both policies on a map, through minute 150. Average
the 0, 1, 5 and 10 draw pairs inside each map before taking the
median map. All four offsets on 1634 ended in defeat before
the policy acted. All other comparisons hit the time limit.
The resource lead after unit losses measures position and can
move without a win.

| Change from ordinary play | [Pursuit limit](results/classic_roll_boundary_influence.csv) | [First step home](results/classic_roll_slip_influence.csv) |
|---|---:|---:|
| Changed orders before cutoff | 28 / 32 | 23 / 32 |
| Average resource lead | −320 | +2,423 |
| Median map | +453 | +1,306 |
| Median pair, all / affected | 0 / +104 | 0 / −2,561 |
| Positive / negative maps | 4 / 3 | 4 / 2 |
| Positive / negative pairs | 14 / 14 | 10 / 13 |
| Mean leaving out one map | −3,067 to +2,449 | +1,040 to +3,536 |
| Military exchange, average / median map | +680 / +811 | +776 / 0 |
| Extra land citizens killed, average / median map | +12.31 / +9.75 | +1.44 / +0.38 |
| Workers left, average / median map | −4.16 / −4.25 | +2.94 / +3.38 |
| Soldiers left, average / median map | −3.00 / +1.50 | +0.97 / +0.38 |

## Where the extra deaths occurred

[The pursuit limit](../../tools/classic_ai/pilots/recovery/roll-boundary.patch)
stops an army or reserve defending a post inside the home claim
from picking or continuing a fight with a target outside it.
Other posts keep their ordinary rules. This revisits an
[older decision sensitive to outliers](CLASSIC_HISTORICAL_REVIEW.md).

From the first changed command, compare the same [ten minutes
and remaining time](results/classic_roll_boundary_losses.csv) in
each game. All extra counts below are differences between
the trial and the control. The first three distance bands partition
the deaths. Other labels can overlap.

| Citizen deaths | First ten minutes | Later |
|---|---:|---:|
| All | 64 → 68 | 1,036 → 1,426 |
| Town distance through 12 | +2 | +168 |
| Distance 13–24 | −9 | +119 |
| Distance 25 or more | +11 | +103 |
| No friendly soldier within ten tiles | −13 | +288 |
| Nearest friendly armed tower at distance six or less | +2 | +195 |
| Moving at death | −6 | +282 |
| Mining at first contact | +1 | +26 |

[Log distances](../../crates/ee_sim/src/ai/next_game.rs) are
rounded down from tile coordinates. A tower nearby does not
establish that it could hit the attacker. The data identify
later trouble in town as well as losses farther away. They
cannot tie every later death to the first skipped pursuit.

Of the 390 extra later deaths, [328 occurred during food
abundance](results/classic_roll_boundary_places.csv). The rate
during those periods rose from 2.64 to 3.85 per thousand
citizen-minutes. Approximate time at risk by holding the previous
sample's citizen count and income class until the next. Split
intervals at the first changed command and ten minutes later.
Classify a death with the last sample strictly before it.

### Does replacing citizens cheaply rescue the rule?

Use [the same food test on both sides](CLASSIC_CITIZEN_VALUES.md).
For the whole game, the count of well-fed citizen losses rose by
333 for us and 47 for the enemy. The [paired changes](results/classic_roll_guard_price_pairs.csv)
thus recover at most 286 times 50 food in the score. This
is enough to change the average when replacement food is
[valued below about 14](results/classic_roll_pursuit_prices.csv).

| Food per well-fed death | Average lead | Median map |
|---:|---:|---:|
| 50 | −320 | +453 |
| 25 | −96 | +584 |
| 0 | +127 | +716 |

No individual map switched the sign of its average lead.
Even with free food, dropping one map can take the mean to
−2,422 or +2,751. Six maps had more citizen losses. The
[positions](results/classic_roll_boundary_games.csv) also show
30,067 fewer resources delivered. Enemy-attributed [completed
building losses](results/classic_roll_boundary_structures.csv)
excluding barriers grew from 833 to 984. Keep [raid and assault
results](results/classic_roll_boundary_sorties.csv) separate
from the value of the whole army.

## Did soldiers really get home?

[One direct step](../../tools/classic_ai/pilots/recovery/raidlate.patch)
moves a fleeing land raid toward home before asking for the
ordinary route. The [observer](../../tools/classic_ai/pilots/recovery/roll-arrivals.patch)
follows the initial soldier IDs even after release from the raid.
It records the first observed entry into the original home circle,
checking at intervals of at least five seconds through five
minutes. A brief visit between samples can be missed. A missing
unit may have died or changed owner. Require every simulation
checksum and other gameplay event to match the run without the
observer, and check identical starting rosters and destinations.

On 1640 at ten extra draws, the first four move orders matched
and a command changed 30.78 seconds after the retreat began.
The route cache is refreshed after 30 seconds. The [arrival
reader](../../tools/classic_ai/pilots/recovery/copper_arrivals.py)
checks an accepted move of a soldier in a unique active party
for a delayed change. Measure from the start of its withdrawal.

| First affected withdrawals, 23 pairs | Ordinary | Direct first step |
|---|---:|---:|
| Soldiers in group | 296 | 296 |
| Already home | 42 | 42 |
| Outside at start | 254 | 254 |
| Entered within one minute | 184 | 191 |
| [Entered within five minutes](results/classic_roll_slip_arrivals.csv) | 208 | 214 |
| Missing before a recorded return | 45 | 40 |
| Still outside at timeout | 1 | 0 |

Seven parties brought back more soldiers, five fewer and 11
the same number. The largest gain was two. Four parties
were already out when Copper began. For the other 19 the
full attack records show 47 citizens killed before withdrawal,
including nine current or recent miners, in each arm. During
the withdrawal until release, lost military value rose from
2,835 to 3,075. These clocks differ from the five-minute
arrival check.

Across [all raids from Copper](results/classic_roll_slip_sorties.csv)
the launch count rose from 252 to 266, citizen kills from 369
to 381 and kills of current or recent miners fell from 85 to
73. Losses after withdrawal but before release fell from 17,885
to 15,380. These later parties can differ in size and composition.

[Worker deaths](results/classic_roll_slip_losses.csv) fell by
eight in the first ten minutes and rose by 54 later, including
[46 more far from town](results/classic_roll_slip_places.csv).
The [towns](results/classic_roll_slip_games.csv) collected
36,707 more resources and lost [20 more completed buildings](results/classic_roll_slip_structures.csv)
excluding barriers. Check the [new games](CLASSIC_ROLL_DEVELOPMENT.md#fresh-test-of-the-food-check-and-first-retreat-move)
for actual returns, military exchange and worker survival before
deciding whether to keep the change.

## Reproduction

Use [the pinned setup](CLASSIC_MINING_REPLAY.md#reproduction)
through the `game` function, with the same [guided build](CLASSIC_GUIDED_BUILDS.md)
for each run. Start with an empty experiment directory.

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
make_arm boundary roll-boundary
make_arm slip raidlate
make_arm journey roll-arrivals
make_arm return raidlate roll-arrivals
for n in {1633..1640}; do
    for off in 00 01 05 10; do
        for tag in home boundary slip; do
            game "$work/boundary" "rng$tag$off" "$n" "$((1 + n % 4 / 2))" 9000
        done
    done
done
bank="$work/boundary"
for tag in boundary slip; do
    out="$work/edge_$tag"
    python3 -I "$p/copper_panel.py" score "$bank" "$out" {1633..1640} --arm home --arm "$tag:lib/groups" --versus home
    python3 -I "$p/copper_outcomes.py" "$work/long" --pair "$bank" "$out/games.csv" home "$tag" --plan > "$out/plan"
    test ! -s "$out/plan"
    python3 -I "$p/copper_influence.py" "$out" --games "$out/games.csv" --trial "$tag"
    python3 -I "$p/copper_casualties.py" "$out/losses.csv" "$out/games.csv" --orders --base home --roots "$bank"
    python3 -I "$p/copper_loss_places.py" "$bank" "$out"
    python3 -I "$p/copper_structures.py" "$bank" "$out/games.csv" "$out/structures.csv" --completed
    python3 -I "$p/copper_sorties.py" "$bank" "$out"
done
out="$work/edge_slip"
python3 -I - "$out/games.csv" > "$work/observe" <<'PY'
import sys, csv
for row in csv.DictReader(open(sys.argv[1])):
    if row["policy"] == "slip" and row["order_ms"] and int(row["order_ms"]) < int(row["sample_ms"]):
        print(row["seed"], row["seat"], row["offset"].zfill(2))
PY
while read -r n seat off; do
    for tag in journey return; do
        game "$work/escapes" "rng$tag$off" "$n" "$seat" 9000
    done
done <"$work/observe"
python3 -I "$p/copper_arrivals.py" "$bank" "$work/escapes" "$out"
python3 -I "$p/copper_loss_value.py" "$work/guardPrices" \
    --study boundary "$bank" "$work/edge_boundary/games.csv" home - \
    --study slip "$bank" "$work/edge_slip/games.csv" home -
cmp "$work/edge_boundary/games.csv" docs/Ai/results/classic_roll_boundary_games.csv
cmp "$work/edge_boundary/influence.csv" docs/Ai/results/classic_roll_boundary_influence.csv
cmp "$work/edge_boundary/structures.csv" docs/Ai/results/classic_roll_boundary_structures.csv
cmp "$work/edge_boundary/losses.csv" docs/Ai/results/classic_roll_boundary_losses.csv
cmp "$work/edge_boundary/places.csv" docs/Ai/results/classic_roll_boundary_places.csv
cmp "$work/edge_boundary/sorties.csv" docs/Ai/results/classic_roll_boundary_sorties.csv
cmp "$work/edge_slip/games.csv" docs/Ai/results/classic_roll_slip_games.csv
cmp "$work/edge_slip/influence.csv" docs/Ai/results/classic_roll_slip_influence.csv
cmp "$work/edge_slip/structures.csv" docs/Ai/results/classic_roll_slip_structures.csv
cmp "$work/edge_slip/losses.csv" docs/Ai/results/classic_roll_slip_losses.csv
cmp "$work/edge_slip/places.csv" docs/Ai/results/classic_roll_slip_places.csv
cmp "$work/edge_slip/sorties.csv" docs/Ai/results/classic_roll_slip_sorties.csv
cmp "$work/edge_slip/arrivals.csv" docs/Ai/results/classic_roll_slip_arrivals.csv
cmp "$work/guardPrices/pairs.csv" docs/Ai/results/classic_roll_guard_price_pairs.csv
cmp "$work/guardPrices/prices.csv" docs/Ai/results/classic_roll_pursuit_prices.csv
```
