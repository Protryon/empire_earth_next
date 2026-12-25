# Restoring barracks while infantry are still waiting

A paid training order belongs to a building. A request for a soldier
can wait in Classic's own queue for many minutes before payment.
Losing the last barracks left those requests in the queue. Asking for
more of the same class increased the waiting count without looking for
a training site again.

In ordinary land games with job-based hiring, Classic now checks
unpaid requests when there is room for more units, from Copper
onward. If the unit can train at a barracks and **none** of its
listed producers exists, Classic adds one available barracks at
the back of the normal building queue for its epoch. This works
even while saving for Bronze. A foundation
already counts. A second request cannot charge for another barracks.
Cancelled, obsolete and held requests stay out of the check. Unit
purchases still go through the normal price and population checks.

## Follow the lost building

The [game five](CLASSIC_GAME_5.md) map put the second player under
sustained pressure. The games below use Classic on both sides, with
the original civilization choices, starting resources and local
player limits. The human's commands and private chat stay out of the
experiment. Only the second player's rules change in this comparison.

The original barracks fell at 54m35.167s, just as the town reached
Copper. Use the first changed order at 3,276,926 ms as time zero.
The [building ledger](results/classic_barracks_sites.csv) matches
each successful foundation to its ID and the first paid order there.
The [queue and payment history](results/classic_barracks_after_loss.csv)
also records the first request before the builder started.

| Second player on seed 336257649 | Previous rule | Restore barracks |
| --- | ---: | ---: |
| Time from loss to a building request | 11m27.185s | 0.737s |
| Time from loss to starting the foundation | 12m23.368s | 1.759s |
| First spearman paid after the changed order | 23m28.761s | 55.161s |
| First new spearman observed | 24m01.593s | 1m27.849s |
| First hit by a new spearman | 24m21.828s | 8m27.515s |
| New spearmen observed in 15 minutes | 0 | 19 |
| New spearmen landing a hit in 15 minutes | 0 | 15 |
| Land workers at minute 117 | 1 | 110 |
| Troops at minute 117 | 0 | 10 |
| Land citizens killed in combat by minute 117 | 267 | 190 |
| Deposits by minute 117 | 33,531 | 55,200 |
| Reached Bronze | No | 91m40.844s |
| Outcome | Lost at 117m14.486s | Alive at 150 minutes |

The first five rows describe different events. The unit observer
records a soldier the first time it sees a new ID. A unit sighted
just after an intervention can have been paid for earlier. Here the
previous barracks was already destroyed. The [observed recruits](results/classic_barracks_recruits.csv)
and [individual contacts](results/classic_barracks_contacts.csv)
come from the broader replacement experiment, `freeTrainers`.
The narrower `freeFoot` produced exactly the same simulation ticks
on this map. Adding the observer reproduced all original ticks and
log lines after removing its two extra message types.

**Some early benefits precede the soldiers.** In the first minute,
14 land citizens died in the original and five in the replay. The
first change in enemy commands occurred at 3,288,673 ms. The first
new spearman had yet to appear. Building choices, movement and enemy
targeting already differed. Give the barracks credit for restoring
the ability to train, and check the later defense separately.

## Did the new building starve other jobs?

Both sides started a granary. The replacement rule delayed it by
3.064 seconds and displaced a stable. After the granary the town had
176 wood. The stable needed 225. From then until 5,015,033 ms the
town deposited another 3,405 wood. It kept paying for other jobs,
including four more granaries and five settlements. The first
recorded balance above the price was 233 at 5,012,867 ms. The stable
started 2.166 seconds later.

The earlier stable waited 23m25.697s for its first paid unit. Four
horsemen emerged before the later stable started. None had hit an
enemy by that point. At the last common sample the earlier stable
had accepted five units and the later one had accepted 18. The
replacement barracks accepted payment for 27 units before it fell
again. The timing of a building alone tells us little about what the
army could field.

Survival to the limit still left a weak town. By 130 minutes it
had 19 troops. Five minutes later it had three. At the final sample
it had 52 land workers and one soldier. The original [playtest
analysis](CLASSIC_GAME_5.md) and the replay have different end times.

## Repeat the decision

The `footDraws` panel adds zero through ten AI draws immediately
before the first changed construction order. Each [paired repeat](results/classic_barracks_draws.csv)
must reproduce the original prefix and first order, and both sides
must consume the same draws. The zero case also appears in the
ordinary games. This is one opening with eleven continuations.

