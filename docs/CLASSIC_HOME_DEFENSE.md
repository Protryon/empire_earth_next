# Classic home economy and defense

The second playtest exposed two separate problems with farms. Water or
occupied tiles could spoil the initial planting. Raids could then pull
workers off completed farms. The AI now checks both the room for fields
and whether it needs to expand. The simulator records actual plantings
and staffing independently of the AI's prediction.

## What the playtest showed

- **Opening.** Four of the first five citizens received exploration orders.
  Two died across the map in the fourth minute.
- **Iron.** At 40:24, just before the storage note, the six iron gatherers
  had a reported mean distance of one tile. Two stone workers averaged 16.
  The evidence for iron was intermittent. A mine could still fall inside
  the normal six-tile allowance while paying for several tiles of travel.
- **Temples.** Classic queued the second Temple 32 seconds after queuing
  the first. Starting the second at 48:46 left three wood.
- **Defense.** At 60:25 a tower raised the estimated odds to 9.31. Classic
  sent 28 citizens and no soldiers to fight 17 raiders. At 81:21 a group
  of four went to guard a choke at (74,66), over 50 tiles from the town at
  (24,53). None of the 440 direct attack orders in the log targeted any
  of the four identified Catapults. Automatic combat can still deal damage.
- **Farm staffing.** From 85:30 to 86:30 the farmer count fell from 23 to
  nine. Seven land workers died in that interval. Workers also fled or
  fought, and the farmer count recovered to 19 a minute later. The old
  log cannot tell us exactly how many finished plots were vacant.

## What Classic does now

### Scout and support the opening

The [land opening](CLASSIC_SPEAR_OPENING.md) can train one Canine Scout
before the usual metal-dependent explorer activation. During the first
14 minutes it reserves food for ten citizens and a replacement until
there are at least 15 citizens. It absorbs an existing dog into its
exploration roster and respects a dog already in training. Idle citizens
stop receiving open-ended exploration orders in Prehistoric. The opening
can still send a citizen on a local check within 12 tiles of town.

Three or more miners working safe iron in the claim can justify a
Settlement directly beside it. Expansionism uses the buildable Town
Center. Existing close storage, an unfinished or queued drop site, danger
and the ordinary affordability checks all matter. In Prehistoric the
opening keeps 400 wood after the purchase. Only close placement gets
the spacing exception. A blocked mine retains the ordinary distance
rule after the opening.

Outside Deathmatch, population growth alone stops asking for Temples
after the first one. Additional capacity is possible when every existing
Temple is built, producing and has another order queued. The usual
building counts and affordability checks still apply.

### Choose a Granary and finish its fields

The `farms` option of [`ai.find_site`](AI_LUA_UNITS.md) uses the engine's
planting code. It checks the Granary footprint, explored ground, the land
connection, local threats and the eight potential farm footprints. An
ordinary placement request retains its original behavior.

1. Search rings 4 through 13 around town. Keep a site with seven or eight
   plots. Look farther inside the claim only when the local choice is worse.
2. Prefer the higher plot count, keeping the closer search on ties. Skip
   recorded danger and sites that repeatedly stalled.
3. If fewer than four fit, try without the extra building margin. Expand
   a small claim before accepting a cramped site at the limit. This keeps
   island economies viable.
4. For an extra Granary above the ordinary building count, require a food
   shortfall, ten spare gatherers, full food assignments and fewer than four
   unfinished fields. Keep the one-minute spacing between extra requests.

The first two and last two examples below compare a fixed location with
Classic's choice after the same scouting walk. The old AI coordinates came
from build orders matched to later combat records. The other two anchors
exercise a tight fit and a replant. These are fresh Copper starts on the
playtest map. Forest clearance, buildings and units differed in the human
game.

| Seat | Location | Preview | First planting | Later additions |
| --- | --- | ---: | ---: | ---: |
| 2 | Fixed (17,54) | 4 | 4 | 3 |
| 2 | Chosen (20,54) | 8 | 8 | 0 |
| 1 | Fixed (90,57) | 7 | 7 | 1 |
| 1 | Fixed (68,77) | 2 | 2 | 2 |
| 2 | Fixed (43,64) | 5 | 5 | 0 |
| 2 | Chosen (28,54) | 7 | 7 | 0 |

