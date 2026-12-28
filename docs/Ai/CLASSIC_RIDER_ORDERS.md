# What happens to a requested cavalry counter

The [open-field tests](CLASSIC_GUN_COUNTERS.md) found a large
difference between twelve and fifteen Royal Cuirassiers charging
thirty guarding Musketeers. A purchase goal is only the first
step. Track the riders from accepted orders to hits near each other.

## Small matched trials

Use the last eight pairs in [the seat panel](results/classic_gun_line_panels.csv)
for the comparison against another gun line. The [orders and
observed troops](results/classic_gun_line_payments.csv) include the
following stages.

* Find the largest single opponent's remembered force of armed gun
  infantry that names the current rider's AI kind in its counters.
  Repeated entries in the counter list do not multiply the headcount.
* At eight sightings, aim for half the number, rounded up and capped
  at twenty. Limit the target by six minutes of income for each
  ingredient. Count existing melee riders, paid recruits and the
  waiting list. Draw the remaining request from the next ordinary
  replacement batch.
* Keep this request distinct from the old routine cavalry orders
  that the gun line releases. The first implementation released
  its own request on the next pass. A different attempt called a
  newer function on an older base. Exclude both attempts from
  policy estimates. Neither was a game default.
* Compare accepted receipts and the largest departure to actual
  hits in the field. An upgraded veteran can join a battle without
  a fresh payment. A paid order can still be in training at cutoff.

The scoring script identifies Cuirassiers by the typed army roster,
a unit loss or a confirmed last hit. It checks party and push
membership by ID and joins roster chunks at the exact departure.
Peak contact counts unique identified riders damaging enemies
within eight tiles of a hit during the preceding twenty seconds.
It is a lower bound. A survivor who leaves no identifying record
can be invisible here. The target is a peak over a different
clock, so the two cannot establish a dispatch failure by themselves.

| Seed | Largest goal | Extra requests | All Cuirassier orders | Largest known party | Peak in combat | Lost | Soldier kills |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 3707 | 8 | 3 | 3 | 12 | 10 | 13 | 18 |
| 3716 | 13 | 6 | 40 | 7 | 5 | 33 | 25 |
| 3743 | 12 | 22 | 22 | 6 | 6 | 15 | 19 |
| 3754 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |

The table uses the run with the extra requests. On 3707 there were
already twelve identified riders in a party in the reference.
The first extra order came very late. On 3754 Renaissance was
first sampled at 179.5 minutes.

## Holding small parties

On 3743 at 8,804 seconds the raiding pool held five riders and
35 other soldiers. The reported enemy force called for seven
riders. The second trial sent the rest and kept the riders
available at home. It did this only when the raiding party could
still satisfy the minimum. It did not hold the group in place
or override an emergency.

The largest known party on that map rose from six riders to nine.
Peak contact remained six. Losses fell from 15 to 10 and soldier
kills fell from 19 to seven. On 3716 the peak stayed at five.
This makes the approach to contact a better next test than a
larger cavalry quota.

| Comparison | Pairs | Lead without wood | Raw exchange | Adjusted exchange | Civilian deaths |
| --- | ---: | ---: | ---: | ---: | ---: |
| Extra orders against earlier opponents | 2 | +1,023 / +1,023 | −595 / −595 | −372 / −372 | −1 / −1 |
| Extra orders against gun line | 4 | −2,330 / −637 | −1,255 / −790 | −1,221 / −616 | −0.25 / 0 |
| Hold small parties on top | 4 | −1,508 / −1,227 | +291 / +228 | −274 / −673 | +5.25 / +2.5 |

Read mean then median. All these runs reached their three-hour
limit. Keep the game's counter data in army selection. Neither an
unconditional half-size order nor holding small parties earned a
default here. Distinguish money spent from concentrated hits and
check what the home force can still cover.

## Reproduce

Use the [same starts and measurements](CLASSIC_GUN_ORDERS.md).
Apply the [counterwing patch](../../tools/classic_ai/pilots/campaign/counterwing.patch)
to `gunstandard` on 3707 and 3716 against the earlier opponent.
On 3707, 3716, 3743 and 3754 put `gunstandard` in both seats as
`gunmirror`. Compare `countermirror`, an identical copy of
`counterwing` in the tested seat, then
[keepriders](../../tools/classic_ai/pilots/campaign/keepriders.patch)
on top.