| Change after the decision | Total across 11 pairs | Median paired change |
| --- | ---: | ---: |
| Citizen combat deaths in 15 minutes | −132 | −13 |
| Credits in 15 minutes, including refunds | +6,381 | +648 |
| Land workers after 15 minutes | +30 | +2 |
| Troops after 15 minutes | +157 | +15 |
| Army losses in 15 minutes | +129 | +11 |
| Citizen combat deaths by last common sample | −65 | +18 |
| Deposits by last common sample | +52,055 | +6,572 |
| Military exchange | −16,785 | −1,560 |
| Net lead after losses | +26,015 | +2,494 |

Every run paid for 19 to 30 spearmen in the first 15 minutes.
The previous rule paid for zero in all eleven. Ten continuations
lost fewer citizens during those minutes and one tied. All credited
more resources. At the longer horizon, six continuations lost more
citizens. Seven reached Bronze under each policy. Survival to
150 minutes went from two to three. The durable finding is a working
replacement queue. The longer games still show the cost of losing
reinforcements.

## Why limit the change to barracks?

Here are the [119 matched comparisons](results/classic_barracks_games.csv)
over 21 panels. They share openings and opponents. Each uses one
unchanged seat. Check [the first 1, 5 and 15 minutes of fighting](results/classic_barracks_combat.csv),
[work during the same game](results/classic_barracks_work.csv)
and [short economic windows](results/classic_barracks_windows.csv)
before using the end totals. An empty `order_ms` means no changed
game command. These comparisons require matching simulation ticks
when no order changed.

* `copperForce` and `copperSync` tried spending through the Bronze
  reserve during a defense. The latter tried to refill the spent
  material before the limiting resource would be ready. From
  3,833,643 to 4,685,687 ms on the second seat,
  combat killed 81 land workers with the original policy, 38 with
  the first alternative and 42 with the second. Both still lost
  sooner. Four other first-seat starts cost 148 more lives with
  the first rule. The second saved 95 on one start and lost 91
  extra on another. Neither fixed the missing production site.
* `keepBarracks` remembered whether there had been a barracks.
  `demandBarracks` checked for spearmen in the queue. Both put a
  replacement first and produced the same result on the problem
  map. `forceBarracks` and `syncBarracks` added that request to
  the respective spending trials. The latter looked strong on the
  original continuation. In the eleven repeats it reached Bronze
  seven times, the same as `demandBarracks`, and survived to the
  limit twice versus three times. The replacement stands on its own.
* `landTrainers` put a barracks, range, stable or siege factory
  at the front for any eligible request. On seed 1956 a stable
  displaced a university. The match ended with 118 additional
  citizen combat deaths. `backTrainers` kept the original order
  ahead of new requests. It left 1956 unchanged and altered two
  out of twenty games. On 1974 a replacement siege factory went
  up 3.078 seconds earlier. Both versions fielded six catapults
  in 15 minutes. Five on each side of the comparison hit an enemy.
  The earlier building got a hit sooner but that town ultimately
  lost 98 more citizens. This comparison gives no reason to blame
  those catapults for the collapse.
* `lineBarracks` required a unit with only one listed producer.
  It missed the spearman because a pagoda can also train one.
  `trainFoot` checks for **any existing producer** before adding
  a barracks. This fixed the pressure case and left all twenty
  ordinary starts unchanged.
* `freeTrainers` and `freeFoot` repeat the broad and narrow checks
  on top of [safer hiring](CLASSIC_HIRING_CENTERS.md). Both saved
  the second town through minute 150 and left the other seat's
  comparison unchanged. The broad version changed two of the
  twenty Low starts, 1974 and 1976. By the last common sample they
  lost 117 extra citizens in combat and deposited 4,587 less.
  Every simulation tick matched the original under the narrow
  rule on twenty Low and six High starts. High and
  Low describe starting resources. On High 1974 the AI requested
  the same barracks 12.312 seconds earlier without paying any
  sooner. Its needs ledger rose by 225 wood while immediate demand
  rose by the discounted 191 wood. The scorer tracks
  each earlier request separately until both sides request the
  same building. It requires exact wood differences, exact other
  log fields and identical ticks for these games.

