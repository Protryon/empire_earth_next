# Should Classic wait for reinforcements under fire?

The [study of heavily escorted siege](CLASSIC_SCREENED_SIEGE.md)
separates a one-fighter selection from one new order to join a
teammate already on the target.

**Gather the riders while the town still has a screen.** With two or
more riders close to home, a short rally often put more weapons on
the guns at once. A single rider waiting for a reinforcement that
might never arrive cost time. In regular matches even four riders
starting together could fail to cross town. The rally remains an
experiment. The [existing flank](CLASSIC_CAVALRY_FLANK.md) runs
first in all the later trials.

[Game five](CLASSIC_GAME_5.md#counterattack-work-list) prompted this
test. In that game all 27 direct responses issued one new order
each. Only 17 different soldiers received them. At the late attack
the Stable was training spear cavalry one at a time. Losing eight of
them to seven Phalanx kills and a tower shows why counting dispatches
is a poor measure of relief. A Bronze spear rider takes 43 seconds to
train. A 15-second wait cannot turn an empty Stable into four riders.

## Test the order separately from the budget

The [battle runner](CLASSIC_BATTLES.md) uses the real simulation.
Each pair has the same ground, time limit, upgrades, attack, initial
guard, scheduled arrivals and players. The controller sees only
the units already on the map. A late arrival appears on its assigned
tile on the first update at or after its time. The scorer checks
unit identities, types, seats, positions, timing, initial state and
the end of the fight. It rejects a displaced reinforcement.

* `trickle` starts one of eight defenders on the map. Try pairs, one
  at a time and late batches, with Bronze swords or spear cavalry.
  The attacking force ranges from two guns with four escorts to
  four with 30. `bronze` also tests a lone guard without any more
  help and all eight ready at the start, from both seats.
* `mixed` adds a small screen of infantry and shooters, then varies
  the guns, escorts and riders across three technology levels.
  `town` fixes four guns and 30 escorts, with 12, 18 or 24 defenders
  in open or walled towns. Both use two towers and a rear Barracks.
  The first reinforcements arrive at 39 or 58 seconds. The initial
  mixed run alternated seats with this timing, so compare the orders
  within each start. The confirmation crosses both factors.
* `stable` has six Bronze riders in total and three, nine or 18 foot
  soldiers. Make two, four or six riders available immediately. The
  rest arrive 43 seconds apart. These three starts share a cleared
  footprint. This models the production interval without the
  construction, economy or travel from a real Stable.
* `short` checks variants against the smaller mixed attacks and the
  smaller Stable attacks with later arrivals. It reuses starts.

The [discovery results](results/classic_counter_panels.csv) cover
1,752 simulated engagements across 23 comparisons. The comparisons
share 258 distinct control starts and durations. Repeated controls
gave identical initial and replay hashes. Each policy is compared
with the standard direct response on its own starts.

| Trial | Pairs | Guns destroyed | Guards lost | Towers lost | Rear lost | Defense gain |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Just wait for four, trickle | 18 | 21 → 20 | 104 → 105 | 26 → 28 | 5 → 6 | −1,055 |
| Allow four to attack at once, trickle | 18 | 21 → 24 | 104 → 105 | 26 → 25 | 5 → 5 | +895 |
| Gather four behind the post, trickle | 18 | 21 → 26 | 104 → 91 | 26 → 26 | 5 → 6 | +3,975 |
| Gather four, Bronze with eight riders | 24 | 40 → 52 | 135 → 119 | 32 → 24 | 3 → 3 | +10,520 |
| Gather only melee riders, mixed | 36 | 29 → 37 | 254 → 234 | 53 → 46 | 23 → 20 | +8,880 |
| Keep the same riders, short | 36 | 56 → 65 | 234 → 218 | 35 → 28 | 16 → 11 | +9,710 |

Defense gain prices mobile and structure losses on both sides.
Positive is better for the defender. It is the reduction in the
attacker's `total_net`. The [subgroups](results/classic_counter_sizes.csv)
overlap. In the Stable panel Classic destroyed 32, 37 and 41 guns
with two, four and six riders already present. Gathering riders
including lone defenders (`musterLance`) changed that to 29, 42 and 46.
The advance warning and the force already available both matter.

## New layouts and both players

`crewReceipt` starts with at least two available melee riders within
14 tiles of town and keeps the same roster as it charges. It looks
for four together behind the post, releases at close contact or on
the first check at or after 15 seconds and tracks that group for up
to 24 seconds. Riders already committed elsewhere are excluded.
This version adds member IDs to the `crewLance` release report.

For the new Stable and mixed layouts a late arrival could appear off
its tile. Earlier checks also found the displacement. We spaced the
entry lanes two tiles apart for both policies and reran the complete
panels. No results from the interrupted runs are included. The large
town layouts kept the original spacing. These seeds are new. The
attack sizes and timing are familiar.

| [Fresh comparisons](results/classic_counter_holdout.csv) | Pairs | Guns destroyed | Guards lost | Towers lost | Rear lost | Gain | Better / worse |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Stable, 1919 | 54 | 113 → 110 | 492 → 504 | 51 → 50 | 21 → 20 | +620 | 14 / 15 |
| Mixed, 1933 | 72 | 60 → 65 | 506 → 482 | 106 → 103 | 46 → 43 | +8,050 | 35 / 17 |
| Large town, 1887 | 72 | 62 → 68 | 1,296 → 1,296 | 133 → 133 | 25 → 25 | +3,370 | 21 / 18 |

Across these 198 pairs the mean gain was 61, the median zero.
There were 70 improvements, 50 regressions and 78 ties. In the
large attacks every defender died under both policies. The extra
siege kills raised the attacker’s replacement cost. Tower and
Barracks losses stayed the same in aggregate.

* The number of distinct mobile defenders hitting siege in the
  first ten seconds after the first mobile hit, summed across
  encounters, rose from 409 to 483. The count of accepted
  single-unit commands fell from 704 to 469. Mobile contact came
  later, with the mixed median rising from 39.8 to 56.0 seconds
  among fights reaching the guns.
* The trial waited in 130 fights. Ten buildings fell in the three
  seconds after a wait check. This measures exposure during a
  decision interval. Other troops can still fight and an observed
  loss may also occur under the original orders.
* Of 181 releases, 11 had no new attack receipt. There were 9
  singles, 35 pairs, 49 trios and 77 orders for four. Follow the
  [first named team](results/classic_counter_charges.csv) with at
  least one accepted order for up to 60 seconds. In 140 such
  charges, 97 teams hit their designated gun, 79 got at least two
  members on it and 57 delivered the last hit. Blank fields mean
  there was no qualifying charge. A crew member can already be
  engaged when the rest are ordered forward. Damage to another
  target is separate. Only damage after the launch tick counts.

## Four full games with frequent responses

Use the [log check](CLASSIC_GAME_5.md#counterattack-work-list) starts
and an unmodified opponent. Only the test seat changes. Each trial
runs from the original Prehistoric start until the last common sample
or 150 minutes. We picked games that exercised the direct response
often. Two seats were already far behind when the new orders began.
These runs test activation, contact and side effects. They cannot
estimate a win rate.

* Letting one rider start the clock produced 81 wait checks, 55
  with a single rider. Twelve releases gave six single orders,
  five pairs and one group of four. In up to 900 seconds starting
  with each first changed order, citizen deaths rose from 70 to 130
  and enemy guns destroyed fell from ten to eight. Completed
  building losses fell from 80 to 60. The trials that required a
  group near the gun (`localLance`, `earlyLance`, `readyLance`)
  changed no orders across the four games.
* Recruiting near **town** changed two games. The control and
  `crewReceipt` both destroyed two enemy guns during the matched
  windows. Citizen deaths went from 100 to 134 and buildings lost
  from 45 to 51. At 1951 seat 2 the first four riders assembled in
  9.234 seconds. All received the attack order. In a minute one
  died and none dealt any damage. A Bronze tower was hitting the
  trebuchet. The target's health alone could not show whether the
  riders were getting through. At 1954 seat 2 both riders died
  after hitting other targets. The gun died to someone else.
* Requiring three riders and crediting a shrinking distance to the
  gun (`firmReceipt`) removed the second activation. The same four
  at 1951 still dealt no damage in their first minute. Find out who
  controls these riders on the trip and whether the route is open
  before using this order broadly.

[Combat records](results/classic_counter_combat.csv) use exact
clocks. Zero seconds denotes the full common clock. Other windows
begin with the first order difference and stop early at that clock.
Losses cover the whole map. `wave_` columns follow the first named
charge in that window. A final blow needs the named source.
[Full games](results/classic_counter_games.csv) retain both players,
loss values, deposits and the first different command. The
[work reports](results/classic_counter_work.csv) and
[income windows](results/classic_counter_windows.csv) use the
30-second economy samples. They combine lost citizens and boats
and include refunds in positive stock credits. A game with identical
orders contributes a full-game row and no divergence window.

## Replay

Start in the report checkout with the PGO simulator in `$sim`
(SHA-256 begins `c43b19697b56`) and a new directory in `$out`.
Keep the staged game AI at `f9b16ac64f` for the tactical runs.
Use a separate checkout or copy these tools into a clean staging
tree as in the [battle instructions](CLASSIC_BATTLES.md).
Each patch applies to the named parent. Only the trial seat loads it.

```bash
p="$PWD/tools/classic_ai/pilots/recovery"
b="$PWD/tools/classic_ai/battles"
git show 372b171512:data/ai/classic_lua/militia.lua >"$out/turnMiner.lua"
git show 5a25fda3d8:data/ai/classic_lua/militia.lua >"$out/logRiders.lua"
while read -r parent rule; do
    cp "$out/$parent.lua" "$out/$rule.lua"
    patch --batch -F0 "$out/$rule.lua" <"$p/escort_trials/$rule.patch"
done <<'EOF'
turnMiner waitFour
turnMiner waveFour
turnMiner postFour
postFour postThree
logRiders musterLance
musterLance musterLance3
logRiders localLance
localLance earlyLance
localLance readyLance
readyLance backLance
backLance boldLance
backLance townLance
townLance fortLance
townLance sideLance
townLance pressLance
sideLance wideLance
townLance crewLance
crewLance firmLance
crewLance crewReceipt
firmLance firmReceipt
EOF
# One discovery comparison
python3 -IB "$b"/reinforcements.py prepare mixed "$out/mixed.json"
python3 -IB "$b"/run.py "$out/mixed" --exe "$sim" --replay "$out/mixed.json" \
    --trial-militia "$out/musterLance.lua" --jobs 2 --seconds 195
python3 -IB "$b"/reinforcements.py report "$out/mixed" "$out/mixed.csv" \
    --name musterLance --panel mixed --by men epoch
# Check both players on the three new layouts
while read -r suite seed seconds gap; do
    python3 -IB "$b"/run.py "$out/$suite" --exe "$sim" --suite "$suite" \
        --seeds "$seed" --both-seats --jobs 2 --seconds "$seconds" \
        --arrival-spacing "$gap" --trial-militia "$out/crewReceipt.lua"
    python3 -IB "$b"/reinforcements.py report "$out/$suite" "$out/$suite.csv" \
        --name crewReceipt --by label guards men --charges "$out/$suite-first.csv"
done <<'EOF'
stable 1919 240 2
mixed-relief 1933 195 2
town-relief 1887 210 1
EOF
```

For full games use the [game five benchmark](CLASSIC_GAME_5.md#reproduce-the-paired-games)
at `27927bb664`. Reuse its `rnghome00` directory with zero draws.
Use the recovery tools from this report for scoring.

```bash
cd "$benchmark"
export EE_AI_EXP=deposits,spending
printf 'seed,seat,offset\n1954,2,0\n1951,2,0\n1961,1,0\n1952,2,0\n' >"$out/four.csv"
head -n 3 "$out/four.csv" >"$out/two.csv"
for rule in logRiders musterLance localLance earlyLance townLance readyLance crewReceipt firmReceipt; do
    pairs="$out/four.csv"
    if [[ $rule == crewReceipt || $rule == firmReceipt ]]; then pairs="$out/two.csv"; fi
    policy="rng${rule}00"
    cp -R "$out/rnghome00" "$out/$policy"
    cp "$out/$rule.lua" "$out/$policy/militia.lua"
    while IFS=, read -r seed seat offset; do
        python3 -IB tools/classic_ai/local_duel.py "$out/9000-$seat/$policy/$seed" \
            --random-civ --exe "$sim" --seconds 9000 --seed "$seed" \
            --candidate "$out/$policy" --candidate-seat "$seat"
    done < <(tail -n +2 "$pairs")
    if [[ $rule == logRiders ]]; then continue; fi
    python3 -IB "$p"/copper_counterfire.py "$out"/9000-{1,2} "$pairs" "$out/$rule.csv" \
        --baseline logRiders --trial "$rule" --modules militia.lua --from-start --replace-militia
    python3 -IB "$p"/playtest_economy.py matched "$out"/9000-{1,2} "$out/$rule.csv" "$out/$rule-work.csv"
    python3 -IB "$p"/counter_pressure.py "$out"/9000-{1,2} "$out/$rule.csv" "$out/$rule-pressure.csv"
done
```
