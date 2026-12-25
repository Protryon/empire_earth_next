# When to leave an outpost undefended

In [game four](CLASSIC_GAME_4.md), Yellow retasked 27 soldiers
and later committed 21 more to a single unfinished barracks.
The builder had died, the stable and town center were gone and
the barracks still had one hit point at teardown. Its 21-man
reinforcement was almost the entire remaining field army.

## What changes in Classic

From Copper onward, leave a distant unfinished building to its
fate when it is the only building in its cluster and the crew
has left. Apply this to land aid, the choice of a town guard,
and again when a waiting group receives its assignment. A
scheduled review releases an existing defense commitment the
same way it would release one for a lost town. That does not
cancel a fight in progress.

* Keep aid at home, within two guard radii (24 tiles), and
  anywhere a finished building or a second building remains.
* Keep aid if any citizen within 12 tiles is building, working,
  fighting, idle, moving locally or has an unknown destination.
  A worker walking away counts as gone only with an active move
  to a known destination outside those 12 tiles.
* Keep the existing decisions for allies, deathmatch, air and
  naval missions. No new saved state or timers are needed.
* A declined assignment prints `classic_lua aid.empty` with
  the town ID and coordinates. Multiple checks can refer to one
  site. Count actual `army.aid` and `army.task` orders separately.

The live log cannot reconstruct the entire cluster or every
nearby worker at those two instants. We exercised both choices
in [the Lua tests](../../tools/classic_ai/aid_tests.lua), including
a worker who stayed to build, a crew on its way home, a delayed
counterattack, and an existing commitment. The duel below is a
separate measured case.

## A builder goes home on 1728

Player one placed a settlement 56 tiles from home at (98, 54)
at 6,042,572 ms. The builder received an order to move back to
(50, 84) just 2.052 seconds later. At 6,049,754 ms, the control
assigned group 18, seven soldiers, to the foundation. Its first
orders were to fight on the way. At the next group report the
destination had changed from (55, 80) to (98, 54). The group
center was still 52 tiles from that destination. The
unfinished settlement fell at 6,065,543 ms.

A 12-second exemption for workers fleeing combat only delayed
the dispatch. The group still went at 6,057,962 ms while the
builder was walking home. Checking the actual destination
prevented both dispatches. In the original draw the group was
still seven strong when sent to a choke five minutes later,
and then to a different town. It finally disappeared at
7,566,182 ms, 22 minutes 49 seconds after the original group.

### How often the order changed

We compared 28 Prehistoric starts at the
[earlier mining release](CLASSIC_MINING_LIVE.md) with and without
this one rule. Twenty-six repeated every command, tick and
ordinary game event. On 1696 in seat two, three declined checks
removed an empty package. A single status line counted one fewer
package, with identical ticks and commands. Only 1728 changed
orders. The comparison includes some deliberately chosen
positions, so use it to check the boundaries of the rule.
It cannot estimate how often this situation arises in live play.

## Does this keep up military pressure?

We repeated the same decision with zero through ten extra Lua
draws just before choosing whether to dispatch. Both arms of
each pair take the same draws. All 22 games lost the foundation
at the same millisecond. In all eleven controls group 18 was
gone after 147.744 seconds. In all eleven changed games it kept
its original assignment and outlasted the control. The median
gain in observed group lifetime was 15 minutes 44 seconds.
On draw six all seven members were still present in the final
report. This is a test of one position, with one opening and
one opponent.

The [short windows](results/classic_aid_after.csv) and
[land forces](results/classic_aid_forces.csv) show the trade.
Each cell gives mean change, then median change, relative to
dispatching. The force counts are armed land units at the last
shared view. Military exchange values enemy military losses
less our own, at replacement cost.

| Minutes since order | Our force | Enemy force | Citizens lost | Buildings lost | Military exchange | Enemy citizens killed by new raids |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 2 | −2.3 / −2 | +3.5 / +4 | 0 / 0 | 0 / 0 | −332 / −390 | 0 / 0 |
| 10 | −2.0 / −2 | −0.2 / −2 | −0.5 / 0 | +1.0 / +1 | −387 / −485 | +4.4 / +3 |
| 20 | +9.5 / +15 | +16.5 / +15 | +1.1 / 0 | +2.1 / +2 | +407 / +445 | +0.6 / +2 |

