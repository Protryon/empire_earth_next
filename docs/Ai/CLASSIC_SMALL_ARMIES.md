# What should an incomplete army do when its ten minutes run out?

A small column can die quickly yet keep a stronger force away from a
work site. Classic still lets these columns march. In the test that
returned them to the pool, **116 fewer members of the original groups
died, but 111 more citizens died**. Two maps accounted
for that increase. They show why replacement time alone misses part
of the value of an attack.

## Screen the actual departures

The [dispatch log](results/classic_small_armies_screen.csv) follows
79 ordinary land attacks in Classic duels. Start in Prehistoric on
seeds 2760 through 2775 with random civilizations, observing seat one
on even seeds and seat two on odd seeds. Include seat two of the
high-resource game-five setup separately. The tested side used the
[safe farm count](CLASSIC_FARM_CAPACITY.md). The other side kept
the scripts from `c0169caea9`. The simulator was the PGO build of
`6ae821827a` with combat, payment and deposit logs enabled.

Match each army's request to the roster that actually marched.
Fourteen groups on ten standard maps had fewer than twelve members,
no ranged siege and at least ten game minutes of recruitment since
the original request. Check the task and the live roster when the
deadline arrives. Three included Samson and marched unchanged. No
group on the high-resource map met the screen.

The two alternatives apply to ordinary land attacks from Copper
through Industrial. Both keep the exemption for siege and leave
explicit orders and wonder missions alone.

* `smallGuard` posts the group at home and schedules its next patrol
  check in one minute.
* `smallPool` releases the same soldiers for other duties immediately.
  Another attack can pick them up.

## Five minutes from the decision

The [paired windows](results/classic_small_armies_windows.csv) contain
the eleven affected departures on nine maps at zero, one, five and
ten extra random draws. Each comparison uses the same draw count and
the same soldiers. The three unchanged cases are recorded at zero
only and excluded below. The 44 comparisons reuse maps, so these
totals count repeated exposure to a fight. They do not estimate a win
rate. The file also includes the first 90 seconds of each fight.

| Five-minute total | March | Guard home | Return to pool |
| --- | ---: | ---: | ---: |
| Original soldiers lost out of 236 | 193 | 94 | 77 |
| Replacement cost of these losses | 14,470 | 7,865 | 6,500 |
| Enemy military cost killed by these soldiers | 6,270 | 2,200 | 4,675 |
| Military exchange across the map | −9,010 | −9,980 | +7,745 |
| Own citizens lost on the map | 195 | 294 | 306 |
| Of these, killed by the opponent | 189 | 292 | 306 |
| Opposing citizens lost on the map | 270 | 191 | 218 |
| Of these, killed by the tested player | 266 | 186 | 213 |
| Completed buildings lost | 65 | 84 | 72 |
| Resources delivered | 190,281 | 188,862 | 187,389 |

Returning to the pool improved military exchange in 32 of 44
comparisons. The mean gain was 381 resources and the median was 420.
Deliveries fell by 66 on average and 42.5 at the median. The median
change in citizen losses was zero. Looking only at the average would
hide where the orders mattered.

* On 2773 the five riders joined a larger raid when released. When
  sent out immediately they caught an incoming battery just as it
  brought down a wall. The riders died, but they disrupted the
  attack. The pool cost 58 more citizens over the four draws.
* On 2775 two departures accounted for another 63. Across the other
  seven maps the pool saved ten citizens in total.
* On 2774 the opponent lost 85 fewer citizens when the army stayed
  available. A small departure can also enable damage by other
  groups. The roster alone cannot claim those kills.

A useful follow-up is to assign a specific nearby interception when
an army is approaching a defended site. A guard at the town centre
can miss an attack already in progress at the edge of town. Measure
arrival and contact as well as how many troops stayed home.

## Reproduce the comparison

[Prepare the two seats and verify the save](CLASSIC_SAVE_REPLAY.md)
with the same simulator and scripts. Save 40 seconds before the
listed start. Allow at least five minutes after it. Each ordinary
replay matched its complete game through the stop. The fourteen
checks cover 5,611 ticks. The scorer follows the exact original
IDs and their logged upgrades. The 63 upgrades involving these
members during the observation windows all retained the group ID.

The patches in [the pilot directory](../../tools/classic_ai/pilots/recovery/escort_trials)
apply in order to `army.lua` at the pinned revision. Put the reference
overlay in `$arms/rngsafePlots00`. Keep its `main.lua` Copper marker
and the same `econ.lua` in both alternatives.

```bash
p=tools/classic_ai/pilots/recovery
for test in smallGuard smallPool; do
    mkdir -p "$arms/rng${test}00"
    cp "$arms/rngsafePlots00/"*.lua "$arms/rng${test}00/"
done
guard="$arms/rngsmallGuard00/army.lua"
pool="$arms/rngsmallPool00/army.lua"
patch -s -F0 -o "$guard" data/ai/classic_lua/army.lua < "$p/escort_trials/smallGuard.patch"
patch -s -F0 -o "$pool" "$guard" < "$p/escort_trials/smallPool.patch"
lua "$p/deadline_tests.lua" "$guard" guard
lua "$p/deadline_tests.lua" "$pool" pool

args=("$source" "$arms" "$branches" "$full" --at 8306455 --start 8346455
      --seat 2 --counts 0 1 5 10 --policies safePlots smallGuard smallPool
      --periods 90 300)
python3 -IB "$p/deadline_group.py" "${args[@]}" --prepare
# Run local_trial.py for each prepared arm except the unmodified zero control.
python3 -IB "$p/deadline_group.py" "${args[@]}" --score deadline-2773.csv
```

Here `$source` is the checkpoint run for 2773, `$full` the original
150-minute run and `$branches` the parent of the arm directories.
The scorer checks the saved state, opponent scripts, common prefix,
draw sequence, membership and observation clocks before comparing
losses. The original dispatch size and epoch in the published file
come from the screen.