### Protect workers and respond to siege

From Copper onward, an ordinary land patrol headed more than 24 tiles
from town checks for a reachable local drop site with three or more
citizens within eight tiles. A visible threat gets first priority, then
the larger workforce. This preserves nearby patrols, explicit attacks,
aid missions and ships. Sending every idle group to work sites performed
worse on the playtest map.

A remote raid can call soldiers within 12 tiles. Home can still call
soldiers within 30. Against three or more raiders, tower health no longer
inflates the odds. From Copper onward, only soldiers count toward a
stand against that many raiders. If workers need to withdraw at home, up
to four nearby soldiers can cover them. The nearest tower is skipped as
a refuge when it is isolated or has enemies within eight tiles.

Every three seconds Classic checks for an armed siege or artillery unit
within 22 tiles of town. It keeps a reachable target and dispatches up
to two soldiers, preferring mounted families and then short travel time.
The game's sword line covers both mounted and foot units. Family IDs
distinguish them. With fewer than five soldiers near the weapon, infantry
already fighting its escort stay engaged. Three accepted orders without
damage give that target a 30-second break, lifted early if it takes damage.

With fewer than four soldiers nearby, an idle local producer can train
one or two affordable replacements. The preference is cavalry, then the
sword line, then other mobile land fighters that can hurt the target.
Regular production and epoch reserves apply. A successful order starts
a 90-second cooldown. No units are spawned by the game AI.

## Siege tests

Each three-minute Bronze game sends escorted Catapults toward a real town
after 20 seconds. The test script uses the simulator's test-only spawn
switch. The defender runs Classic with its normal production, vision and
combat rules. The four fights use 5 Spearmen and 2 Horsemen, 7 Spearmen,
4 Spearmen and 4 Horsemen, then 2 Spearmen and 2 Horsemen. The final fight
has four Catapults and four escorts. The others have three Catapults each.

| Map | Stock kills | New kills | Citizen losses, stock → new | Military losses | Buildings lost |
| --- | ---: | ---: | ---: | ---: | ---: |
| Playtest 1627443 | 4/13 | 13/13 | 16 → 13 | 22 → 24 | 0 → 0 |
| 192 | 7/13 | 6/13 | 7 → 9 | 13 → 21 | 6 → 8 |
| 194 | 10/13 | 10/13 | 6 → 7 | 10 → 18 | 6 → 3 |
| Total | 21/39 | 29/39 | 29 → 29 | 45 → 63 | 12 → 11 |

The playtest waves cleared in 55, 85, 59 and 156 seconds after deployment.
In the last fight the new defense lost six citizens against three for
stock. On 192 all four fights left at least one live Catapult. Repeated
orders brought riders close to a gun without landing a hit. The retry
limit reduced losses there. On 194 only the last fight failed to clear.
The all-clear check therefore passes on the playtest map and fails on
both extra maps.

Across all 12 fights the attacker's military losses at listed prices rose
from 9,000 to 11,520. The defender's rose from 3,780 to 4,800. The difference
improved by 1,500 resources. This includes the escorts, excludes buildings
and uses base prices before civilization discounts. It does not estimate
lost worker production.

## Repeat of the second playtest opening

Seed 1627443 uses a Small Continental map, Standard High resources,
Medium difficulty and 44 PT/s. Both seats run Classic. Player one uses
the custom Expansionism and Spearmen civilization, the local player's
vision and the ordinary garrison limits. Player two uses Byzantine Rome.
The comparison changes only player two's scripts. The reference log checks
the opening. Both controllers choose their own orders after that.