The old order sent troops through an active fight. They were
near (65, 68) forty seconds after dispatch, close to farms
and a granary under attack. The new assignment kept them
near (55, 80). **Ten of eleven replays lost more buildings
in the next 20 minutes.** There is a reason to try defending
the farms directly. Rejecting an empty destination alone
does little to decide where the troops are needed.

At [150 minutes](results/classic_aid_games.csv), every game
was still undecided. Seven pairs gained in deliveries less
unit losses relative to the opponent, with mean +550 and
median +634. Removing the single best draw leaves a mean
of −277. The new arm lost 10.2 more citizens on average
(median +7), delivered 791 less itself (median −1,368)
and saw the opponent deliver 2,057 less (median −1,139).
New raids killed 4.9 fewer enemy citizens on average by
the cap (median unchanged). The extra enemy raids and losses
on the original draw were not a reliable estimate of the
size of the effect.

We extended the original pair and the timer alternative to
300 minutes and verified the shorter games' tick and event
prefixes. All three timed out. The delivery lead was −41,336
originally, −57,251 with the destination test and +72,190 with
the timer that **still dispatched**. The destination rule
addresses a specific way to waste a group. A sustained attack
still depends on using the group, replacing losses and choosing
a target. These runs give no independent estimate of a win rate.

## Checks and reproduction

On the then-current scripts at `5c53bcad6a`, run 1713 to
120 minutes and 1728 to 110, as control, change in seat one,
and change on both sides. There is no random offset or extra
probing in these six runs. The 1713 replays match exactly.
On 1728 the first changed command was at 6,049,754 ms and
the first changed tick at 6,050,381 ms. Both seats on the
new scripts reproduced the seat-one result. The latter game
resumed at 6,047,816 ms and 6,052,091 ms with 646 and 641
ticks respectively matching the uninterrupted continuation.

For the larger comparison use the
[pinned Classic files and pilot recipes](CLASSIC_ROLL_DEVELOPMENT.md#replacement-from-delivered-resources).
Use the same PGO executable, stock opponent, accepted command
trace, deposit and spending events throughout. Each bank below
contains `rng<arm><two-digit offset>/<seed>`. Use 150 minutes
and the usual mixed seats on 1713–28. On 1761–68 use the fresh
bank and offset zero. Use player two on 1323416794 and 1696,
player one on 1683 with offsets zero and one. For the extra
draws generate both arms with the exact `main.lua` from `home`
at offset zero, install each output as a candidate, and run
player one on 1728 starting in Prehistoric each time.

```bash
p=tools/classic_ai/pilots/recovery
python3 -I "$p"/copper_frontier.py "$bank" check postgoal {1713..1728}
python3 -I "$p"/copper_frontier.py "$high" high-case postgoal 1323416794 --seat 2
python3 -I "$p"/copper_frontier.py "$side" farm-case postgoal 1696 --seat 2
python3 -I "$p"/copper_frontier.py "$side" older-case postgoal 1683 --seat 1 --offsets 0 1
python3 -I "$p"/copper_frontier.py "$side" more postgoal {1761..1768}
python3 -I "$p"/copper_foundation.py prepare cases "$stock/army.lua" \
    "$postgoal/army.lua" "$home/main.lua"
# Run the ten extra pairs from cases/ before measuring them.
python3 -I "$p"/copper_foundation.py measure "$bank" local-aid {0..10}
```

The scorer verifies the two scripts, draw values, shared
opening, first command, site, starting group and subsequent
roster counts. Keep an unobserved end separate from a loss.
A surviving group contributes only through its last report.
`copper_forces.py` compares each player's land forces on exact
matching view times. A player and its opponent can have slightly
different view clocks. Omit sample gaps of 31 seconds or more.
`copper_after.py` reports regular economy samples and includes
all combat in each time window. Raid statistics only count
parties launched in that window and their activity before the
cutoff. A 50-minute window here ends at the shared cap.
