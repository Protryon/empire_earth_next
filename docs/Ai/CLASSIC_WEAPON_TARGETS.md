# Can a Classic soldier hurt its target?

**In 16 games the army chose an immune target 4,063 times.**
The affected troops were Sampsons, heavy rams and one Canine Scout.
A valid attack command can still do zero damage. Checking the
damage table eliminated these choices. Keeping siege useful once
it has stopped chasing an impossible target remains a separate problem.

These are experiments on Classic from `d0bfe824d1`, with Mining.
See [the original plan](CLASSIC_ROLL_DEVELOPMENT.md) and
[the review that prompted this check](CLASSIC_STRATEGY_REVIEW.md).

## How often it happens

The two AIs started in Prehistoric on Continental, Low resources,
1713–1728, one seat per map and the ordinary draw. The observer
checked each choice against the unit's ammunition and the target
family in the game data. Every observed replay had to match the
unobserved ticks and events apart from the observation itself.
A second observer repeated the test on the corrected script.

| Soldier | Incompatible choices before | After |
| --- | ---: | ---: |
| Sampson | 2,428 | 0 |
| Heavy ram | 1,590 | 0 |
| Canine Scout | 45 | 0 |

The controller tried to send 3,960 of the original choices. Others
kept an earlier aim. These are repeated decisions over time. The
[first shared units](results/classic_weapon_soldiers.csv) are 11
Sampsons, three rams and one dog. Follow them for up to ten minutes
from the first affected choice through the earlier game end. Later
rosters can contain the same ID for different soldiers.

* Repeated attacks on the first immune target fell from 112 to zero.
  Thirteen of the fifteen died in either branch.
* Their total recorded damage fell from 43,043 to 31,607. Of that,
  10,412 and 7,348 hit buildings that had received deliveries. An
  inappropriate pursuit could still put the unit near a building it
  could damage. Check where the siege units move next.
* On [eight of the sixteen maps](results/classic_weapon_games.csv)
  the command stream changed. Over all sixteen, the mean change in
  delivered resource lead after unit losses was +1,209, the median
  was zero and dropping the best map gave −537. Our citizens suffered
  183 fewer combat deaths, our buildings 54 fewer losses. The enemy
  lost two fewer citizens. Military exchange improved by 635 total.
  The [one unequal time limit](results/classic_weapon_extension.csv)
  became a loss on both sides. Both policies had two wins, three
  losses and eleven mutual time limits.
* On [the separate High resources game](results/classic_weapon_high.csv),
  seed 1323416794 in seat two, one Sampson supplied 205 bad choices and
  the change removed all of them. He dealt no damage either way in
  the follow-up. The lead fell 35,334 and our citizens took 92 more
  losses. This is a warning against projecting the Low result onto
  other starts.

`weapons` checks both remembered and new aims, cancels a stale attack
if the soldier is still pursuing it and has no better target, and
avoids issuing a move to the entire party when an incompatible
member is waiting. It applies to Classic land groups from Copper
in normal games. A fresh panel uses 1729–1744 in both seats with
0, 1, 5 and 10 extra Copper draws. Keep the targeting check and
the consequences for the larger force visible separately.

## Fresh maps and both sides

Keep the candidate in the lab. Fixing the impossible orders was a
real improvement to target selection. Changing the movement of a
whole party to protect one idle member was a separate choice. This
trial included both, so it cannot isolate the cause of the losses.

We ran 128 pairs on the 16 fresh maps above, both seats, four Copper
draws, Low resources from Prehistoric. The 150-minute cut uses the
last common sample. Continue a lone timeout on the same seed and
check the prefix. Five continuations left each policy at seven wins,
seven losses and 114 pairs still capped. Only 58 pairs changed orders.
Keep the other 70 in the estimate. Average seats and draws on each
map before taking the median or removing one map.

| Per game, change less control | Mean | Median map | Mean dropping any map |
| --- | ---: | ---: | ---: |
| Delivery lead after losses | −1,094 | −93 | −1,517 to −422 |
| Military exchange | −423 | −108 | −568 to −248 |
| Own citizens killed | −2.28 | +0.13 | −3.74 to −0.48 |
| Enemy citizens killed | −0.80 | −0.06 | −1.67 to −0.11 |
| Own military losses | +3.25 | +3.88 | +1.95 to +5.39 |
| Enemy military losses | −2.13 | −0.62 | −3.49 to −1.27 |
| Completed buildings lost to the enemy, excluding barriers | −1.77 | −1.88 | −2.57 to −1.23 |
| Army at the cut | −1.20 | −0.12 | −1.98 to +0.07 |