| Player two through 95 minutes | Stock at `09e9c10871` | New |
| --- | ---: | ---: |
| First five Granaries, initial plots | 3, 3, 4, 6, 2 | 8, 7, 8, 7, 7 |
| All sites / initial plots | 18 / 69 | 12 / 70 |
| Sites with 7–8 plots / 0–3 plots | 0 / 7 | 6 / 0 |
| Staffed / completed farm observations | 1,656 / 2,037 (81.3%) | 2,617 / 2,872 (91.1%) |
| Unfinished farm observations | 808 | 438 |
| Last sample, staffed / completed / unfinished | 39 / 43 / 9 | 62 / 68 / 2 |
| Temple starts | 4 | 1 |
| Iron income | 4,071 | 6,100 |
| Food income | 17,319 | 26,038 |
| Total gathered | 38,905 | 56,229 |
| Surviving asset value plus stock | 18,818 | 40,129 |
| Minutes to Stone / Copper / Bronze | 24.0 / 48.3 / 85.3 | 23.3 / 51.4 / 76.0 |
| Land worker losses / killed by opponent | 65 / 52 | 27 / 22 |
| Fishing boats lost / enemy boats lost | 9 / 1 | 0 / 20 |
| Buildings lost / enemy buildings lost | 41 / 10 | 11 / 11 |
| Own military losses / enemy military losses | 96 / 83 | 96 / 47 |
| Own military cost lost / enemy military cost lost | 6,800 / 6,225 | 6,940 / 3,010 |
| Own army remaining / enemy army remaining | 24 / 59 | 15 / 19 |
| Own strength / enemy strength | 90,978 / 135,097 | 51,956 / 186,315 |
| Net production advantage | −7,208 | +20,157 |

The dog took over at 0:31. At 10:35 three iron miners justified a
Settlement at (32,55) beside the mine at (34,55). The reported mean
distance fell from four to one by 11:46. Across the match the average
of the rounded distances, weighted by the number of miners, went from
3.06 to 2.28 tiles. The share beyond six tiles went up from 1.0% to
6.4%. The trace measures distance to the nearest suitable store and
cannot measure a worker's actual route.

The new controller dispatched seven raids of 7, 7, 7, 7, 14, 14 and 18
units against three of 7, 14 and 14. The larger economy did not produce
a stronger late army. At 83:03 the AI planned an attack of 29 land units
and 24 ships. At 93:04 the wait expired with four land units and one ship.
A diagnostic replay found 47 Stone Thrower requests and 21 galley requests
waiting while the AI held 1,650 gold and 1,650 iron for the next age. This
reserve prevented buying even one of the requested military classes.

The match reached its time limit. The save at 2,700,232 ms reproduced all
3,517 remaining ticks through 5,700,686 ms. The production trace reproduced
the same ticks. This checks repeatability on this map and seat.

## Sixteen map pairs

Seeds 200–215 start in Prehistoric with Standard Low resources and seeded
premade civilizations. None of the 16 local draws had Expansionism or the
melee Spearmen discount. Each seed runs twice with the same executable,
map, civilizations and stock Classic opponent. The first game uses stock
in both seats. In the second, only player one runs the new Classic.
The runner checks each pair's settings and staged scripts. All 32 matches
ran to the 90-minute cap. These observations give no win rate.

| Player one, totals over 16 games unless noted | Stock | New |
| --- | ---: | ---: |
| Initial plots per site | 3.79 | 6.72 |
| Sites / initial plots | 238 / 902 | 132 / 887 |
| Sites with 7–8 plots / 0–3 plots | 8 / 96 | 80 / 1 |
| Staffed / completed farm observations | 21,128 / 26,445 (79.9%) | 23,502 / 29,751 (79.0%) |
| Unfinished farm observations | 10,571 | 5,650 |
| Temple starts | 73 | 18 |
| Iron income | 79,288 | 80,031 |
| Mean iron drop distance, tiles | 2.74 | 2.26 |
| Iron observations beyond six tiles | 10.9% | 4.6% |
| Food income | 280,016 | 291,712 |
| Total gathered | 678,037 | 717,073 |
| Surviving asset value plus stock | 420,852 | 474,089 |
| Surviving land workers | 2,281 | 2,505 |
| Land worker losses / killed by opponent | 555 / 496 | 390 / 296 |
| Fishing boat losses | 93 | 27 |
| Buildings lost / enemy buildings lost | 263 / 374 | 297 / 412 |
| Own military losses / enemy military losses | 1,188 / 1,292 | 1,123 / 1,102 |
| Own military cost lost / enemy military cost lost | 83,855 / 91,125 | 77,585 / 80,445 |
| Own army remaining / enemy land worker losses | 517 / 463 | 603 / 563 |
| Own strength / enemy strength | 1,137,181 / 1,820,340 | 1,867,920 / 2,332,029 |
| Raids dispatched | 57 | 69 |
| Net production advantage | −46,147 | −18,348 |
| Mean minutes to Stone / Copper | 21.8 / 52.4 | 24.5 / 54.0 |
| Reached Bronze | 12/16 | 11/16 |
| Mean minutes to Bronze in the eight pairs where both reached it | 77.8 | 75.9 |

