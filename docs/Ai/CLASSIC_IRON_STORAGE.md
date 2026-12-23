# Classic iron storage and home defense

A stalled Settlement on one iron deposit in the [second playtest
comparison](CLASSIC_PLAYTEST_TRIALS.md#fresh-maps-after-the-playtest-fixes)
led to four changes. Classic now retries a different tile at the mine,
lets a slow opening train its first scout later in Prehistoric, delays
new raids while outmatched at home and limits how much it prepays for
recruits when the last iron miner leaves while saving for Copper.

On **16 additional maps**, citizen combat deaths fell from **1,122 to
838**, including a drop from **435 to 244** within 12 tiles of town.
Classic reached Copper on all 16 and Bronze on 13. All **141** first
plantings matched their previews. The tradeoff was a worse military
exchange. Classic lost one game instead of four and won two instead
of three. [The survivors](#what-the-timeouts-mean) show why these
results need more than a win count.

- [Compare the four changes](#the-four-changes-on-16-maps)
- [Inspect the difficult towns](#what-survived-on-the-difficult-maps)
- [See what happened to the Copper savings](#paying-for-training-while-saving-for-copper)
- [Reproduce the tests](#reproduce-a-comparison)

## Why Classic kept trying the same tile

On map 276, Classic issued **23 direct orders** for storage on the
same tile at (38,79) beside the iron mine at (37,79). The building manager
cancelled a stalled foundation there 24 times. This count also covers
the ordinary build queue.
The first cancellation happened at 27:28. Classic was still trying to
build there at 143:44.

After a second failure the existing rule blocked a wide area, including
other edges of the mine, until ten minutes after the first failure.
When this expired, the closest edge to town was often the same tile.

The trial skips the exact tile as soon as the first foundation stalls.
It applies to a Settlement or Town Center at iron, for the same building
type that stalled. Other edges and the corner search stay available.
The ordinary two-failure neighborhood rule and ten-minute expiry still
apply. The check uses the existing stall records. No extra state is saved.

The first new order on 276 at 29:32 used (37,80). Over the whole game,
orders for iron storage fell from 25 to four, each on a different tile.
The mean drop distance fell from 4.04 to 2.22 tiles and observations of
miners over six tiles away from storage fell from 1,497 to 126. Iron
gathered fell from 11,489 to 10,821.

For a reload check the simulator saved the game at 28:11, between
the first cancellation and the next order. All 8,561 remaining tick
checks matched, including the change of site.

## Comparison on the original maps

The [full comparisons](results/classic_iron_storage.positions.csv) and
[90-minute samples](results/classic_iron_storage_90.positions.csv) cover the
same 32 games from Prehistoric on 264–279. Player one used the scripts
at `12ce4966ac` with or without the retry rule. Player two used
`09e9c10871` in both games. The [original comparison](CLASSIC_PLAYTEST_TRIALS.md#fresh-maps-after-the-playtest-fixes)
used different pairings, so the shared cutoff can differ on the same map.
Games ran for up to 150 minutes. The rows for each pair use the last
half-minute sample reached by both sides. Outcomes and epoch times use
complete games.

| Player one | Current, 90 min | Retry, 90 min | Current, full | Retry, full |
| --- | ---: | ---: | ---: | ---: |
| Iron storage orders | 69 | 43 | 94 | 55 |
| Mean drop distance, tiles | 2.72 | 2.62 | 2.58 | 2.45 |
| Miner observations over six tiles | 8.20% | 5.05% | 7.36% | 3.75% |
| Iron gathered | 73,428 | 76,459 | 129,302 | 132,689 |
| Resources gathered | 674,059 | 709,222 | 1,288,843 | 1,313,985 |
| Citizen combat deaths | 729 | 729 | 2,004 | 2,088 |
| Within 12 tiles of town | 269 | 259 | 1,101 | 992 |
| Buildings lost | 334 | 294 | 871 | 818 |
| Military units lost | 1,100 | 1,172 | 2,240 | 2,379 |
| Military exchange | −3,015 | −7,475 | −2,335 | −20,440 |
| Net production advantage | −36,075 | −7,807 | −140,224 | −184,583 |

Repeat orders fell from 47 to eight and the maximum orders on one tile
fell from 23 to three. The [order counts](CLASSIC_LOCAL_DUEL.md#compare-two-openings-across-maps)
use the direct orders from workers. A replacement after a building is
destroyed also counts as a repeat. Drop distance measures all sampled
miners, including those served by buildings from the ordinary build queue.

Nine maps changed. Wins, losses and games at the limit went from 2/5/9
to 3/4/9. On 265 a timeout became a win at 130:33. On 267 a loss became
a timeout but the town had no land workers at the comparison point.
Twelve towns reached Copper and nine reached Bronze in each version.
All 147 first plantings matched their previews with the new rule, and
none had fewer than four plots.

The rise in citizen deaths came mainly from 276. Deaths there rose from
41 to 203, including 71 killed by Longbowmen in the trial. On that map
at 60 minutes Classic had four military units to the opponent's 36. The
old game had 33 to 40. The retry shortened drop distances. The troops and
workers lost later outweighed that gain.

The first four maps investigated were 265, 267, 269 and 276. On the
other twelve maps, resources gathered rose from 818,967 to 854,255,
citizen deaths fell from 1,651 to 1,616 and military losses rose from
1,528 to 1,621. The mean drop distance rose from 2.30 to 2.41 tiles.
The gains on the worst blocked site called for a separate group of maps.

## Iron alone on 16 new maps

On 280–295 both players started from `12ce4966ac`. Only player one
changed in the trial. Both sets of 16 pairs are in the same two CSVs.
All 32 comparisons used the same simulator. The second set had fewer
repeated orders to start with. Neither set drew Expansionism or a spear
discount in seat one.

| Player one | Base, 90 min | Retry, 90 min | Base, full | Retry, full |
| --- | ---: | ---: | ---: | ---: |
| Iron orders / repeats / maximum per tile | 52 / 7 / 4 | 50 / 4 / 4 | 67 / 14 / 5 | 60 / 6 / 4 |
| Mean iron drop distance, tiles | 2.60 | 2.63 | 2.45 | 2.46 |
| Miner observations over six tiles | 8.61% | 8.86% | 7.10% | 6.87% |
| Iron gathered | 82,654 | 86,164 | 157,902 | 164,453 |
| Resources gathered | 772,660 | 790,640 | 1,680,951 | 1,701,372 |
| Citizen combat deaths | 452 | 412 | 1,122 | 1,083 |
| Within 12 tiles of town | 193 | 140 | 435 | 362 |
| Buildings lost | 246 | 278 | 695 | 735 |
| Military units lost | 1,268 | 1,308 | 2,445 | 2,459 |
| Military exchange | −12,425 | −17,300 | −16,365 | −27,970 |
| Net production advantage | +104,240 | +121,656 | +335,681 | +347,534 |

Eleven maps had identical checksums throughout. Iron income rose
4.1% overall and the mean drop distance changed by 0.01 tile. Repeated
orders fell on four of the five changed maps. Income rose on three
and fell on two. The military exchange was worse on four.

Wins, losses and timeouts changed from 3/4/9 to 2/3/11. Copper finishes
rose from 14 to 16 and Bronze finishes from 11 to 12. Both versions
reached Bronze by minute 90 on 11 maps. The two new timeouts were very
different.

- On 286, a defeat at 83:45 became a timeout with two land workers and
  no military units. The opponent had 231 land workers and 122 soldiers.
- On 289, a victory at 118:32 became a timeout with 222 land workers
  and 126 soldiers. The opponent had 53 land workers and no soldiers.

### A planting during an attack

None of the 145 Granaries in the retry games had fewer than four plots.
The preview was exact at 144 sites. The same exception occurred in the
control on map 293 at (43,52). At 100:08.714 Classic predicted five
plots and started Granary 16778377. The opponent sent groups of three
and eight to attack it 513 ms later. At 100:09.341 the foundation
planted four fields. The first logged hit followed at 100:10.025.
The log shows that orders intervened but does not identify the blocked
tile. The placement calculation and the planting are 627 ms apart.

## What changes when a town can keep defenders at home

The [focused comparisons](results/classic_home_followups.positions.csv) test
one rule at a time. They include two sets of controls. On 264–279
the opponent is `09e9c10871`. On 280–295 it is `12ce4966ac`.

### Pause new raids when the town is outmatched

On 276 a raid of 31 soldiers retreated. At 57:16 it returned 17
survivors to the pool. Ten seconds later Classic picked 17 soldiers
for another raid, leaving two in reserve. The next snapshot showed
40,275 enemy strength inside the claim versus 16,205 in Classic's
entire army. That raid went into retreat 15 seconds after leaving.

The `raid_pause` trial added one check to the iron retry. If enemy
military strength seen within the town's claim is positive and at least
as high as the entire friendly army's strength, postpone new raids.
The check runs when selecting another party. Existing raids can finish.
A smaller attack can still leave room for a counterattack.

At 57:26 the first different order was an attack by two soldiers in
place of the move by 17. A new raid left at 62:17. Both games reached
150 minutes.

| Player one on 276 | Iron retry | With raid pause |
| --- | ---: | ---: |
| Workers / soldiers at 60 min | 98 / 4 | 105 / 10 |
| Workers / soldiers at 80 min | 114 / 10 | 135 / 49 |
| Workers / soldiers at 100 min | 134 / 2 | 183 / 31 |
| Workers / soldiers at 150 min | 208 / 4 | 241 / 51 |
| Enemy soldiers at 150 min | 69 | 22 |
| Resources gathered | 93,375 | 140,348 |
| Raids sent | 9 | 18 |
| Citizen combat deaths / within 12 tiles | 203 / 54 | 32 / 0 |
| Enemy citizens killed | 49 | 176 |
| Fishing boats lost | 5 | 33 |
| Buildings lost | 39 | 66 |
| Military units lost | 286 | 339 |
| Military exchange | −3,000 | −3,230 |
| Net production advantage | −72,936 | +35,469 |

This is the map that prompted the trial. The army recovered, the town
lost fewer citizens and the opponent's income fell from 157,361 to
106,649. Fishing and building losses rose. The military exchange
remained negative.

Map 283 also had a raid near a change in the local threat level.
The comparison on that map was identical throughout. The new check
did not block the 14 soldiers who left at 47:23.

### Let a poor opening buy its first scout later

The [earlier scout test](CLASSIC_RESOURCE_DEFENSE.md#a-scout-on-slower-openings)
removed a fourteen-minute cutoff for the first Canine Scout, keeping
the existing food requirement and the Prehistoric restriction. The
`scout_after_retry` trial repeats this change with the iron retry already
enabled. Only 264, 268, 277 and 278 missed their scouts on the original
maps. In the trial all four trained one.

| Across four maps | Iron retry | With late scout |
| --- | ---: | ---: |
| Wins / losses / timeouts | 0 / 1 / 3 | 0 / 1 / 3 |
| Reached Copper / Bronze | 3 / 2 | 3 / 3 |
| Resources gathered | 317,566 | 361,090 |
| Land workers left | 501 | 790 |
| Citizen combat deaths / within 12 tiles | 526 / 284 | 201 / 45 |
| Enemy citizens killed | 100 | 506 |
| Fishing boats lost | 91 | 18 |
| Buildings lost | 272 | 196 |
| Military units lost | 804 | 734 |
| Military exchange | −7,795 | −6,640 |
| Net production advantage | −239,065 | −67,009 |

On 264 the town finished with 239 land workers, up from 52. On 278
the AI lost 11 more citizens but killed enough enemy workers to improve
net production advantage by 68,456. On 268 the game was still lost.

On the new maps only 284 and 293 missed the first dog. With the time
limit removed Classic began scouting at 14:50 and 16:22 respectively.
On 293 the outcomes were identical with and without the iron change,
including every checksum. By the old defeat time at 136:33 the scout
game had lost 91 citizens instead of 185. Deaths within 12 tiles of
town fell from 67 to nine. Buildings lost fell from 142 to 38. The
town reached Bronze at 108:04 and had 161 workers, 95 buildings and
12 military units at the limit. The enemy had 223 workers and 110
military units. The two successful checks on 293 cover one map.

### A timeout without a town

On 284 the original AI lost at 118:06. The `late_scout` trial against
the newer opponent reached the time limit with a single military unit
and no remaining buildings, boats or land workers. With the iron retry
enabled as well, the AI lost at 123:00. Both versions with a late scout
missed Copper. In the shared first 118 minutes they lost 205 citizens,
down from 277, but their town was already collapsing. The
[time limit columns](CLASSIC_LOCAL_DUEL.md#compare-two-openings-across-maps)
record the state at the end of a capped game separately from the paired
sample.

A raid at 58:39 pulled 21 workers off their assignments. Two barracks
accepted 19 Spearman orders in the next 20 seconds. A second evacuation
at 76:09 left the town with 1,613 food, 1,785 gold and 745 iron. Copper
cost 1,584 food, 844 gold and 844 iron with these civilization bonuses.
The last iron delivery was 77 seconds earlier. The next one came more
than three minutes later. While 132 land workers were still alive, the
town paid for another nine citizens in one update and for 22 Spearmen
within 31 seconds. By 76:31 the reserve had fallen to 553 food and
115 iron.

## The four changes on 16 maps

The [paired results](results/classic_home_validation.positions.csv) and
[90-minute samples](results/classic_home_validation_90.positions.csv) include
three comparisons on maps 280–295. The base scripts at `12ce4966ac`
played both seats in the control. Player two always kept those scripts.

- **Three** (`combined`, `3b09dedfd1`) adds the iron retry, later
  first scout and pause on new raids.
- **Four** (`all_four`, `215106b205`) adds the limit on advance spending.
  Both comparisons use the same control games and had identical cutoffs.
- **Iron training** (`iron_training`) compares Four directly with Three.
  This isolates the spending change. The shared time can extend beyond
  the point where the base game ended.

Nine of the 16 maps had identical checksums throughout all three
versions. In the other seven, the three changes matched either the
iron retry on its own (five games) or the retry with a late scout
(two). The raid pause made a difference on the original map 276.
The fourth change affected one game on these maps, 284.

| Full games | Base | Three | Four |
| --- | ---: | ---: | ---: |
| Wins / losses / timeouts | 3 / 4 / 9 | 2 / 2 / 12 | 2 / 1 / 13 |
| Reached Copper / Bronze | 14 / 11 | 15 / 13 | 16 / 13 |
| Reached Bronze by 90:00 | 11 | 11 | 11 |
| Games with a scouting dog | 14 | 16 | 16 |

For the table below, **90 min** caps each shared interval at 90 minutes.
**Full** stops at the pair's last shared half-minute sample. The rows
sum player one's results unless marked as enemy results. Staffing and
travel statistics pool observations across games.

| Player one | Base, 90 min | Four, 90 min | Base, full | Three, full | Four, full |
| --- | ---: | ---: | ---: | ---: | ---: |
| Iron orders / repeats / maximum per tile | 52 / 7 / 4 | 49 / 4 / 4 | 67 / 14 / 5 | 61 / 6 / 4 | 60 / 6 / 4 |
| Mean iron drop distance, tiles | 2.60 | 2.62 | 2.45 | 2.52 | 2.47 |
| Miner observations over six tiles | 8.61% | 9.04% | 7.10% | 7.11% | 7.05% |
| Iron gathered | 82,654 | 89,197 | 157,902 | 169,655 | 169,805 |
| Food gathered | 322,684 | 329,113 | 604,510 | 610,070 | 612,892 |
| Resources gathered | 772,660 | 803,980 | 1,680,951 | 1,732,247 | 1,739,341 |
| First plantings / exact previews | 107 / 107 | 108 / 108 | 134 / 133 | 128 / 128 | 141 / 141 |
| Plots per site | 6.88 | 6.95 | 6.81 | 6.88 | 6.94 |
| At most three plots | 0 | 0 | 0 | 0 | 0 |
| Share of completed farms staffed | 92.7% | 92.2% | 88.7% | 88.4% | 88.0% |
| Temple starts / raids sent | 18 / 108 | 16 / 126 | 22 / 181 | 21 / 200 | 20 / 196 |
| Land workers left | 2,706 | 2,674 | 2,752 | 2,952 | 3,038 |
| Citizen combat deaths | 452 | 404 | 1,122 | 917 | 838 |
| Within 12 tiles of town | 193 | 144 | 435 | 360 | 244 |
| Enemy citizens killed | 672 | 665 | 2,037 | 1,925 | 1,929 |
| Fishing boats lost | 32 | 15 | 120 | 127 | 124 |
| Buildings lost | 246 | 233 | 695 | 540 | 581 |
| Military units lost | 1,268 | 1,343 | 2,445 | 2,534 | 2,512 |
| Enemy military units lost | 1,069 | 1,091 | 2,263 | 2,218 | 2,237 |
| Military strength left | 3,142,227 | 2,925,060 | 8,545,880 | 7,874,701 | 7,903,948 |
| Enemy military strength left | 1,478,120 | 1,516,077 | 3,086,940 | 3,108,005 | 3,007,628 |
| Military exchange | −12,425 | −17,940 | −16,365 | −33,880 | −32,285 |
| Net production advantage | +104,240 | +156,877 | +335,681 | +405,942 | +418,294 |

All four changes together raised total income 3.5% and iron income 7.5%.
Income improved on five maps and declined on two. Military exchange
worsened on six and improved on one. On 285 Classic lost 47 fewer
military units yet the opponent lost only 33 compared with 153. Net
production advantage improved on four maps and fell on three.

The 141 Granaries in the updated games planted 978 fields on their
first pass. The completed fields accounted for 82,369 staffed
observations, slightly below the earlier 82,511. The [building loss
breakdown](CLASSIC_LOCAL_DUEL.md#compare-two-openings-across-maps)
shows 226 farms, 19 Granaries, 218 Settlements, no Temples and 118
other structures lost through the common cutoff. The corresponding
base counts were 249, 27, 258, three and 158.

Direct siege responses fell from 34 to three. Every response
targeted a Sampson. Use the [escorted artillery trials](CLASSIC_PLAYTEST_TRIALS.md#scripted-attacks)
to assess defense against Catapults.

### What the timeouts mean

Four outcomes changed. These are the **actual counts at the 150-minute
limit** in the updated game. The earlier victories and defeats set the
cutoffs for most other columns.

| Map | Base result | Land workers, ours / theirs | Military units, ours / theirs | Buildings, ours / theirs |
| --- | --- | ---: | ---: | ---: |
| 284 | Loss at 118:06 | 60 / 224 | 22 / 85 | 63 / 155 |
| 286 | Loss at 83:45 | 2 / 231 | 0 / 122 | 30 / 192 |
| 289 | Win at 118:32 | 222 / 53 | 126 / 0 | 161 / 68 |
| 293 | Loss at 136:33 | 161 / 223 | 12 / 110 | 95 / 164 |

Map 286 gained time but had essentially lost its economy. On 289 the
AI held an overwhelming advantage but did not finish the game. All
three former defeats still had fewer workers and a smaller military
than the opponent at the limit.

On the [second playtest map](CLASSIC_PLAYTEST_TRIALS.md#same-map-with-the-filter-fixed-for-both-runs)
the older scripts controlled seat one under local player limits.
Versions Three and Four as player two reproduced all 6,685 checksum
samples from `12ce4966ac`. Each matched another 3,517 samples after
reloading the same game at 45:00. Version Three also matched with the
deposit and spending traces off. None of these runs replayed the
human player's orders.

## What survived on the difficult maps

The seven selected maps below compare `combined` with `12ce4966ac`
against the older opponent. Totals overlap the earlier tests.
The [focused comparisons](results/classic_home_followups.positions.csv) count
citizens killed by the opponent through the last shared sample. Survivor
counts are from minute 150 if the game lasted that long.

| Map | Citizen deaths | Within 12 tiles | Land workers / military units at the limit |
| --- | ---: | ---: | ---: |
| 264 | 225 → 33 | 158 → 2 | 64 / 8 → 239 / 68 |
| 266 | 293 → 293 | 46 → 46 | Defeat in both |
| 267 | 263 → 253 | 184 → 54 | Defeat → 0 / 3 |
| 268 | 185 → 64 | 127 → 24 | Defeat in both |
| 274 | 440 → 440 | 354 → 354 | 9 / 0 in both |
| 276 | 41 → 32 | 9 → 0 | 232 / 23 → 241 / 51 |
| 278 | 16 → 29 | 0 → 3 | 229 / 34 → 233 / 92 |

Across these maps Classic lost 319 fewer citizens and 67 fewer
buildings. Resources gathered rose from 526,956 to 610,995. The town
lost 176 more military units. Military exchange fell from +15,305 to
−2,085. Net production advantage improved from −331,407 to −153,277.

On 267 the new timeout left two buildings, three military units and
no workers against 219 workers and 188 military units. Of 253 citizen
deaths, 240 occurred during a move. On 274 the enemy finished with
231 workers and 87 military units. Elephant Archers killed 199 of the
354 citizens who died within 12 tiles. Movement accounted for 342
of those 354 deaths.

At minute 100 on 274, Classic had 207 land workers and no military
strength. It had 8,131 food, 35,684 wood, 36 gold and six iron. Nobody
was gathering either metal. One of 53 completed fields had a farmer.
Classic ordered a Simple Bowman at 101:50, followed by a gap of
19 minutes and 39 seconds before the next order for a unit other
than a citizen or fishing boat. The town lost 277 citizens within
12 tiles during minutes 120–140. The [evacuation audit](CLASSIC_RETREATS.md)
tracks which workers were repeatedly sent in opposite directions
and checks the demand for Temples while these towns were under attack.
On 274 a request for a second Temple stayed in the queue for 29 minutes.
[Rechecking that request](CLASSIC_RETREATS.md#rechecking-the-temple-queue)
cut starts from nine to two on this map.

## Paying for training while saving for Copper

Each of these trials starts with the iron retry, late scout and raid
pause. A town with nobody gathering a missing resource ordinarily stops
saving for an advance. This lets the economy function when a resource
cannot be reached. With a full Copper reserve requested in Stone, it
can also spend the savings during a short evacuation.

The first trial, `copper_training`, limited orders for citizens and
soldiers when the town was short of an unstaffed metal. The town
could still train immediately at idle producers. Additional orders
waiting in line needed surplus resources. The opening still paid for
citizens while the workforce, including fishing boats, was below 75.

On the first six maps the trial changed three games. On 276, 286 and
291 all checksums were identical. Across those six maps the trial saved
252 citizens in combat, lost 66 extra buildings and gathered 12,396 fewer
resources. Two defeats became timeouts.

| Map | Citizen deaths | Income | Land workers at the limit | Military units at the limit |
| --- | ---: | ---: | ---: | ---: |
| 264 | 33 → 72 | 103,508 → 66,743 | 239 → 169 | 68 → 10 |
| 266 | 293 → 68 | 33,869 → 50,394 | Defeat → 46 | Defeat → 3 |
| 284 | 205 → 139 | 41,529 → 49,373 | Defeat → 60 | Defeat → 22 |

The first two columns stop at the shared sample. The last two use
the [time limit counts](CLASSIC_LOCAL_DUEL.md#compare-two-openings-across-maps).
The opponents on 266 and 284 still had 100 and 85 military units.
Both towns reached Copper with the change. Neither reached Bronze.

On 264 the town reached Bronze at 98:26 compared with 122:26, yet
net production advantage fell from −7,107 to −58,169. At 38:46 and
38:57 it held back two Spearmen. Ten workers were on iron at 38:30
and 39:00. Gold was the missing metal. The town had 30 gold at both
samples. On 266 and 284 the first change came within two seconds of
workers fleeing.

The `evac_training` trial restricted the rule to periods when Classic
had a danger zone from a recent attack. This spared the first two
Spearman orders on 264. The town still lost 122 citizens and missed
Bronze. On 266 defeat moved from 93:57 to 112:57. On 284 it moved
from 123:00 to 138:20, with 172 buildings lost instead of 42 over
the shared interval.

### Limit orders only when iron is missing

The shipped rule, `iron_training`, applies during the land opening
in Stone. Classic must be saving the full cost of Copper, have less
iron than the advance requires, and have nobody assigned to iron.
In that case an idle producer can still accept an order paid from
the reserve. To put extra citizens or soldiers in line, the town
needs surplus resources. The first 75 workers, including fishing
boats, retain priority. A gold shortage alone leaves the old behavior
intact. The rule needs no particular civilization or unit discount.

Of 22 comparisons with the other three changes, only three maps
changed. All three reached Copper. These are the [six original
maps](results/classic_home_followups.positions.csv) and [16 further
maps](results/classic_home_validation.positions.csv) in the `iron_training`
rows. The 16 include 284, which helped motivate the rule. The other
15 all had identical checksums. This is a targeted recovery on a
small number of maps.

| Map | Shared cutoff | Citizen deaths | Buildings lost | Of which farms | Resources gathered | Outcome |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| 266 | 93:30 | 293 → 68 | 15 → 43 | 0 → 26 | 33,869 → 50,394 | Loss → timeout |
| 268 | 129:00 | 189 → 177 | 73 → 188 | 0 → 83 | 48,099 → 46,500 | Loss in both |
| 284 | 122:30 | 205 → 139 | 42 → 86 | 0 → 67 | 41,529 → 49,373 | Loss → timeout |

Classic lost 303 fewer citizens in combat across those three games.
The town lost 187 extra buildings, 176 of them farms.
The older games stayed in Stone and never had those fields. A loss
can be an unfinished foundation. Counting every farm as a fully paid
building would overstate the cost. The [production balance](CLASSIC_LOCAL_DUEL.md#compare-two-openings-across-maps)
charges listed unit replacement costs and excludes buildings.

On 266 and 284 the outcome and checksums matched the broader
`copper_training` trial. On 264 every checksum matched the better
game from before that trial. On 268 Classic reached Bronze at
81:32 and lost at 131:35, just over two minutes later than before.
Additional time and access to Bronze were insufficient to defend the
town. Military exchange across the three improved by 3,830 and net
production advantage by 42,146.

On 284 the simulator saved at 58:30.622, nine seconds before the
first different order. With the deposit and spending traces off, all
5,983 checksums to 85:00 matched the instrumented game. Reloading
that save reproduced all 1,863 remaining checksums.

## Reproduce a comparison

Use the [local duel setup](CLASSIC_LOCAL_DUEL.md) with the simulator
that includes the armed filter fix at `b3dcf8d45e`. The script snapshots
below keep the opponent and both local versions fixed. All comparisons
used Continental, Prehistoric, Low resources and random civilizations,
without a required perk. The [local bank](CLASSIC_LOCAL_DUEL.md#compare-two-openings-across-maps)
defines each column and the cost of lost units. Where the building
loss events arrived after a sample, the CSV leaves the breakdown
blank. The total is still available. This affected player one on 267
and player two on 291 in the 90-minute files.

```sh
export EE_AI_EXP=deposits,spending
out=$(mktemp -d)
project="$PWD"
mkdir "$out/four" "$out/old" "$out/base" "$out/release"
git archive 09e9c10871 data/ai/classic_lua | tar -x -C "$out/old"
git archive 12ce4966ac data/ai/classic_lua | tar -x -C "$out/base"
git archive 3b09dedfd1 data/ai/classic_lua | tar -x -C "$out/release"
git archive 215106b205 data/ai/classic_lua | tar -x -C "$out/four"
four="$out/four/data/ai/classic_lua"
old="$out/old/data/ai/classic_lua"
base="$out/base/data/ai/classic_lua"
release="$out/release/data/ai/classic_lua"
cp -R "$base" "$out/iron"
cp "$release/build.lua" "$release/econ.lua" "$out/iron/"
cp -R "$out/iron" "$out/scout"
cp "$release/explore.lua" "$out/scout/"
cp -R "$out/iron" "$out/pause"
cp "$release/army.lua" "$out/pause/"
cp -R "$base" "$out/dog"
cp "$release/explore.lua" "$out/dog/"
cp -R "$out/scout" "$out/combined"
cp "$release/army.lua" "$out/combined/"
for trial in copper_training evac_training; do
    mkdir "$out/$trial"
    cp -R "$out/combined" "$out/$trial/classic_lua"
    (cd "$out/$trial" && git apply "$project/tools/classic_ai/pilots/second_playtest/$trial.patch")
done

python3 -I tools/classic_ai/local_bank.py "$out/first" --random-civ \
    --incumbent "$old" --control "$base" --candidate "$out/iron" \
    --jobs 3 --seconds 9000 --seeds $(seq 264 279)
python3 -I tools/classic_ai/local_bank.py "$out/check" --random-civ \
    --incumbent "$base" --control "$base" --candidate "$four" \
    --jobs 3 --seconds 9000 --seeds $(seq 280 295)
python3 -I tools/classic_ai/local_bank.py "$out/check" --report-only \
    --at-seconds 5400 --seeds $(seq 280 295)
```

For other trials, use a fresh output directory and the matching seed
list from the CSV. Use `old` as the opponent for 264–279 and `base`
for 280–295. The folders are relative to `out` unless a shell variable
is shown.

| Trial | Control | Candidate |
| --- | --- | --- |
| `iron_retry` | `$base` | `iron` |
| `late_scout` | `$base` | `dog` |
| `scout_after_retry` | `iron` | `scout` |
| `raid_pause` | `iron` | `pause` |
| `combined` | `$base` | `combined` |
| `copper_training` | `combined` | `copper_training/classic_lua` |
| `evac_training` | `combined` | `evac_training/classic_lua` |
| `iron_training` | `combined` | `$four` |
| `all_four` | `$base` | `$four` |

For the interrupted iron order, run `local_duel.py` on 276 with
`--random-civ --incumbent "$old" --candidate "$out/iron" --seconds 9000
--verify-save-at-ms 1690000`. For the spending decision on 284, unset
`EE_AI_EXP` and use `--random-civ --incumbent "$base" --candidate "$four"
--seconds 5100 --verify-save-at-ms 3510000`. The [playtest replay](CLASSIC_PLAYTEST_TRIALS.md#reproduce-the-trials)
uses different player slots, civilization choices and resources.