The delivery result changed sign across draws on 12 of 32 map and seat
combinations. The ordinary
draw alone gave −3,606, over three times the full mean loss. A single
bad game cannot explain the negative military exchange. The bootstrap
interval for the delivery lead still includes zero. In a follow-up,
change the target of the affected soldier alone and keep the escort's
orders intact.

The [control purchase audit](results/classic_weapon_confirm_orders.csv)
counts accepted single-factory training orders for Catapult (4028),
Trebuchet (6029) and Basilisk (7000), on the selected seat. Just 13 of
128 controls ordered any of these weapons. Eight first ordered one
after 140 minutes. In all, they ordered eight Catapults, one Trebuchet
and 30 Basilisks. An order need not finish training or reach the fight.
Use a separate [factory test](CLASSIC_SIEGE_PRODUCTION.md) and
[assault drills](CLASSIC_ESCORT.md) to measure those steps.

[Games and continuations](results/classic_weapon_confirm_games.csv) ·
[Map results](results/classic_weapon_confirm_maps.csv) ·
[Outlier checks](results/classic_weapon_confirm_extremes.csv) ·
[Mirrored controls](results/classic_weapon_confirm_control.csv)

## Should siege go straight for a settlement?

[Leaving siege at home](results/classic_weapon_reserve.csv) changed
three of sixteen games. [Picking a nearby structure in a mixed
fight](results/classic_weapon_breach.csv) changed two, one with only
15 seconds left. Both use `weapons` as the control. The other game
looked promising. On 1727 the order at 65:50 put two Sampsons on a
settlement. It fell 110 seconds later. Our soldiers killed 23 more
citizens by the matched endpoint and our side won sooner.

[Replay that order](results/classic_breach_draws.csv) with 0 to 10
extra draws immediately before group 16 acts at 3,950,094 ms. We
checked the script bytes, matching random values, common prefix,
first different order, both soldiers and the intended building.
Every case follows the same favorable opening. These are eleven
variations of **one already winning battle**.

| Result across the eleven replays | Existing targets | Send Sampsons to settlement |
| --- | ---: | ---: |
| Median time until the first damaging hit on any target | 86.0 s | 47.4 s |
| Settlement destroyed by two minutes | 0 | 3 |
| Settlement destroyed by ten minutes | 3 | 3 |
| Other barracks destroyed by ten minutes | 9 | 3 |
| Settlement destroyed by twenty minutes | 10 | 6 |
| Enemy metal delivered through this settlement by ten minutes | 420 | 405 |
| Enemy wood delivered through it by ten minutes | 3,705 | 3,951 |
| Sampsons killed in ten minutes, out of 22 | 11 | 14 |

The [two buildings](results/classic_breach_buildings.csv) tell us
why the faster first hit is insufficient. The settlement had received
only 30 wood in the prior five minutes. The direct order drew eleven
repair orders in two minutes. On their previous route, the
[Sampsons](results/classic_breach_units.csv) were already attacking
a barracks. Across the whole enemy economy,
[metal deliveries](results/classic_breach_after.csv) rose 2,538
in ten minutes, increasing in ten of eleven replays. At twenty
minutes the enemy had lost 102 fewer citizens.

Both policies won all eleven games. The direct order finished
sooner seven times, by a median 6:20 over all draws. Its matched
endpoints had 97 more enemy citizen deaths, nine more of our own
and a mean lead gain of 978. The sign changed with the scoring time.
Keep the forced order experimental. Test the current value of the
defended site and alternative targets before committing both siege
units. A working metal drop-off merits a different decision from
this lightly used wood site.

## Reproduction

Follow [the pilot setup](CLASSIC_STRATEGY_REVIEW.md#reproduce-the-new-pilots)
and [the additional overlays](CLASSIC_ROLL_DEVELOPMENT.md#reproduce-the-response-pilots).
Use `weapons` as the reference for `keepback` and `breach`. For the
contact study use the ordinary main script for the Copper draw.
Build the extra arms in a fresh directory. Each output directory
provides its `main.lua` and `lib/groups.lua` for the tested seat.

```bash
python3 -I "$p/copper_dispatch.py" "$pilot_bank" "$work/breach" breach {1713..1728}
python3 -I "$p/copper_dispatch.py" "$pilot_bank" "$work/keepback" keepback {1713..1728}
python3 -I "$p/copper_breach_case.py" prepare \
    "$work/arms/rngweapons00/lib/groups.lua" "$work/arms/rngbreach00/lib/groups.lua" \
    "$work/arms/rnghome00/main.lua" "$work/cases"
```

Run these twenty arms on 1727 in seat two for 9,000 seconds in
the same bank. Use `python3 -I "$p/copper_breach_case.py" score
"$pilot_bank" "$work/contact" 0 {1..10}` to include the original
comparison.