Gathering improved in 11 pairs, combat deaths of citizens fell in nine,
and net production advantage improved in nine. Military exchange is
enemy military replacement cost less our own. Net production subtracts
the listed cost of lost workers, soldiers and support units from gathered
resources, then compares the two sides. Buildings and the future income
of lost workers are excluded. Land losses include off-map losses during
garrison upgrades. The combat column requires a kill by the opponent.

The new scout joined in 14 of 16 games. Local work sites received 19
redirected patrols in nine games. Soldiers covered retreats 37 times in
11 games. Five games recorded direct siege responses. No match reported
a Lua error, an instruction budget overrun or a stalled Granary. The one
three-plot site was the tenth on seed 206, after the search reached its
limit. On seed 209 at 78:30, only two of 30 completed farms were staffed
while 55 workers cut wood. Another failure was seed 208, where elephants
killed 40 workers. These are separate problems from the placement itself.

## Reproduce the checks

Use the simulator and data tree described in the
[local duel guide](CLASSIC_LOCAL_DUEL.md). Run from the repository root.
The first group takes a Lua interpreter with integer division and the
Python standard library. The remaining checks need the release simulator
and a staged game data tree. Each run writes a fresh directory.

```sh
lua tools/classic_ai/fields_tests.lua
lua tools/classic_ai/home_tests.lua
lua tools/classic_ai/defense_tests.lua
python3 -I tools/game_log_tests.py
python3 -I -m unittest discover -s tools/classic_ai -p '*_tests.py'

export EE_AI_EXP=deposits,spending
out=$(mktemp -d)
git archive 09e9c10871 data/ai/classic_lua | tar -x -C "$out"
old="$out/data/ai/classic_lua"
python3 -I tools/classic_ai/fields_probe.py "$out/fields" --jobs 2
python3 -I tools/classic_ai/siege_probe.py "$out/siege-before" --jobs 2 --defender "$old" --baseline
python3 -I tools/classic_ai/siege_probe.py "$out/siege" --jobs 2
python3 -I tools/classic_ai/local_duel.py "$out/seat2" --seed 1627443 \
    --resources high --opponent-civ 'Byzantine Rome' --local-player-limits \
    --incumbent "$old" --candidate data/ai/classic_lua --candidate-seat 2 \
    --seconds 5700 --verify-save-at-ms 2700000
python3 -I tools/game_log.py "$out/seat2/game.log" --fields
python3 -I tools/classic_ai/local_bank.py "$out/bank" --random-civ \
    --incumbent "$old" --candidate data/ai/classic_lua --jobs 3 --seconds 5400 \
    --seeds 200 201 202 203 204 205 206 207 208 209 210 211 212 213 214 215
```

Omit `--candidate` for the stock seat-two run. Pass `--seed 192` or
`--seed 194` to the siege probe to repeat the extra maps. The probe
writes `siege.json` before checking that all weapons were engaged and
destroyed. Use `--baseline` for a score without the all-clear assertion.
The farm probe compares predicted and actual placement. The full games
count only the first planting per coordinate, then measure staffing every
30 seconds. A plot can appear in many staffing observations.
