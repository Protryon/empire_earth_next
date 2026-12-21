# Classic against the player on Continental 1323416794

The third playtest used `6f249e5364`, Medium, Small, High starting
stock and a Prehistoric start. The player took Expansionism and the
six spear bonuses. Classic played Byzantine Rome with the normal
Classic vision and garrison rules and no resource cheats. The player
won. Classic reached Bronze 171 seconds behind, but spent almost
all its food and both metals on the advance while the player was
destroying the food supply.

| Reached | Player | Classic | Gap |
| --- | ---: | ---: | ---: |
| Stone | 18:59 | 19:57 | 0:58 |
| Copper | 43:36 | 47:43 | 4:07 |
| Bronze | 72:40 | 75:32 | 2:51 |

Times are rounded independently. In the [second playtest](CLASSIC_AI_CAMPAIGN.md#earlier-changes-after-the-second-playtest)
Classic reached Copper 651 seconds behind and never made Bronze.
The maps and play differ. That comparison does not isolate a code change.

## What the notes caught

* **Defense and the surprise raid.** Classic sent four seven-unit
  Stone parties and recovered seven, seven, seven and four. The last
  went for `(57,89)` at 36:31. The player recorded no unit or building
  losses in the samples covering it. The suggestion to commit more
  troops has a cost. The player hit a foraging group 118 seconds
  after the last party ended.
* **The reversal at 43:58.** The AI had repeatedly withdrawn workers
  to `(57,31)`. At 43:32.761 it assigned three of the eventual victims
  back to patch 309. Two died on forage at `(61,34)` at 43:44 and
  43:47, one already moving. The third died in retreat at `(58,32)`
  at 43:55. At 43:59.150 Classic sent **41 workers** to `(73,66)`.
  That move came after these deaths. No further on-map citizen combat
  death was logged before Copper, but only 38 of 81 workers were
  gathering in the 44-minute sample. Classic was still in Stone.
* **Farm placement and staffing.** The first two Granaries planted
  eight and six fields. The next four planted five, four, five and
  five. The player planted eight, seven, seven and eight. At 68:00,
  Classic staffed 18 of 20 completed fields. At 70:30 that was four
  of 20. The first two Granaries fell at 74:11 and 75:37. At 76:00
  Classic had four staffed fields, five complete but unstaffed and
  five incomplete. The player staffed all 30. A new Granary normally
  waits at four unfinished farms. The economy also rejects farms in
  danger or close to enemies. The log does not identify the individual
  checks that failed for each plot.
* **No naval response.** The player ordered two Copper battleship
  galleys at 55:41 and 55:54. They killed ten fishing boats between
  60:41 and 62:02 and two more later. All 15 accepted ship training
  orders from Classic were for fishing boats. The `army.naval` line
  at 69:54 was a plan for two ships. It had zero ships assigned.
* **The last stand.** Combat took the last land citizen at 86:51.010.
  Classic had 16 food, one built Capitol, one built Town Center, two
  fishing boats and no army. The last paid citizen order was at 85:55.
  The [recovery rule](../crates/ee_sim/src/units/game_over.rs)
  checks whether the town can already pay for a citizen. Fishing
  boats do not sustain the player under this rule, even if they can
  still deliver food. The trace includes both buildings in
  `towncenters=2`. The building removals at 90:24 belong to cleanup.
  There is no recorded victory-check reason. The state is consistent
  with defeat for lack of recovery. No victory rules were changed.

## The ten-minute timer sent the last guard out

At 57:01.747 Classic requested a regular attack with 52 places in
the land group. It assembled ten soldiers. The [early departure
rule](CLASSIC_ATTACK_TIMING.md#what-the-attack-groups-actually-did)
needs 12, so it waited until the ordinary ten-minute deadline.
At 67:00.929 group 14 was at `(51,24)` defending home at `(52,24)`.
The three remaining units in group 12 were at `(45,49)`.

At 67:02.929 group 14 received an attack order targeting `(70,67)`.
At 68:00.945 the log puts it in combat at `(61,50)` with nine men
left. From 67:59.406 through 68:14.995 the player's Spearmen killed
ten Spearmen in that area. The player's 30-second samples show no
military losses in that exchange. The three Simple Bowmen died at
`(61,50)` or `(61,51)` by 69:46.666. The defense deployments at
68:18, 68:42, 69:06 and 69:30 did not restore a guard at home.

This was a regular attack. The pause on new raiding parties after
an evacuation does not apply here. The [earlier test of delaying
an attack](CLASSIC_ATTACK_TIMING.md#finishing-a-fight-at-the-deadline)
required a group to be in combat. Group 14 was waiting at home
when the order went out. Test whether to hold such a group when
saving for an epoch and very few defenders will remain.

## Who actually withdrew?

[Partial evacuations](CLASSIC_TARGETED_RETREATS.md#which-workers-leave)
were live. Of 88 militia withdrawal decisions, 25 tested individuals
and 21 of those reduced the group. The filter selected 359 of 877
worker appearances. Two decisions required no move. Across all sizes
there were 86 accepted moves selecting 951 workers including repeats.
Of 157 on-map citizen deaths credited to the player, 148 occurred
while moving. A militia withdrawal was the last accepted command
before contact for 124 and before death for 146. A command can
precede a fatal hit without causing it.

From 81:40 onward, 109 citizens died in combat. For 79, the last
command before contact was a militia move toward `(47,52)`, the
drop point of the Settlement at `(46,51)`. This site is outside the
24-tile home area. The table counts those orders and their linked
victims. No worker is credited twice for the same death.

| Orders toward (47,52) from 81:40 | Moves | Linked deaths |
| --- | ---: | ---: |
| Filtered, at least 20 still leaving | 7 | 29 |
| Filtered, fewer than 20 leaving | 6 | 17 |
| No individual check | 17 | 33 |

The 30 moves selected 468 workers counting repeats. Only the first
seven meet the size criteria for the [later destination check](CLASSIC_RETREAT_DESTINATIONS.md).
They might have had an alternative. We cannot tell how many would
have been redirected from these logs. Even that check keeps the old
destination if it points away from the raiders and is reachable.

## Why the economy failed before the last evacuation

Classic committed to the Bronze reserve at 54:15, paid at 74:24
and finished at 75:32. The reserve was 2,640 food and 1,320 each
of gold and iron. In the 24 samples after the first ten boat losses
and before payment, 16 had the 125 wood and 125 iron of a Fire
Galley at base prices. None had an extra 125 iron above the reserve.
In all 25 subsequent samples through 86:30 the stock was short of
the raw cost. This is evidence for an earlier response. It cannot
tell us exactly which ships were unlocked, whether a Dock was free
or whether an order would have succeeded.

At 70 minutes Classic had no army and 2,689 food. At the sample
just before Bronze it still had no army and only 34 food. At 81:00
it had 79 workers on wood, six on food, six on gold and five on iron,
and held 2,951 wood and 46 food. Most workers were still gathering.
Protecting food production and keeping enough defenders to hold it
are separate problems from the final repeated flight.


I repeated the map initialization with the same seed, size and
resources and printed `ai.tuning()` for both seats. The result
was `island=false planets=false water=3634`. The [dedicated
fleet](../data/ai/classic_lua/sea.lua) guards fisheries only on
island or planet maps. On Continental the [ordinary ship
maintenance check](../data/ai/classic_lua/army.lua) still runs
because there are more than 50 water tiles. Its two requests,
at 69:54 and 86:02, each had two slots and no ships. The first
came almost eight game minutes after the tenth boat was sunk.
The map rule helps explain the lack of a dedicated response.
It does not prevent a Continental AI from producing warships.

The [exploration manager](../data/ai/classic_lua/explore.lua)
also asked for a War Raft at 21:12 and a Copper Frigate at
48:02. Neither request became a paid training order. There was a
short window to react before the attack. Six consecutive stock
samples from 56:00 through 58:30 covered the raw wood and iron
price of a Fire Galley, which takes 72 seconds at the listed
rate. All five samples from 59:00 through 61:00 were below 125
wood. That would make a response starting with the first boat
loss at 60:41 particularly difficult.

The [fishing audit](../tools/classic_ai/fisheries.py) finds 13
Stone fishing boats and two Bronze fishing boats ordered. Twelve
boats were sunk by the player's galleys, one by a tower and two
were removed at cleanup with no killer recorded. The normal log
does not have per-boat deposit events, so the exact food income
from the fleet is unknown.

### Why there were 79 woodcutters

At 80:00, Classic reported nine complete farms, four staffed
and five unfinished. Its demand calculation 2.329 seconds later
asked for **six food, 15 wood, zero stone, six gold and zero iron**
out of 97 gatherers. That leaves 70 outside the targets. The
[assignment fallback](../data/ai/classic_lua/econ.lua) tries the
minerals and wood, and excludes food. Wood can therefore take far
more than the 15 places in the plan. The 80-minute sample had 77
people on wood, six on food, six on gold and five on iron.

The demand check reported zero available fields. A worker with
a gather order counts as staffing a field even when walking.
The available-field check skips occupied plots, recent hits and
nearby enemy influence. Five unfinished fields also exceed the
cap of three for requesting an extra Granary. The log does not
separate those checks for individual plots or say whether a
new site would have been viable.

The start line for seat two records `sees_all=1`. Classic uses
[live enemy influence](../crates/ee_sim/src/ai/units_world.rs)
through fog in this mode. An armed unit in the surrounding
regions can block a field it cannot actually hit. The Lua
fallback that remembers mobile threats for three minutes is for
limited vision. The recent-hit areas and the mine warning below
can still outlast an attack with either setting.

The capacity calculation also skips mines in enemy influence.
At 76:32 and 77:02 Classic had enough demand to use gold but
requested **zero** gold and iron jobs. By 77:32 it requested
six gold and two iron. At 78:00 and 78:30 iron was unstaffed.
At 79:00 five workers were on iron. The job targets, current
gatherers and accepted orders have different update times.

### A distant tower stopped local mining

The player denied gold near `(61,43)` with a tower at `(58,45)`.
The earlier tower at `(58,53)` also prevented a trip from town
to gold at `(63,74)`. Its effect on iron was harder to see.

| Time | Recorded decision or event |
| --- | --- |
| 74:42.180 | Worker 33554619 received a gather order for patch 301. |
| 74:56.180 | A recall near the tower at (58,53) marked patch 301 dangerous for ten minutes. The worker was sent to (52,24). |
| 75:04.880 | The tower killed the worker on the move at (53,54). |
| 76:42.329 | The AI rejected a trip to iron at (61,28) from (52,27) because of the same tower. |
| 77:02 and 77:12 | It rejected two more local trips. The tower was over 25 tiles from the mine. |

The [mine warning](../data/ai/classic_lua/resource.lua) applied to
every origin. A warning can expire early if the tower is observed
gone. Even without a warning the direct route can be dangerous.
The [seed 30 regression](../tools/classic_ai/raids/fix_tests.lua)
covers a distant mine whose actual route passes through fire.
That protection is still important.

Gold had six gatherers throughout the samples from 76:00 through
81:00.
The warnings explain individual rejected trips. The trace does
not establish that the whole crew left for that reason.
The [supply trace](CLASSIC_SUPPLY.md) now records a breakdown
of fields and a reference route to each of the closest mines.

## Classic in the player's place

I ran Classic in both seats for 91 game minutes with the same map
seed, stock, civilizations and `6f249e5364` scripts. The first seat
had normal fog and real garrison costs. No human commands were
replayed. The positions are comparable at the start, then diverge.

| At 72 minutes | Player | Classic in seat one | Actual opponent | Second AI in the comparison |
| --- | ---: | ---: | ---: | ---: |
| Collected since start | 33,902 | 32,237 | 24,534 | 26,515 |
| Citizens including boats | 127 | 129 | 99 | 134 |
| Fishing boats | 10 | 9 | 2 | 24 |
| Military count | 45 | 86 | 0 | 34 |
| Sum of HP times attack | 229,690 | 119,988 | 0 | 60,528 |
| Towers | 10 | 15 | 7 | 10 |
| Bronze time later in the game | 72:40 | 73:06 | 75:32 | 85:43 |

The substitute collected 95.1% of the player's total at 72 minutes.
The power measure includes ships. It ignores range, armor, mobility
and counters. The second AI trained one war raft and six Copper
frigates before committing to Bronze at 67:10, 12:54 later than the
actual opponent. The game ended at the test limit with both players
alive. This is one example of the same map supporting a navy. It
does not prove the reserve was the only obstacle in the playtest.

## Checks and next tests

Use a local copy of the playtest. Raw chat and player commands
are not included in the repository.

```bash
python3 -I tools/game_log.py ~/game-3.log --citizen-losses --fields --attacks --around 15
python3 -I tools/classic_ai/fisheries.py ~/game-3.log --player 2
python3 -I tools/classic_ai/worker_orders.py ~/game-3.log --player 2 \
    --per-death --evacuations > /tmp/classic-game3-orders.json
```

In `evacuations`, `nearby` is present as a number when the
individual check ran. A null value means the log did not report
a filter. `pulled` counts selections. Check `result` for the
movement receipt. A casualty's `before_contact.evacuation` and
`before_death.evacuation` give zero-based indexes into this array
when the command can be linked. A linked order is not proof of
arrival. Count a group just once for each destination decision.

For the AI comparison, use the [frozen scripts and executable](CLASSIC_TARGETED_RETREATS.md#reproducing-the-comparisons)
with `EE_AI_EXP=deposits,spending`. Use a fresh output directory.

```bash
mkdir -p "$work/play3/classic_lua"
git archive 6f249e5364 data/ai/classic_lua | tar -x -C "$work/play3/classic_lua" --strip-components=3
python3 -I "$scripts/local_duel.py" "$work/play3/duel" --exe "$members" \
    --incumbent "$work/play3/classic_lua" --seed 1323416794 --seconds 5460 \
    --resources high --opponent-civ "Byzantine Rome" --local-player-limits
```

1. Test partial retreats for smaller groups, accounting for the
   raiding force. Test the destination separately when a small group
   is already running. Track citizen deaths, total collection and
   whether the town survives.
2. Test restoring nearby food production when unsafe unfinished
   plots block construction. Track safe staffed fields and food
   deliveries alongside total gathering. Sending workers back to
   enemy-occupied fields is a failure.
3. Test whether threatened fishing grounds justify an earlier escort
   and whether one emergency purchase can save enough production
   to repay its cost. Keep Bronze timing and land defense in view.
4. Check whether a larger follow-up to a successful approach is worth
   the delay in replacing the home guard. Treat this as a separate
   Stone-opening question.