The new default is `freeFoot`. This addresses a specific recovery
failure. There is no evidence here of a general increase in win
rate. The other training buildings need their own tests, especially
when a replacement would displace a more important purchase.

## Replay

Start from the [reserve setup](CLASSIC_MINE_RESERVES.md#replay)
through the definition of `run_reserve_game` on `5fcd0c5805` in a
new directory. Use the same PGO executable with SHA-256 beginning
`c43b19697b56` and `EE_AI_EXP=deposits,spending`. This stages the
changes in one seat only. Keep the two High banks separate from
the Low games.

```bash
make_variant oreSingle visibleFree
for tag in copperForce copperSync demandBarracks keepBarracks \
    landTrainers backTrainers lineBarracks trainFoot; do
    make_variant oreSingle "$tag"
done
make_variant copperSync syncBarracks
make_variant copperForce forceBarracks
make_variant visibleFree freeTrainers
make_variant visibleFree freeFoot
for tag in oreSingle visibleFree copperForce copperSync demandBarracks \
    keepBarracks landTrainers backTrainers lineBarracks trainFoot \
    syncBarracks forceBarracks freeTrainers freeFoot; do
    stage_units "$tag"
done
cmp "$arc/freeFoot.lua" "$report/data/ai/classic_lua/units.lua"

banks=("$out/player1" "$out/player2")
mkdir -p "${banks[@]}"
run_pressure() {
    local seat=$1 name=$2
    python3 -IB tools/classic_ai/local_duel.py "$out/player$seat/$name/336257649" \
        --seed 336257649 --resources high --exe "$sim" --seconds 9000 \
        --opponent-civ "Kingdom of Israel" --reference "$HOME/game-5.log" \
        --local-player-limits --candidate "$arms/$name" --candidate-seat "$seat"
}
printf 'seed,seat,offset\n336257649,1,0\n336257649,2,0\n' > "$out/starts.csv"
for seat in 1 2; do
    for arm in visibleFree freeFoot freeTrainers; do
        run_pressure "$seat" "rng${arm}00"
    done
done
for arm in freeFoot freeTrainers; do
    python3 -IB "$p/copper_counterfire.py" "${banks[@]}" "$out/starts.csv" \
        "$out/$arm.csv" --baseline visibleFree --trial "$arm" --modules units.lua --replace-units
    python3 -IB "$p/playtest_economy.py" matched "${banks[@]}" "$out/$arm.csv" "$out/$arm-work.csv"
    python3 -IB "$p/counter_pressure.py" "${banks[@]}" "$out/$arm.csv" "$out/$arm-pressure.csv"
done
python3 -IB "$p/factory_sites.py" "${banks[@]}" "$out/player-sites.csv" \
    "$out/freeFoot.csv" "$out/freeTrainers.csv"
replay=("$out/freeFoot.csv" "${banks[@]}" --counts {0..10})
python3 -IB "$p/decision_rolls.py" "${replay[@]}" --prepare "$arms"
for arm in visibleFree freeFoot; do
    for n in {1..10}; do
        run_pressure 2 "rng${arm}At3276926R${n}00"
    done
done
python3 -IB "$p/decision_rolls.py" "${replay[@]}" --score "$out/footDraws.csv"
python3 -IB "$p/barracks_recovery.py" "$out/footDraws.csv" "${banks[@]}" "$out/history.csv"
python3 -IB "$p/replacement_recruits.py" "$out/freeTrainers.csv" "${banks[@]}" --prepare "$arms"
for arm in visibleFree freeTrainers; do run_pressure 2 "rng${arm}Born00"; done
python3 -IB "$p/replacement_recruits.py" "$out/freeTrainers.csv" "${banks[@]}" --score "$out/observed.csv"
```

Use the policy names, seats and seeds in the games table to repeat
each panel. Keep the private reference outside the checkout. Seed
336257649 always uses the player setup above. All other games use
`--random-civ`, with `--resources high` only for `highFoot`.
For the older repeats use the two `oreSingle` comparisons with
`demandBarracks` and `syncBarracks` on the same second seat.
For the other recruit observations use the changed orders in
`backTrainersAll`, seat one on 1974 and 1976. Do not include
untouched seats as extra cases in the repeat counts. The game
scorer verifies the original history, the draw scorer checks the
point of intervention and the observer checks the entire match.
