# Choosing a recruit for the land army

On 1975 the computer picked a ballista as its favorite land unit, then a
culverin. A preference like that can send both [replacement orders](CLASSIC_STANDING_FORCE.md)
and attack requests to the siege factory. Barracks can sit idle while
the town waits for a field weapon. Spending more on the factory also
competes with the catapults intended to take down towers.

## What changed

Classic keeps its random choice. During the army update, if that
choice is a field weapon (AI kind 10), Classic checks its usual
escort candidates. It switches to a trainable alternative such as a
phalanx or pikeman if the best candidate is outside that category.
The [recruit tests](../../tools/classic_ai/land_recruit_tests.lua)
cover missing and obsolete alternatives, ordinary favorites,
other game types and epoch boundaries.

The rule applies in land games using job-based hiring, Bronze through
Industrial. Specific requests for field weapons and the ranged siege
slots still work. The log records each substitution as `army.favorite`
with the old and new names. In eight matches the log version
(`lineEscort`) repeated the trial (`fieldLine`) tick for tick. Both
players' event streams agreed after removing the added messages.

## How much did it change?

[Matched games](results/classic_land_recruits_games.csv) compare one
private seat with the same opponent, starting in Prehistoric. A pair is
counted as changed at the first different command, including refused
commands. The table sums the paired differences through each common
sample at or before 9,000 seconds. The deaths are confirmed land
citizen losses to combat. Workers and army are counts at the sample.
Exchange is the enemy's military losses less ours at replacement cost.
The net lead takes the difference in actual deposits between the players
and subtracts their difference in unit losses, including workers.

| Maps | Changed | Army | Workers | Our deaths | Enemy deaths | Deposits | Exchange | Net lead |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 10 maps, both seats | 7 of 20 | +674 | +58 | −1 | +130 | +12,668 | −11,290 | +44,281 |
| 4 fresh maps, both seats | 3 of 8 | +128 | −16 | −32 | +56 | +426 | +9,045 | +14,566 |
| Game five map, High, second seat | 0 of 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |

The High run uses the playtest map and settings with two computer
players. The original human's moves are absent. On 1973, seat two,
the last planner forecast changed but no different command reached
the simulation before the cutoff. The paired checker allows a change
in the final unpaid forecast and a smaller crew count in a valid
battery plan for the named comparisons. It still checks every order,
purchase, resource balance and simulation tick on a no-command pair.

## Repeat the decision

The [repeat table](results/classic_land_recruits_draws.csv) starts
with four seat-two cases where the original comparison changed a
successful hire. Each uses zero, one, five and ten extra draws on
both sides at the recruiting update. The checks cover the history
before the draw and the first actual change. If a hire is inserted
between two orders, the apparent opposite order in the log can shift.
In that case the same extra paid commands must still be present in
order. Removing them must restore the comparison turn.

| Difference over 16 paired runs | Mean | Median | Higher in |
| --- | ---: | ---: | ---: |
| Army about 15 minutes later | +51.8 | +45.5 | 15 |
| Army at common cutoff | +68.2 | +77 | 13 |
| Deposits | +2,579 | +239.5 | 12 |
| Our citizen deaths | −2.5 | −2.5 | 6 |
| Enemy citizen deaths | +35 | +27.5 | 14 |
| Military exchange | −1,343 | −507.5 | 7 |
| Net lead | +7,252 | +5,490 | 13 |

These repeats are selected decisions on four maps. They include their
original zero-draw games. They do not estimate a general win rate.
The 15-minute counts use the last 30-second sample before the change
and the sample 15 minutes after that.

Three more opening checks exposed important differences.

* On 1977, seat two, the 9,000-second limit gave three wins before
  and one after. With 18,000 seconds both versions won all four.
  The new army took a median 9 minutes 24 seconds longer to win.
* On 1971, seat two, the first changed request was refused for lack
  of resources. The first different accepted order came 3.078 seconds
  later. All four draws finished with more soldiers, more deposits and
  fewer citizen deaths.
* On 1974, seat one, the first changed request was also refused.
  The first different accepted order came 20.52 seconds later.
  At 18,000 seconds all eight games were losses. Citizen deaths rose
  on three draws and fell on one, a mean increase of 32 and a median
  of 69.5. On the original draw the extra 78 deaths came with a late
  collapse while cutters were working under land attack. Protecting
  or redirecting replacement workers there remains an open problem.

