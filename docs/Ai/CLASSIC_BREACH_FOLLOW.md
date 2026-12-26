# Remembering a breach during a counterattack

A 29-unit raid broke a wall, fought off a sortie and then spent its
next volley on the neighboring wall. The tile had been visible from
the start. Classic checked for defenders first and left the siege
routine before recording the gap. After 25 seconds without damage,
the old volley expired.

The [follow-up study](CLASSIC_BREACH_RAID.md) keeps the combat
targets, restores the gun's approach after a short fight and
limits the new wall targeting rule to raids.

## The first experiment

The [test policy](../../tools/classic_ai/pilots/recovery/escort_trials/openRoute.patch) keeps the active mission and the existing strength check.
If the target disappeared during a close fight, look at its tile. A
visible empty tile can mark a passage. Fog cannot. A replacement wall
or gate, even a foundation, closes the gap. The battery hands the fight
back to the normal combat routine. Recording the passage clears the
old path and aim cache, so a group can issue a fresh move or attack on
that same update.

For a completed wall, check the immediately adjacent visible pieces.
If they identify one axis, skip segments within ten tiles along that
axis for three minutes. Do this only if the goal is off that line.
This prevents an oblique approach from treating the next piece of
the same wall as a second barrier. Keep the existing projection test
at a corner, after removing a foundation, for older saved passages
without a direction, and when the wall itself is the goal. A visible
gap can refresh our knowledge of that tile. It cannot keep the
inferred direction alive indefinitely.

This adds no general order to [send infantry through a breach](CLASSIC_CROSSINGS.md).
The original tower screen, pursuit and withdrawal checks still run.
The experiment combines two decisions. A second test separates them.

## What happened at the wall

The [encounters](results/classic_breach_windows.csv) cover nine completed
walls and two foundations. They include earlier breaches where the first
prototype changed the route. Each row follows the original dispatch,
including unit ID changes at upgrades. `members` counts departures.
`standing` subtracts deaths through the wall loss. The window starts
immediately afterward. `party_*` credits the original soldiers,
including their confirmed kills. The other columns count the wider
fight or economy on the same clock. `aligned_targets` counts distinct
subsequent wall and gate targets on either axis within ten tiles.
It does not infer the attacker's visibility.

The roster check follows `army.swap`, `party.swap` and `push.swap`.
Only the army record names the new unit class. The other two still
identify the original soldier. An earlier count missed upgraded
attackers on 2764. Over 260 seconds that push killed 32 workers and
destroyed 14 completed buildings in each arm. Correcting the credit
changed four rows across the two observation windows. All paired
differences and map totals stayed the same.

Four encounters changed. Repeat those with zero, one, five and ten
extra random draws on the first battery update after the wall falls.
Use the same draws in each pair. The extra draws measure sensitivity within the same encounter.
Count each map once when assessing how often a situation occurs.

* **2773, raid 61.** Classic recognized the gap after 513 ms.
  Previously it selected the wall at (59,49) 28.215 seconds after
  breaking (58,49). Over 260 seconds the original party lost two
  soldiers and killed no workers. With the change all 29 survived,
  killing six iron miners and six woodcutters. Enemy deliveries fell
  from 3,959 to 3,586, including 133 less iron and 240 less wood.
  All four runs repeated the same result. The workers were
  outside the wall. Counting crossings would miss this success.
* **2772, attack 18.** Seven of twelve soldiers had already died.
  The last five died under both rules in all four repeats. The change
  accelerated the passage notice from 2.28 seconds to 228 ms but
  delayed the next tower volley. Over 380 seconds these troops killed
  one extra worker in total. Enemy military losses fell by 500 resources.
  Across the map, enemy worker deaths fell from 76 to 42.
* **2770, attack 34.** Both groups still attacked the next segment.
  Over 260 seconds the number of aligned targets dropped from two
  to one on each draw. The revised groups destroyed one tower across
  the four repeats, losing three more soldiers. The ordinary run
  also lost seven buildings elsewhere.
* **2768, attack 59, separate hiring experiment.** The next target
  changed from a wall to a tower. The group destroyed five additional
  completed structures within 170 seconds on every draw. At the
  ordinary draw, both games ended in a win. The revised attack took
  63 seconds longer to finish.

The other seven checks include a direct order to attack a wall, the
two foundations, and three cases without a passage notice in either
version. In the latter three, a group had changed assignment, switched
targets or dwindled to one survivor. The change leaves those alone.

## Full games from Pre

Use the same 16 standard maps and one high-resource map as the
[small army study](CLASSIC_SMALL_ARMIES.md), once for each attacking
seat. The private overlay stays on its original seat in every comparison.
In the reversed games the new `siege.lua` runs on the opposing seat
only. This keeps both economies and civilizations fixed. The
[duels](results/classic_breach_duels.csv) also list two supplementary
comparisons from the four-hire and eight-hire Bronze experiments
(`bronzeSpare` on 2762 and `bronzeSquad` on 2768). The table below excludes those games.

The [replay audit](results/classic_breach_histories.csv) matched all
eleven original histories over 4,938 ticks and all eleven revised
histories over 5,012 ticks, including the orders and combat events
between save and stop. The second 2768 game ended 74 ticks later.
The two arms share the observation window even when the winner
finishes at different times.

