# Classic home economy and defense

The second playtest exposed two separate problems with farms. Water or
occupied tiles could spoil the initial planting. Raids could then pull
workers off completed farms. The AI now checks both the room for fields
and whether it needs to expand. The simulator records actual plantings
and staffing independently of the AI's prediction.

The first release in this comparison is `06bed19f35`. It added placement,
scouting and defense to the simulator changes at `09e9c10871`. The
[follow-up](#returning-workers-to-farms) at `fdeef006cf` covers farm
staffing, herd safety and a ranged response to inaccessible siege weapons.

The [later trials](CLASSIC_PLAYTEST_TRIALS.md) cover the replay after
correcting the threat filter, predicted and actual plantings, and
defense against a wider range of siege attacks. The [iron and home defense
follow-up](CLASSIC_IRON_STORAGE.md) checks how often Classic returns to
a blocked mine and what survives under sustained pressure. The
[evacuation and Temple tests](CLASSIC_RETREATS.md) trace worker orders
and training expenses during large attacks. The [recovery trials](CLASSIC_RECOVERY.md)
test when a town can wait for better farmland. The [attack timing
tests](CLASSIC_ATTACK_TIMING.md) follow the playtest map to 150 minutes
and distinguish a plan to attack from soldiers actually leaving town.
In `5645fad958` [a one-minute pause](CLASSIC_ATTACK_TIMING.md#the-default-after-the-trials)
keeps free soldiers home after a large evacuation near town. Only
new raids wait. On 16 maps this saved 55 citizens and cost 30 more
buildings, with the same two wins, one loss and 13 time limits.

The [army replacement tests](CLASSIC_REPLACEMENT.md) explain why the
eight-minute production limit stayed experimental. They also trace
the correction that keeps citizens out of militia orders against
visible warships in `80fcb09bd5`.

The [worker investigation](CLASSIC_WORKERS.md#which-orders-preceded-the-losses)
matches moving casualties to accepted moves, repairs and attacks.
The [territory trials](CLASSIC_TERRITORY.md) distinguish continuous
protection from a tower guarding just the mine. The
[longer comparisons](CLASSIC_TERRITORY_VALIDATION.md) check both
workers and the army after the next attacks.

For new playtests, run `python3 -I tools/game_log.py GAME.log --fields --attacks`.
Starting with `6dc263659a` the [field report](CLASSIC_RECOVERY.md#reading-the-granary-decision)
shows why Classic accepted or delayed a cramped site. The
[army report](CLASSIC_ATTACK_TIMING.md#combat-before-the-first-sample)
tracks soldiers at their first attack order, including groups lost
before the next sample. Older logs can lack these details.

To see which buildings a computer player lost, run
`python3 -I tools/classic_ai/territory.py GAME.log --player 2`
with its seat number. Starting with `33962617ba`, the AI trace includes
`cp building.lost` with the building ID, position, completion state,
HP, resource amount and last attacker if available. It records a
departure from that player's control. Captures and removals can also
generate this event. An older log with no such events has no breakdown.

The tool checks incoming enemy damage by victim ID. The four groups
are a hit at the same game millisecond, a hit in the preceding 250 ms,
only a recorded last attacker, or neither. The last attacker can be
stale. Within the first group, `same_ms_hp_match` counts cases where
the final damage equaled the recorded HP. The combat code dispatches
a kill before writing the new HP and excludes overkill from damage.
An unfinished plot with one HP can be destroyed by one hit. Compare
`unfinished` with `lost` before counting lost food production.

Results below retain the simulator and scripts used for each comparison.

## Results at a glance

The [95-minute check](CLASSIC_PLAYTEST_TRIALS.md#same-map-with-the-filter-fixed-for-both-runs)
uses the second playtest map, resources, civilizations and seats.
Classic controlled both sides. The numbers compare those two runs.
Times in the first column mark the original chat reports, rounded
to the nearest second.
The [16-map comparison](CLASSIC_IRON_STORAGE.md)
uses other maps, random civilizations and Low resources.

| Playtest concern | What Classic does | Evidence |
| --- | --- | --- |
| 03:42 · Scouting dog | Train one dog in Prehistoric and keep early citizen scouting local. | The dog started scouting at 00:31 on the playtest map. |
| 40:32 · Iron storage | Prefer an edge of the mine and change tiles after a stalled foundation. | The mean iron drop distance on the playtest map fell from 3.58 to 1.29 tiles. The retry alone had little effect on average distance across the new maps. |
| 54:58 and 79:14 · Cramped and coastal farms | Check how many fields can grow at each site. | The first five Granaries on the playtest map went from 2, 3, 1, 5, 4 plots to 8, 7, 8, 7, 7. |
| Vacant farms | Send workers back to safe, empty fields. | Staffing on that map rose from 74.8% to 95.1%. |
| 58:47 · Excess Temples | Require a production backlog when requesting and starting another Temple. | Starts fell from six to one in the comparison. The AI started two in the human game. |
| 70:36 and 71:23 · Close and distant defense | Prioritize work sites near town. Delay new raids against an equal or stronger force at home. | Citizen combat deaths on that map fell from 54 to 17. The army still struggled under sustained pressure on other maps. |
| 85:22 · Siege | Prefer cavalry, use ranged troops against screened guns and keep melee fighters on escorts. | Defenders destroyed 224 of 234 Catapults in [72 scripted attacks](CLASSIC_PLAYTEST_TRIALS.md#scripted-attacks). |

Food income rose 7.2% and total resources gathered fell 9.4% on the
playtest map. Bronze came 22 minutes earlier, at 70:13 compared with 92:47.
In [four games on that map](CLASSIC_PLAYTEST_TRIALS.md#how-the-ai-used-the-human-seat),
the AI in the human seat gathered 60,909 against the old opponent and
54,336 against the updated one by 93:30. The human had gathered 57,465
and left the opponent with four land workers.
The older [95-minute](#follow-up-on-the-playtest-opening) and
[150-minute](#both-releases-together-over-150-minutes) checks below
predate the threat filter fix.

## What the playtest showed

- **Opening.** Four of the first five citizens received exploration orders.
  Two died across the map in the fourth minute.
- **Iron.** At 40:24, just before the storage note, the six iron gatherers
  had a reported mean distance of one tile. Two stone workers averaged 16.
  The evidence for iron was intermittent. A mine could still fall inside
  the normal six-tile allowance while paying for several tiles of travel.
- **Temples.** Classic queued the second Temple 32 seconds after queuing
  the first. Starting the second at 48:46 left three wood.
- **Attacks.** There were no dedicated raids in the human game.
  [Three land groups](CLASSIC_LOCAL_DUEL.md#check-whether-classic-sent-an-attack)
  requested 35, 57 and 79 soldiers. Their first attack orders went
  to groups of four, eight and one after about ten minutes each.
  The first two left home. The last soldier kept fighting near town.
- **Defense.** At 60:25 a tower raised the estimated odds to 9.31. Classic
  sent 28 citizens and no soldiers to fight 17 raiders. At 81:21 a group
  of four went to guard a choke at (74,66), over 50 tiles from the town at
  (24,53). None of the 440 direct attack orders in the log targeted any
  of the four identified Catapults. Automatic combat can still deal damage.
- **Farm staffing.** From 85:30 to 86:30 the farmer count fell from 23 to
  nine. Seven land workers died in that interval. Workers also fled or
  fought, and the farmer count recovered to 19 a minute later. The old
  log cannot tell us exactly how many finished plots were vacant.

### Who killed the workers

The AI recorded 213 land citizen deaths or removals during the human
game. Five had no recorded killer. The [citizen loss report](CLASSIC_LOCAL_DUEL.md#check-where-citizens-died)
groups the 208 kills by player one.

| Distance from the AI town at death | Killed | Moving | Killing units |
| --- | ---: | ---: | --- |
| 0–12 tiles | 85 | 65 | 63 Phalanx, 18 Catapult, 4 Galley |
| 13–24 tiles | 119 | 23 | 98 Spearman, 16 Phalanx, 5 Catapult |
| 25+ tiles | 4 | 1 | 2 Spearman, 2 Citizen |

Spearmen killed 100 citizens. Of these, 82 were fighting, including
67 after the town reached Copper at 52:08. From 79:00 through the end
of the log, Phalanxes and Catapults killed the last 102 land citizens.
Of those citizens, 78 were moving, 13 were cutting wood and 11 were
building. None were fighting. The trace describes the worker's action
at death. It cannot establish the purpose of every move.

The human game had no accepted group move by player two with 50 or
more units. The [large evacuations](CLASSIC_IRON_STORAGE.md#what-survived-on-the-difficult-maps)
seen in some long simulations happened under different conditions.

## What Classic does now

### Scout and support the opening

The [land opening](CLASSIC_SPEAR_OPENING.md) can train one Canine Scout
before the usual metal-dependent explorer activation. Until the town
has 15 citizens, it keeps food for ten citizens and a replacement before
buying the dog. A slower start can still train the first dog later in
Prehistoric. It accepts an existing dog or one in training. Once the
opening pays for a dog it will not replace it. Idle citizens
stop receiving open-ended exploration orders in Prehistoric. The opening
can still send a citizen on a local check within 12 tiles of town.

The six-person hunting crew skips prey within six tiles of a stronger
animal than the crew would hunt directly. Hunters can move to another
animal on their own. On seed 208 a hippo was one tile from three elephants.

Three or more miners working safe iron in the claim can justify a
Settlement directly beside it. Expansionism uses the buildable Town
Center. Existing close storage, an unfinished or queued drop site, danger
and the ordinary affordability checks all matter. In Prehistoric the
opening keeps 400 wood after the purchase. Only close placement gets
the spacing exception. If building at iron stalls, Classic tries a
different tile on its next attempt. The exact tile stays blocked for
that building type for ten minutes from the first failure. Other edges
remain available until the usual rule for two stalls applies. A blocked
mine retains the ordinary distance rule after the opening.

During the land opening in Stone, a town saving the full price of
Copper may be short of iron with nobody gathering it. Classic
can still use those savings for a citizen or soldier at an idle
producer. It needs surplus resources to pay for orders that would wait
in line. The first 75 workers, including fishing boats, retain
their usual priority. A gold shortage alone leaves this rule inactive.

Outside Deathmatch, population growth alone stops asking for Temples
after the first one. Additional capacity is possible when every existing
Temple is built, producing and has another order queued. Classic
[checks again before construction](CLASSIC_RETREATS.md#rechecking-the-temple-queue).
It removes an obsolete request and releases its cost from the budget.
The first Temple and replacements for a lost last Temple remain
eligible. The usual building counts and affordability checks still apply.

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
   a small claim before accepting a cramped site at the limit.
4. At the limit, [wait up to a minute](CLASSIC_RECOVERY.md#when-to-wait-for-better-farmland)
   before searching again if eight finished fields are vacant and the
   town can feed urgent orders while saving for its next advance.
   A shortage or returning farmers can end the wait early. This keeps
   the small-site fallback available on cramped islands.
5. For an extra Granary above the ordinary building count, require a food
   shortfall, ten spare gatherers, full food assignments and fewer than four
   unfinished fields. Keep the one-minute spacing between extra requests.
6. During a food shortage, count up to eight safe, empty fields in the
   next food target. Fill those before requesting extra Granaries. Skip
   dangerous fields when assigning builders and farmers. This rule leaves
   the population target and the fishing economy unchanged. The demand
   trace reports the added room as `vacant`.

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

Classic delays sending a new raiding party while enemy troops visible
inside the claim match or exceed the strength of its entire army. This
keeps returning soldiers available for defense. Existing raids continue.

A remote raid can call soldiers within 12 tiles. Home can still call
soldiers within 30. Against three or more raiders, tower health no longer
inflates the odds. From Copper onward, only soldiers count toward a
stand against that many raiders. If workers need to withdraw at home, up
to four nearby soldiers can cover them. The nearest tower is skipped as
a refuge when it is isolated or within three tiles of the victim.
From Copper onward, Classic also skips it if one of the raiders
counted near the victim is within eight tiles of the tower.
[Other enemies near the tower](CLASSIC_REFUGES.md) can escape that check.

Every three seconds Classic checks for an armed siege or artillery unit
within 22 tiles of town. It keeps a reachable target and dispatches up
to two soldiers, preferring mounted families and then short travel time.
The game's sword line covers both mounted and foot units. Family IDs
distinguish them. With fewer than five soldiers near the weapon, infantry
already fighting its escort stay engaged. The [later siege rule](CLASSIC_PLAYTEST_TRIALS.md#when-to-switch-targets-during-a-siege)
also keeps engaged melee infantry on the escort of a long-range weapon
when more soldiers are present. Three accepted orders without
damage give that target a 30-second break, lifted early if it takes damage.

With fewer than four soldiers nearby, an idle local producer can train
one or two affordable replacements. The preference is cavalry, then the
sword line, then other mobile land fighters that can hurt the target.
Regular production and epoch reserves apply. A successful order starts
a 90-second cooldown. When repeated attacks fail and no other gun is
available, Classic tries a soldier with at least three tiles of range.
If none can respond, an idle producer can train one ranged unit on a
separate 90-second cooldown. No units are spawned by the game AI.

## Siege tests

The test attacker sends escorted Catapults toward a Bronze Age town
20 seconds into a three-minute window. The defender runs Classic with
its normal production, vision and combat rules. The four fights add
5 Spearmen and 2 Horsemen, 7 Spearmen, 4 Spearmen and 4 Horsemen, then
2 Spearmen and 2 Horsemen. The last fight has four Catapults and four
escorts. The others have three Catapults and four or five escorts.

**Correction.** Discard the previous wave counts. The test spawn could
put a Catapult in a forest on 192 or in deep water on 194. The fifth
escort could also overlap another escort. The fixture now chooses a
formation before either town develops, checks the exact land region
and terrain for both armies, and checks again on deployment. It also
verifies the Catapults' actual positions and an accepted attack order.
Only the test attacker uses the fog-independent map query.

All 60 runs used the same direction within each map and army combination.
The playtest map uses the positive x direction, 192 uses positive y and
194 uses positive y except for negative y in the outnumbered fight. The
records include the direction, reflection, timings, attack orders, losses
and replacement costs. The loss columns compare stock with the follow-up.

### Attacking at 20 seconds

[Immediate waves](results/classic_siege.csv) compare stock (`control`), the
first release (`home_defense`) and the follow-up (`field_staffing`).

| Map | Stock kills | First release | Follow-up | Citizen losses | Military losses | Buildings lost |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Playtest 1627443 | 6/13 | 13/13 | 13/13 | 11 → 11 | 19 → 23 | 0 → 0 |
| 192 | 9/13 | 13/13 | 13/13 | 9 → 16 | 12 → 15 | 6 → 7 |
| 194 | 11/13 | 11/13 | 11/13 | 7 → 9 | 15 → 25 | 1 → 1 |
| Total | 26/39 | 37/39 | 37/39 | 27 → 36 | 46 → 63 | 7 → 8 |

The follow-up cleared the playtest waves in 55, 85, 49 and 156 seconds
after deployment. The last fight cost six citizens against three for
stock. Across all 12 fights the attacker's military losses rose from
10,500 to 13,560 resources. The defender's rose from 3,480 to 4,725.
The first release already achieved the same kills and military exchange
as the follow-up, but lost two more buildings.

### Attacking at 200 seconds

[Developed towns](results/classic_siege_developed.csv) get three minutes of
ordinary play before the same test window. Losses start at that sample.
The towns had ten workers, one soldier and, on 192, a tower.

| Map | Stock kills | Follow-up | Citizen losses | Military losses | Buildings lost |
| --- | ---: | ---: | ---: | ---: | ---: |
| Playtest 1627443 | 8/13 | 13/13 | 5 → 11 | 0 → 1 | 2 → 0 |
| 192 | 9/13 | 13/13 | 1 → 0 | 14 → 28 | 5 → 4 |
| 194 | 9/13 | 11/13 | 0 → 2 | 17 → 25 | 2 → 2 |
| Total | 26/39 | 37/39 | 6 → 13 | 31 → 54 | 9 → 6 |

The attacker's military losses rose from 10,680 to 14,040 and the
defender's from 2,460 to 4,260. At both timings the follow-up destroyed
11 more Catapults but lost more soldiers and citizens. Military exchange
improved by 1,815 and 1,560 resources respectively at listed prices.
This includes escorts and excludes civilization discounts, buildings,
citizens and lost worker production.

On both timings the follow-up cleared 11 of 12 waves. On 194 the
infantry-only reinforcements left two of the three guns alive. All
outnumbered fights cleared. These are scripted cases on three maps.
Use the full games below to judge economy and worker survival.

## First release on the second playtest map

Seed 1627443 uses a Small Continental map, Standard High resources,
Medium difficulty and 44 PT/s. Both seats run Classic. Player one uses
the custom Expansionism and Spearmen civilization, the local player's
vision and the ordinary garrison limits. Player two uses Byzantine Rome.
The comparison changes only player two's scripts. The reference log checks
the opening. Both controllers choose their own orders after that.

| Player two through 95 minutes | Stock at `09e9c10871` | First release |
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

## First release across sixteen map pairs

[Seeds 200–215](results/classic_home_defense.positions.csv) start in Prehistoric with Standard Low resources and seeded
premade civilizations. None of the 16 local draws had Expansionism or the
melee Spearmen discount. Each seed runs twice with the same executable,
map, civilizations and stock Classic opponent. The first game uses stock
in both seats. In the second, only player one runs the new Classic.
The runner checks each pair's settings and staged scripts. All 32 matches
ran to the 90-minute cap. These observations give no win rate.

| Player one, totals over 16 games unless noted | Stock | First release |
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

## Returning workers to farms

The food planner counted farmers already working. A raid could empty
the plots and reduce the target for food jobs at the same time. A
larger pool of woodcutters then had no reason to return to the farms.
At 78:30 on seed 209 there were 55 woodcutters and 106 land workers.

The first test changed only farm assignments. On seeds 200, 201, 204,
209, 210, 213 and 214 the fraction of completed fields in use rose from
68.9% to 89.3%. Income improved on all seven maps, from 324,556 to
340,771 in total. Buildings lost fell from 118 to 85 and land worker
losses fell from 147 to 119. Military losses rose from 517 to 578 and
boat losses from ten to 16. Net production advantage rose from 2,908
to 29,024. These maps were selected to include the staffing failures.

On 209 staffing rose from 5% to 63%. Accepting vacancies closer to
visible enemies raised that to 79%, but cost 50 land workers after
minute 55 against 32 for the first release. The wider safety check
lost 30 over that interval. On 201 it raised staffing from 35% to 80%.

In a separate test on 208 the hunt check prevented all 40 elephant
deaths. Stone moved from 46.0 to 22.5 minutes, Copper from 81.8 to
47.0 and Bronze from unreached to 67.2. The control and the hunting
change produced identical ticks through 27 minutes on seeds 200 and
210, including the decisions to hunt there.

A different test restricted the favorite land unit to a cost of 30 or
less in gold and iron from Bronze onward, with a fallback if none fit.
It got a 12-unit attack moving on the playtest map. Across three more
maps (204, 206 and 212) it lost 4,448 in income and 3,275 in net
production advantage. Military exchange improved by 1,255. The
follow-up keeps the original unit selection and age reserve.

### Follow-up on the playtest opening

With the same player-one opponent and no changes to the choice of army,
player two sent ten raids. The largest used 25 soldiers. The first five
Granaries retained the 8, 7, 8, 7 and 7 plots from the first release.
The last sample had 61 farmers on 65 fields, with none still under
construction. The match reached the 95-minute cap.

| Player two | First release | Follow-up |
| --- | ---: | ---: |
| Initial plots / sites | 70 / 12 | 68 / 11 |
| Staffed / completed observations | 2,617 / 2,872 (91.1%) | 2,728 / 2,867 (95.2%) |
| Food income | 26,038 | 26,568 |
| Own total gathered / enemy total gathered | 56,229 / 33,142 | 54,497 / 25,867 |
| Own surviving value plus stock | 40,129 | 32,939 |
| Own unspent stock | 13,898 | 6,517 |
| Minutes to Bronze | 76.0 | 75.0 |
| Own land workers lost / enemy land workers lost | 27 / 27 | 24 / 111 |
| Own land workers killed by enemy / enemy land workers killed | 22 / 25 | 16 / 110 |
| Own boats lost / enemy boats lost | 0 / 20 | 0 / 2 |
| Own army lost / enemy army lost | 96 / 47 | 89 / 58 |
| Own buildings lost / enemy buildings lost | 11 / 11 | 7 / 26 |
| Own remaining strength / enemy strength | 51,956 / 186,315 | 105,380 / 6,974 |
| Military exchange | −3,930 | −2,775 |
| Net production advantage | +20,157 | +30,305 |

The opponent gathered less and lost more land workers. Fewer boats were
sunk and the AI also finished with a smaller stockpile. These runs show
how a change in farming can affect a fight on this particular opening.
They cannot predict the response to a human issuing different orders.
The 45-minute save again reproduced all 3,517 remaining ticks, and the
production run matched the trial through 95 minutes.

### Follow-up across sixteen fresh map pairs

[Seeds 216–231](results/classic_field_staffing.positions.csv) use the same setup
as the first comparison. Both control seats and the candidate's opponent
ran `06bed19f35`. Only player one changed in the second game. No player
one had Expansionism or a Spearmen discount. All 32 games ran to the
90-minute limit.

| Player one, totals over 16 games unless noted | First release | Follow-up |
| --- | ---: | ---: |
| Initial plots per site | 6.63 | 7.00 |
| Sites / initial plots | 123 / 816 | 89 / 623 |
| Sites with 7–8 plots / 0–3 plots | 77 / 0 | 66 / 0 |
| Staffed / completed farm observations | 20,170 / 28,309 (71.2%) | 20,653 / 22,814 (90.5%) |
| Unfinished farm observations | 4,624 | 4,203 |
| Food income | 265,113 | 273,711 |
| Own total gathered / enemy total gathered | 685,982 / 751,849 | 721,473 / 759,277 |
| Surviving asset value plus stock | 459,701 | 504,035 |
| Remaining land workers | 2,239 | 2,495 |
| Own land workers lost / enemy land workers lost | 629 / 295 | 454 / 276 |
| Own land workers killed by enemy / enemy land workers killed | 582 / 235 | 410 / 224 |
| Own boats lost / enemy boats lost | 127 / 27 | 114 / 25 |
| Own buildings lost / enemy buildings lost | 339 / 219 | 306 / 219 |
| Own military losses / enemy military losses | 1,115 / 1,065 | 1,046 / 1,093 |
| Own military cost lost / enemy military cost lost | 77,945 / 74,325 | 72,960 / 79,905 |
| Own army remaining / enemy army remaining | 285 / 783 | 399 / 710 |
| Own strength / enemy strength | 1,492,919 / 2,685,346 | 1,942,547 / 2,578,519 |
| Military exchange | −3,620 | +6,945 |
| Net production advantage | −91,362 | −44,034 |
| Reached Copper / Bronze | 14 / 6 | 14 / 7 |
| Mean minutes to Bronze in the six pairs where both reached it | 75.3 | 74.0 |

Classic built 34 fewer Granaries and recorded 483 more staffed plot
observations. Gathering and net production advantage each improved on
nine maps and fell on five. Citizen combat deaths fell on eight maps
and rose on four. Stone and Copper timing were identical in every pair.
Both versions still trailed their opponents in total income and army
strength on this set. No game logged a Lua error or an instruction
budget overrun. Two control games had a stalled Granary, one per seat.

On seed 216 both versions lost 46 fishing boats and missed Copper.
An experiment that avoided threatened fish lost 33 boats but finished
with one land worker and 13,318 gathered, down from 67 and 21,593.
Checking the dock as well left 28 land workers and 13,731 gathered.
Both experimental rules remain out of the follow-up.

## Both releases together over 150 minutes

[Seeds 232–247](results/classic_playtest_final.positions.csv) use a fresh set of
Prehistoric starts. Player two always runs stock Classic at `09e9c10871`.
Player one runs stock or `fdeef006cf`. The map, opposing scripts and
seeded civilizations match within each pair. None of these player-one
draws received Expansionism or the melee Spearmen discount. The simulator
was frozen before the subsequent changes to human order handling.

**The follow-up won four games and lost one. Stock won three and lost
one.** Seed 240 went from a timeout to a win at 123.1 minutes. Both
versions won 242, 243 and 244. Both lost 247, at 74.9 and 95.8 minutes
respectively. Eleven pairs timed out in both games. This fixed-seat test
gives little evidence about win rate.

Positions and losses use the last complete 30-second sample shared
by both games of a pair, including when one ended early. Outcomes and
epoch times use each whole game. The two comparisons below share the
same 32 logs. The first stops at minute 90 or the shared cutoff if earlier.

| Player one through minute 90 | Stock | Follow-up |
| --- | ---: | ---: |
| Initial plots per site | 3.81 | 6.15 |
| Sites with 7–8 plots / 0–3 plots | 5 / 102 | 59 / 0 |
| Staffed / completed farm observations | 21,847 / 27,016 (80.9%) | 25,133 / 27,402 (91.7%) |
| Unfinished farm observations | 11,027 | 4,832 |
| Food income / total gathered | 296,009 / 767,080 | 318,457 / 795,576 |
| Citizen combat deaths / boats lost | 351 / 65 | 302 / 77 |
| Buildings lost / military losses | 274 / 1,192 | 185 / 1,151 |
| Military exchange / net production advantage | −8,260 / +152,692 | +960 / +191,052 |

| Player one, totals through the shared cutoff unless noted | Stock | Follow-up |
| --- | ---: | ---: |
| Initial plots per site | 3.52 | 5.62 |
| Sites / initial plots | 375 / 1,319 | 169 / 949 |
| Sites with 7–8 plots / 0–3 plots | 6 / 186 | 62 / 14 |
| Staffed / completed farm observations | 83,289 / 104,370 (79.8%) | 81,059 / 96,124 (84.3%) |
| Unfinished farm observations | 18,015 | 8,075 |
| Temple starts / raids dispatched | 87 / 116 | 21 / 162 |
| Iron income / mean iron drop distance | 161,444 / 2.57 tiles | 169,219 / 2.58 tiles |
| Food income | 608,022 | 615,494 |
| Own total gathered / enemy total gathered | 1,644,895 / 1,454,317 | 1,737,572 / 1,394,612 |
| Surviving asset value plus stock | 973,138 | 1,093,974 |
| Remaining land workers / enemy land workers | 2,878 / 2,505 | 3,254 / 1,955 |
| Own land workers lost / enemy land workers lost | 2,039 / 1,770 | 1,764 / 1,770 |
| Own land workers killed by enemy / enemy land workers killed | 1,813 / 1,513 | 1,418 / 1,583 |
| Own boats lost / enemy boats lost | 161 / 93 | 116 / 279 |
| Own buildings lost / enemy buildings lost | 1,044 / 917 | 704 / 975 |
| Own military losses / enemy military losses | 2,511 / 2,479 | 2,473 / 2,434 |
| Own military cost lost / enemy military cost lost | 189,730 / 194,690 | 191,090 / 190,165 |
| Own army remaining / enemy army remaining | 764 / 641 | 699 / 605 |
| Own strength / enemy strength | 3,929,036 / 4,742,415 | 5,742,247 / 5,044,310 |
| Military exchange | +4,960 | −925 |
| Net production advantage | +180,413 | +353,560 |
| Reached Copper / Bronze in the full game | 15 / 15 | 15 / 14 |
| Bronze by minute 90 | 12 | 13 |
| Mean minutes to Copper in the 15 pairs reaching it | 54.9 | 51.4 |
| Mean minutes to Bronze in the 14 pairs reaching it | 82.5 | 79.0 |

Income rose in eight pairs and fell in eight. Net production advantage
rose in nine. The AI lost fewer land workers to combat on ten maps and
fewer buildings on eleven. Military exchange fell by 5,885 resources
across the set. The remaining army had fewer units and higher strength.
No game reported a Lua error or instruction budget overrun. Two stock
games and no follow-up games reported a stalled Granary.

### Where the remaining problems occurred

The dog scouted in 14 games. Iron Settlement orders appeared in all 16.
Iron income rose but the long-run drop distance barely changed. The
share of iron observations beyond six tiles rose from 5.44% to 6.32%.
The follow-up redirected 97 patrols in 11 games and sent 137 groups
to cover withdrawals in 13 games. Three games recorded direct siege
responses. Counts use the same paired cutoff as the positions.

| Land workers killed by the opponent | 0–12 tiles | 13–24 | 25+ | Unknown |
| --- | ---: | ---: | ---: | ---: |
| Stock | 207 | 876 | 723 | 7 |
| Follow-up | 298 | 677 | 425 | 18 |

The [distance bands](CLASSIC_LOCAL_DUEL.md#compare-two-openings-across-maps)
use the town and position at death. The increase closest to town was
concentrated on 239. That seed went from 45 to 194 deaths within 12 tiles.
Of the latter, 170 workers had been moving. At 121:44 the AI sent 142
citizens to (74,30). Within 20 seconds it sent groups of 144 to (44,31)
and 146 back to (74,30). At 121:30 the army count was one, strength was
zero, and the economy had four gold and 23 iron.

Army count alone hid part of the collapse. On 239 the follow-up kept at
least one unit in that count at every sample from Copper onward, but had
zero military strength in 88 samples. The [metal check](CLASSIC_LOCAL_DUEL.md#compare-two-openings-across-maps)
flags less than 30 gold and 30 iron with nobody gathering either metal.
All 105 follow-up observations with both problems came from 233 (25)
and 239 (80). These figures count observations, so a prolonged shortage
can contribute many of them.

| Half-minute observations from Copper onward | Stock | Follow-up |
| --- | ---: | ---: |
| All observations | 2,530 | 2,636 |
| No land workers | 0 | 0 |
| Zero military strength | 97 | 131 |
| Low metals and no miners | 5 | 109 |
| Zero military strength during that shortage | 1 | 105 |

On 239 an instrumented run logged the four home mines once per minute
from minute 105 through minute 133. The ordinary enemy check blocked all
four mines in 26 of those 29 observations. The exceptions were minutes
114, 115 and 118. At minute 105 the nearest contacts at the two iron
mines were a Cataphract and a Composite Bowman. Every mine still held
over 297,000 resources at minute 133. The last metal delivery for the
entire game was two iron at 105:19. Adding the diagnostics preserved all
14,889 game log events and AI command records checked through 133:10.

The 14 sites with three plots or fewer all came after minute 90.
There were three each on 235 and 241 and eight on 239. Some orders on
235 and 241 came with over 3,000 food in stock. On 239 the last three-plot
site started with 48 food. A blanket minimum plot count risks leaving
that town without a way to recover. In the full games the follow-up had
a higher fraction of completed farms in use, but 2,230 fewer staffed
observations overall.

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
lua tools/classic_ai/siege_wave_tests.lua
python3 -I tools/game_log_tests.py
python3 -I -m unittest discover -s tools/classic_ai -p '*_tests.py'

export EE_AI_EXP=deposits,spending
out=$(mktemp -d)
git archive 09e9c10871 data/ai/classic_lua | tar -x -C "$out"
old="$out/data/ai/classic_lua"
mkdir "$out/first"
git archive 06bed19f35 data/ai/classic_lua | tar -x -C "$out/first"
first="$out/first/data/ai/classic_lua"
mkdir "$out/followup"
git archive fdeef006cf data/ai/classic_lua | tar -x -C "$out/followup"
followup="$out/followup/data/ai/classic_lua"
python3 -I tools/classic_ai/fields_probe.py "$out/fields" --jobs 2
python3 -I tools/classic_ai/siege_probe.py "$out/siege-before" --jobs 2 --defender "$old" --baseline
python3 -I tools/classic_ai/siege_probe.py "$out/siege-first" --jobs 2 --defender "$first" --baseline
python3 -I tools/classic_ai/siege_probe.py "$out/siege" --jobs 2 --defender "$followup"
python3 -I tools/classic_ai/siege_probe.py "$out/developed-before" --jobs 2 \
    --warmup-seconds 180 --defender "$old" --baseline
python3 -I tools/classic_ai/siege_probe.py "$out/developed" --jobs 2 \
    --warmup-seconds 180 --defender "$followup"
python3 -I tools/classic_ai/local_duel.py "$out/seat2" --seed 1627443 \
    --resources high --opponent-civ 'Byzantine Rome' --local-player-limits \
    --incumbent "$old" --candidate "$followup" --candidate-seat 2 \
    --seconds 5700 --verify-save-at-ms 2700000
python3 -I tools/game_log.py "$out/seat2/game.log" --fields --citizen-losses
python3 -I tools/classic_ai/local_bank.py "$out/first-bank" --random-civ \
    --incumbent "$old" --candidate "$first" --jobs 3 --seconds 5400 \
    --seeds 200 201 202 203 204 205 206 207 208 209 210 211 212 213 214 215
python3 -I tools/classic_ai/local_bank.py "$out/staffing" --random-civ \
    --incumbent "$first" --candidate "$followup" --jobs 3 --seconds 5400 \
    --seeds 216 217 218 219 220 221 222 223 224 225 226 227 228 229 230 231
python3 -I tools/classic_ai/local_bank.py "$out/long" --random-civ \
    --incumbent "$old" --candidate "$followup" --jobs 3 --seconds 9000 \
    --seeds 232 233 234 235 236 237 238 239 240 241 242 243 244 245 246 247
python3 -I tools/classic_ai/local_bank.py "$out/long" --report-only --at-seconds 5400 \
    --seeds 232 233 234 235 236 237 238 239 240 241 242 243 244 245 246 247
```

Omit `--candidate` for the stock seat-two run, or use `--candidate "$first"`
to repeat the first release. Pass `--seed 192` or
`--seed 194` to the siege probe to repeat the extra maps. The probe
writes `siege.json` before checking that each wave was engaged and
cleared. The all-clear check for the follow-up fails on 194. Use
`--baseline` to score this case without requiring all the kills.
The farm probe compares predicted and actual placement. The full games
count only the first planting per coordinate, then measure staffing every
30 seconds. A plot can appear in many staffing observations.
