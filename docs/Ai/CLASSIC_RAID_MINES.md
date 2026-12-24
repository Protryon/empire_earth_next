# Choosing a mine as a land raid's destination

Workers killed [near a mine](CLASSIC_MINE_RECOVERY.md)
often left a long gap in production. Can the raiders see
enough to choose that destination? In the first test
they changed target in only two games. Short-term memory
helped one party hit a working mine. Neither experiment
increased the number of recent miners killed near their
patch. Keep the ordinary destinations for now.

## Which orders changed?

Run the four [selected maps](CLASSIC_ROLL_DEVELOPMENT.md#choose-a-staffed-mine-before-leaving-for-the-next-target)
1545, 1554, 1555 and 1559 from Prehistoric at Copper offsets
0, 1, 5 and 10 against ordinary Classic. These were picked
for the number of mine incidents in earlier logs. Do not
generalize an economic or military gain from this sample.
Compare each policy separately to the same 16 controls.
All three policies finished with 11 wins, five unresolved
games and no losses through minute 150.

* [Current sight](../../tools/classic_ai/pilots/recovery/roll-pit.patch)
  requires three visible, busy enemy citizens within two
  tiles of one nonempty gold or iron patch. A busy citizen
  might be doing another job. The game hides enemy jobs
  from the AI.
* [Recent sight](../../tools/classic_ai/pilots/recovery/roll-hint.patch)
  uses the [90-second test](CLASSIC_ROLL_DEVELOPMENT.md#give-a-party-one-minute-and-a-half-to-use-a-mine-sighting).
  Three enemy citizens must have been seen at the patch
  within two seconds of each other. The AI remembers no
  activity, rejects older reports on visible tiles and
  skips a mine within six tiles of the ordinary destination.

Both apply only to a landed Classic raid picking its next
destination from Copper. Skip known tower coverage, the
previous goal, unreachable land and a site within arrival
distance. Prefer a larger crew, then a shorter straight
line. Keep the usual launch, pursuit and retreat decisions.

| First diversion | Previous destination | Mine | Earlier five minutes | Following five, ordinary / trial | Next five, ordinary / trial |
|---|---|---|---:|---:|---:|
| Current, 1555 P2 +10 | 37,36 | 38,35 iron | 165 | 15 / 30 | 180 / 90 |
| Current, 1559 P2 +10 | 65,68 | 85,65 gold | 75 | 60 / 60 | 0 / 0 |
| Recent, 1554 P2 +0 | 59,34 | 50,43 iron | 180 | 150 / 15 | 75 / 150 |
| Recent, 1559 P2 +5 | 80,61 | 85,65 gold | 75 | 0 / 0 | 0 / 0 |

The [current sight traces](results/classic_roll_pit_goals.csv)
show only a one-tile shift on each axis on 1555. Both
parties dealt three hits within three tiles of the mine.
On 1559 the ordinary party chose 86,68 about 51 seconds
after the other party targeted the mine. Neither had
recorded contact within three tiles. A different target
can change a route even when the party never reaches it.

In the [recent sight traces](results/classic_roll_hint_goals.csv),
the first choice on 1554 used seven citizens last seen up
to 48 seconds earlier. The party dealt 13 hits within
tiles, compared with zero. A second diversion occurred
for a later party in the game. On 1559 there was no contact
near the site in either run. A third game, 1545 at zero
draws, first changed at 84.67 minutes, after the shared
78-minute sample. Its diversion is included in the count
of orders only.

## Did this cut the enemy's metal income?

| Across the 16 games per policy | Ordinary | Current | Recent |
|---|---:|---:|---:|
| Games with different commands | 0 | 2 | 3 |
| New destinations through cutoff | 0 | 2 | 3 |
| Raids in the roster trace | 182 | 185 | 184 |
| Enemy citizens killed by these raids | 804 | 811 | 819 |
| Working or recently paid miners among them | 162 | 161 | 163 |
| Linked deaths within three tiles | 31 | 30 | 30 |
| Enemy gold and iron delivered | 195,166 | 196,669 | 194,304 |
| Own citizen combat deaths | 121 | 115 | 121 |
| Military exchange | −20,495 | −17,020 | −12,555 |
| Adjusted deposit lead | +631,701 | +638,969 | +639,656 |

See the [current sight games](results/classic_roll_pit_games.csv)
and [parties](results/classic_roll_pit_raids.csv) alongside
the [recent sight games](results/classic_roll_hint_games.csv)
and [parties](results/classic_roll_hint_raids.csv).
On 1554 the initial gap of 135 iron fell to 60 over ten
minutes. On the other map using recent sightings both
players denied the mine already. Enemy metal was down
862 in the second trial, about 0.44 percent. Neither
policy shows a reliable improvement in access to mines.

The [reader](../../tools/classic_ai/pilots/recovery/copper_raid_sites.py)
tracks the first changed goal through the party's end,
the common cutoff or ten minutes, whichever comes first.
It follows swaps in the party roster. A hit dealt locates
the victim. A hit taken locates the raider. An absence of
recorded hits cannot establish an absence of soldiers.
Payments use the enemy's last accepted gathering orders
and actual deposits. These logs are for analysis only.

## Reproduction

Use the [screen setup](CLASSIC_ROLL_SCREEN.md#reproduction)
through the overlay functions. The two trial arms change
only the shared group script in the tested seat.

```bash
group_arm() {
    local rule=$1 name=$2 tmp dir off
    tmp=$(mktemp -d)
    mkdir -p "$tmp/classic_lua/lib"
    cp "$base/lib/groups.lua" "$tmp/classic_lua/lib/"
    (cd "$tmp" && git apply --no-index --whitespace=error "$p/roll-$name.patch")
    for off in 00 01 05 10; do
        dir="$scripts/rng$rule$off"
        mkdir -p "$dir/lib"
        cp "$scripts/rnghome$off/main.lua" "$dir/"
        cp "$tmp/classic_lua/lib/groups.lua" "$dir/lib/"
    done
    unlink "$tmp/classic_lua/lib/groups.lua"
    rmdir "$tmp/classic_lua/lib" "$tmp/classic_lua" "$tmp"
}
group_arm pit pit
group_arm hint hint
bank=$work/early_fresh
maps=(1545 1554 1555 1559)
for n in "${maps[@]}"; do
    for off in 00 01 05 10; do
        for arm in home pit hint; do
            run_game "$bank" "rng$arm$off" "$n" "$((1+n%4/2))" 9000
        done
    done
done
for arm in pit hint; do
    out=$work/${arm}Screen
    python3 -I "$p/copper_panel.py" score "$bank" "$out" "${maps[@]}" \
        --offsets 0 1 5 10 --arm home --arm "$arm:lib/groups" --versus home
    python3 -I "$p/copper_raid_sites.py" "$bank" "$out" "$arm"
    python3 -I "$p/copper_outcomes.py" "$work/early_fresh_long" \
        --pair "$bank" "$out/games.csv" home "$arm" --plan > "$out/plan"
    test ! -s "$out/plan"
done
cmp "$work/pitScreen/games.csv" docs/Ai/results/classic_roll_pit_games.csv
cmp "$work/pitScreen/raids.csv" docs/Ai/results/classic_roll_pit_raids.csv
cmp "$work/pitScreen/goals.csv" docs/Ai/results/classic_roll_pit_goals.csv
cmp "$work/hintScreen/games.csv" docs/Ai/results/classic_roll_hint_games.csv
cmp "$work/hintScreen/raids.csv" docs/Ai/results/classic_roll_hint_raids.csv
cmp "$work/hintScreen/goals.csv" docs/Ai/results/classic_roll_hint_goals.csv
```