The extended originals include faster wins on 1975, 1961 and 1981
in seat two. On 1982 the new army won at 16,122 seconds while the
other game reached 18,000 without a winner.

## What the bigger armies lost

The [loss ledger](results/classic_land_recruits_losses.csv) reconciles
the military exchange on the 16 initial repeats. After the first
changed command our extra losses cost 16,005 and enemy losses fell
by 5,490. Towers cost us an extra 25,725. In the first five minutes
after a formal departure, the difference was 420 with a ranged siege
weapon present and 4,045 without one. Much of the remaining cost was
in reserve raids and pushes, during the attack or after the group
broke up.

The [individual deaths](results/classic_land_recruits_exits.csv)
give the preceding release, return count and time to death within
five minutes. For an extra 9,135 in losses, the stop receipt matched
the surviving group by size, first unit and ordered ID fingerprint.
Another 1,290 matched only by size. A later launch replaces the earlier
assignment. A match says what happened before the casualty. It cannot
show that an earlier retreat would have helped.

Classic now has more troops to escort siege. Getting the weapons to
the fight is a separate problem. In the two map sets, among formal
departures after a changed order with a full five minutes to observe,
18 of 23 carried a ranged engine before and 12 of 22 after. Only one
departure per version carried at least four.

The [departure study](CLASSIC_SIEGE_MUSTER.md) follows the next
step, when the army cancels its unfilled requests. A completed
weapon can miss the march if the army requested an older class.

## Reproduce one decision

Use a clean checkout of `5fcd0c5805` as the working directory.
Set `report` to the absolute path of the checkout with this report,
`out` to an empty absolute directory and `sim` to the profile-guided
[duel simulator](CLASSIC_BARRACKS_RECOVERY.md) with SHA-256
beginning `c43b19697b56`. The private seat has the same barracks
change and a zero-draw Copper marker for both strategies. The
opponent stays on the base version. Later shoreline work is absent.

```bash
set -euo pipefail
export EE_AI_EXP=deposits,spending
p="$report/tools/classic_ai/pilots/recovery"
arms="$out/arms"
banks=("$out/seat1" "$out/seat2")
mkdir -p "$arms"/rng{freeFoot,fieldLine}00 "${banks[@]}"
python3 -IB "$p/copper_roll.py" data/ai/classic_lua/main.lua "$arms/rngfreeFoot00/main.lua" 0
git show 3f6cc978d7:data/ai/classic_lua/units.lua > "$arms/rngfreeFoot00/units.lua"
cp "$arms"/rngfreeFoot00/*.lua "$arms/rngfieldLine00/"
patch -s -F0 -o "$arms/rngfieldLine00/army.lua" data/ai/classic_lua/army.lua \
    < "$p/escort_trials/fieldLine.patch"
run_army() {
    local tag=$1
    python3 -IB tools/classic_ai/local_duel.py "$out/seat2/$tag/1975" \
        --exe "$sim" --seed 1975 --seconds 9000 --random-civ \
        --candidate "$arms/$tag" --candidate-seat 2
}
for tag in rngfreeFoot00 rngfieldLine00; do run_army "$tag"; done
printf 'seed,seat,offset\n1975,2,0\n' > "$out/starts.csv"
python3 -IB "$p/copper_counterfire.py" "${banks[@]}" "$out/starts.csv" "$out/games.csv" \
    --baseline freeFoot --trial fieldLine --modules army.lua
draw_args=("$out/games.csv" "${banks[@]}")
python3 -IB "$p/decision_rolls.py" "${draw_args[@]}" --prepare "$arms"
for n in 1 5 10; do
    for arm in freeFoot fieldLine; do run_army "rng${arm}At7265051R${n}00"; done
done
python3 -IB "$p/decision_rolls.py" "${draw_args[@]}" --score "$out/draws.csv"
python3 -IB "$p/decision_forces.py" "$out/draws.csv" "${banks[@]}" > "$out/losses.csv"
python3 -IB "$p/party_exit.py" "$out/draws.csv" "${banks[@]}" > "$out/exits.csv"
```

For the other three initial cases substitute 1976, 1974 and 1961
in seat two with markers 4081868, 7981199 and 4831379 respectively.
Use a separate pair of roots for 18,000 seconds and set
`--seconds 18000` on the duel, counterfire and decision commands.
The game table lists the other seed, seat and duration combinations.
The observer patch `lineEscort.patch` includes the diagnostic used
in the default.
