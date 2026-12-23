# Can a dock stop replacing fishing boats under fire?

**Neither hold saved wood on the two exposed coasts.** The
AI often identified the attacker correctly. By the time it
excluded a dock from production, a ship could already have
sunk several boats. The checks allow new
orders as soon as that producer looks safe again.

## What the dock knew

The [earlier test on 604](CLASSIC_COASTAL_DEFENSE.md#when-the-dock-itself-is-under-attack)
saved boats while the land army collapsed. We [retested the
idea](CLASSIC_ROLL_DEVELOPMENT.md#protecting-the-dock-after-a-delayed-launch)
on 949 and 1044, both P2, offsets 0, 1, 5 and 10, starting
in Prehistoric. Keep the [three-minute launch](CLASSIC_DOCK_TIMING.md)
in both arms and their control. Apply both filters from Copper.

* [Visible threat](../../tools/classic_ai/pilots/recovery/roll-portfire.patch)
  removes a producer when a visible armed enemy that can hurt
  a fishing boat is within weapon range plus three tiles.
* [Recent danger](../../tools/classic_ai/pilots/recovery/roll-porthold.patch)
  removes a producer if Classic knows about a hit within ten
  tiles in the last 30 seconds.

Either rule lets the other docks continue training. If no
producer remains, the request stays open. Neither can recall
a paid order. Each rule logged exclusions on six games. The
rules changed commands in four games with visible threats
and five with recent danger. A warning may leave the order
stream unchanged. The reader verified all ticks and game
events for those cases, apart from the warnings.

## Matching a sinking to a warning

For [each lost boat](results/classic_roll_dock_fire_fires.csv)
match an enemy hit to its unit ID, time and position. Require
exactly one source at that moment. The match is a diagnostic
using both logs. The AI still plays with its own vision.

Of 286 boats lost with the visible threat check, 282 had
a unique matching attacker. The AI named twelve different
threats across the games, counting each once per game.
Eleven matched an attacker on a loss. Of the 159 boats
lost to those attackers, the AI named the attacker before
107 losses, and within the preceding two minutes on 60.
Of 94 boats sunk without a delivery, 45 were lost after a
warning about the same attacker. Nothing here links a
particular paid order with a particular sunk boat.

For example, on 949 offset zero, enemy 16778749 sank boat
33555626 at minute 78.48. At minute 84.25 Classic first
named that ship when it excluded the dock at (36,29).
The first command that differed from the control came much
later at 115.54. A danger report about a different fight
could arrive sooner, but holding every order after such
reports can cost food.

## Costs on the same clocks

Each column sums the [eight games](results/classic_roll_dock_fire_games.csv).
The last sample for each map is shared by all three arms and
four rolls. This moves 1044 to minute 131.5. Its [earlier
audit](CLASSIC_DOCK_COSTS.md) included more play. Wood comes
from identical spending periods in the boat category. The
last period can end up to 32 seconds before the last town sample.

| Measure | Three-minute launch | Visible threat | Recent danger |
| --- | ---: | ---: | ---: |
| Fishing boats paid for | 353 | 369 | 369 |
| Wood spent on boats | 17,650 | 18,450 | 18,400 |
| Fishing boats lost | 259 | 286 | 282 |
| Of those, no prior food | 93 | 94 | 74 |
| Fishing food | 64,492 | 60,632 | 62,532 |
| Citizen combat deaths | 973 | 976 | 1,209 |
| Workers remaining | 664 | 607 | 560 |
| Army remaining | 221 | 178 | 184 |
| Army losses | 1,084 | 1,094 | 1,136 |
| Military exchange | +28,275 | +26,455 | +25,775 |
| Raids sent | 23 | 23 | 23 |
| Gold workers | 95 | 74 | 66 |
| Iron workers | 75 | 79 | 79 |
| Bronze payments and arrivals | 5 | 6 | 3 |
| Deposits | 449,305 | 436,809 | 429,673 |
| Opposing deposits | 872,367 | 876,646 | 874,432 |
| Deposit lead after losses | −453,012 | −474,407 | −494,984 |

The only reduction in empty losses came from recent danger
on 949, from 66 to 45. At the same cutoff the town lost
178 extra citizens across the four rolls. On 1044 the same
filter increased empty losses from 27 to 29. See the
[early payments and crew sizes](results/classic_roll_dock_fire_opening.csv).

There were no wins. At 150 minutes the original and recent
danger each lost once, and visible threat lost twice. On
1044 offset zero the original also lost after [extending
the game](results/classic_roll_dock_fire_extensions.csv)
to minute 236.1, with 10,544 earlier checks and 54,732
events matching. Other pairs still running on both sides
are unresolved. Keep both filters in the pilots. These
selected coasts offer no support for holding all production
whenever a dock is under threat.

## Reproduction

Use the [screen setup](CLASSIC_ROLL_SCREEN.md#reproduction)
through the campaign overlays. Run these commands in Bash
in a fresh workspace or reuse matching runs. The comparison
needs 24 games and one continuation.

```bash
campaign_arm late spears all roll-passage roll-late
campaign_arm yield econ all roll-leaving
campaign_arm portfireonly units all roll-portfire
campaign_arm portholdonly units all roll-porthold
for off in 00 01 05 10; do
    cp "$scripts/rngyield$off/econ.lua" "$scripts/rnglate$off/"
    for arm in portfire porthold; do
        cp -R "$scripts/rnglate$off" "$scripts/rng$arm$off"
        cp "$scripts/rng${arm}only$off/units.lua" "$scripts/rng$arm$off/"
    done
done
bank=$work/port
d=$work/dockThreat
for n in 949 1044; do
    for off in 00 01 05 10; do
        for arm in late portfire porthold; do run_game "$bank" "rng$arm$off" "$n" 2 9000; done
    done
done
python3 -I "$p/copper_invest.py" "$bank" "$d" port 949 1044
outcomes() {
    python3 -I "$p/copper_outcomes.py" "$work/port_long" \
        --pair "$bank" "$d/games.csv" late portfire --pair "$bank" "$d/games.csv" late porthold "$@"
}
outcomes --plan > "$d/plan"
while read -r n seat i arm; do
    printf -v off '%02d' "$i"
    run_game "$work/port_long" "rng$arm$off" "$n" "$seat" 18000
done < "$d/plan"
outcomes > "$d/extensions.csv"
python3 -I "$p/copper_fire.py" "$bank" "$d/games.csv" "$d/fires.csv"
cmp "$work/dockThreat/games.csv" docs/Ai/results/classic_roll_dock_fire_games.csv
cmp "$work/dockThreat/opening.csv" docs/Ai/results/classic_roll_dock_fire_opening.csv
cmp "$work/dockThreat/fires.csv" docs/Ai/results/classic_roll_dock_fire_fires.csv
cmp "$work/dockThreat/extensions.csv" docs/Ai/results/classic_roll_dock_fire_extensions.csv
```