Only three of 34 comparisons changed a command. Outcomes stayed at
eight wins, eight losses and 18 time limits from the tested side.
The two perspectives share the same baseline game. The win on 2772
took 13.4 minutes longer. At the last shared sample, positive values
below favor the tested side. Delivery lead is own deposits less enemy
deposits. Each exchange is the opponent's replacement cost less ours.
The net includes all unit losses at listed prices. It excludes refunds,
lost buildings and the future income of dead workers.

| Map | Delivery lead change | Military exchange change | Worker exchange change | Net change |
| --- | ---: | ---: | ---: | ---: |
| 2772 | −3,967 | +235 | −1,900 | −5,632 |
| 2770 | +120 | +1,095 | −450 | +765 |
| 2773 | +1,085 | +1,895 | +1,800 | +4,780 |
| Total | −2,762 | +3,225 | −550 | −87 |

Across the three changed games the mean net change was −29 and
the median was +765. Across all 34 the mean was −2.56 and the median
was zero. A single win or a large swing on one map cannot establish
a general improvement in win rate.

## Which effect repeated?

The [extra full games](results/classic_breach_repeats.csv) start in
Pre. Each branch must match the earlier game through the decision,
including its command history before the marker. The two players in
a paired comparison receive identical setups, and only the tested
player draws extra numbers. Confirm the exact draw sequence on each
side of the comparison. All 18 additional games matched their shorter
replays for a combined 7,866 ticks.

| Map | Ordinary net change | 1 draw | 5 draws | 10 draws | Mean | Median |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 2772 | −5,632 | −3,195 | −6,563 | −1,455 | −4,211.25 | −4,413.5 |
| 2773 | +4,780 | +4,372 | +4,372 | +4,372 | +4,474 | +4,372 |
| 2770 | +765 | −1,552 | −4,768 | −310 | −1,466.25 | −931 |

The extra draws repeat the win on 2772, but three of four wins are
slower. Its opponent delivers more in every pair. Two problems need
separate tests. Recording an opening during a fight erased existing
targets. It also skipped the gun's usual move to the near edge when
the defenders were quickly defeated. On 2770 the second hole changed
the direction test well after the first breach. Keep the experiment
out of the default scripts. Test combat and movement independently
while leaving the original wall projection in place.

## Reproduce the comparisons

Use simulator `6ae821827a` with PGO and deposit and spending logs,
the scripts from `c0169caea9` and the [farm overlay](CLASSIC_FARM_CAPACITY.md).
The executable used here has SHA-256
`ad6d5443232bf7094d9beb5df9b59a2cd4d9e5524c3e2672aac2af7ba6f6a2ea`.
The `baseGap` arm directory is empty. It selects the saved scripts.
Use a scratch directory for the arms. The following example uses
2773, where seat two had the farm overlay and seat one attacked.

```bash
p=tools/classic_ai/pilots/recovery
mkdir -p "$arms/rngbaseGap00" "$arms/rngopenRoute00"
git show 52e8bb3c1f:data/ai/classic_lua/siege.lua > "$arms/old.lua"
broad="$arms/rngopenRoute00/siege.lua"
patch -s -F0 -o "$broad" "$arms/old.lua" < "$p/escort_trials/openRoute.patch"
args=("$source" "$arms" "$branches" "$full" --at 8306455 --start 8380313
      --draw-at 8380826 --seat 1 --control-seat 2 --counts 0 1 5 10
      --policies baseGap openRoute --periods 90 260)
python3 -IB "$p/breach_follow.py" "${args[@]}" --prepare
# Run local_trial.py for every prepared arm except the unchanged zero control.
python3 -IB "$p/breach_follow.py" "${args[@]}" --score breach-2773.csv
```

Here `$source` holds the original verified checkpoint, `$full` the
uninterrupted game and `$branches` the parent of the replay arms.
Use the clocks in the histories and windows tables for other cases.

For complete games use the same seed, civilization and start settings
with a 9,000 second limit. Each bank contains both the baseline and
the tested arm. Use `--incumbent` for a change on the other seat
and explicitly restore the old siege module on the private overlay.
The overlay keeps its `main.lua` marker and `econ.lua`. The scorer
checks the effective scripts on both seats. The label
`safePlotsNoRoute` refers to restoring the original overlay seat.

```bash
printf 'seed,seat,offset\n2773,2,0\n' > seat.csv
run=(python3 -IB "$p/breach_duels.py" "$bank1" "$bank2" seat.csv)
opts=(--siege "$broad" --baseline safePlots --reverse)
"${run[@]}" ordinary.csv "${opts[@]}" --trial safePlotsNoRoute
"${run[@]}" extra.csv "${opts[@]}" --repeat baseGap openRoute \
    --draw-at 8380826 --counts 1 5 10
```

When changing the original overlay seat, omit `--reverse` and
put the updated siege file alongside its other private modules.
Prepend `seat` to both repeat names for that layout. Each repeat
uses the arm suffix `At<time>R<count>` followed by the runner's
ordinary `00` suffix. Use `--modules econ.lua units.lua` for the
two hiring cases.
