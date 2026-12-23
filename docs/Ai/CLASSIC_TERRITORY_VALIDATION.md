# Classic defense after Copper

For the final comparison including upgraded fishing boats, see
[both starting positions after the fix](CLASSIC_TERRITORY_RELEASE.md).
The trials below retain their original policies.

## Test design

The [short trials](CLASSIC_TERRITORY.md) identified two ways to
avoid repeated long repairs under fire and one way to place a tower
for the miners who prompted the order. We tested each change
separately on sixteen fresh Prehistoric starts, seeds 328 through
343. Both players ran Classic with random civilizations, low resources
and no cheats on Small Continental at Medium difficulty. The player
under test started with `80fcb09bd5` and the opponent with
`2a8b35ede9`. The ordinary Classic manifest still grants both
players full map knowledge and the garrison fill ability. These
duels measure two AI players under the same rules.

For each [save](results/classic_territory_replays.csv), one communication
tick before the first player reached Copper, we compared a control
reload with the uninterrupted game. All 98,101 post-save checks
matched. The previous divergence on 336 is included. The
[reproduction notes](CLASSIC_WORKER_TESTS.md#sixteen-independent-positions-before-copper)
give the exact versions, commands and patches.

The [positions](results/classic_territory_validation.csv) compare each change
with its own control through the earlier last sample. A policy that
ends a game sooner shortens that comparison. Results and end times
always refer to the completed games. A time limit counts separately
from a win or defeat. The control is on the left of each arrow.
These sixteen pairs per change measure play from the verified save
onward. The opening costs are outside the comparison.

## Which decisions helped?

| Measure through 150 minutes or defeat | Long walk | Outpost | Tower for the requesting crew |
| --- | ---: | ---: | ---: |
| Wins / defeats / limits | 3/4/9 → 2/4/10 | 3/4/9 → 3/3/10 | 3/4/9 → 3/3/10 |
| Reached Bronze by the common sample | 11 → 12 | 11 → 13 | 11 → 13 |
| Land losses | 2,339 → 2,134 | 2,364 → 1,952 | 2,365 → 1,668 |
| Land removals off the map | 227 → 280 | 228 → 234 | 228 → 311 |
| Land deaths in combat | 2,080 → 1,804 | 2,104 → 1,692 | 2,105 → 1,322 |
| Killed within 12 tiles of home | 976 → 781 | 988 → 700 | 989 → 551 |
| Killed while moving | 1,619 → 1,433 | 1,639 → 1,366 | 1,640 → 1,072 |
| Sum of each game's worst minute | 400 → 323 | 400 → 307 | 400 → 338 |
| Boat losses | 250 → 221 | 255 → 262 | 256 → 252 |
| Buildings lost | 1,005 → 934 | 1,018 → 799 | 1,036 → 833 |
| Military losses | 2,120 → 2,229 | 2,122 → 2,202 | 2,122 → 2,241 |
| Military exchange at resource cost | +18,535 → +27,030 | +18,535 → +28,940 | +20,725 → +12,935 |
| Land workers left | 2,250 → 2,413 | 2,294 → 2,640 | 2,293 → 2,806 |
| Gathering at cutoff including boats | 2,061 → 2,038 | 2,101 → 2,203 | 2,100 → 2,376 |
| Soldiers left | 602 → 652 | 600 → 589 | 600 → 681 |
| Raids sent | 133 → 136 | 133 → 142 | 133 → 141 |
| Resources gathered | 1,317,123 → 1,402,455 | 1,332,122 → 1,429,232 | 1,332,136 → 1,476,765 |
| Gathering in the last five minutes | 70,493 → 75,212 | 73,713 → 78,278 | 73,610 → 80,957 |
| Net resource advantage | −197,404 → −101,865 | −229,245 → −97,518 | −246,337 → −77,551 |

Military exchange subtracts own troop costs from the opponent's
losses. Net advantage compares the two sides' gross collection less
worker, military and support casualties. Remaining forces, buildings,
resource mix and the opponent's progress matter separately.

Land losses include citizens consumed by garrison upgrades. The
combat rows exclude removals off the map, including those with
[an old attacker on record](CLASSIC_WORKERS.md#which-orders-preceded-the-losses).
Animals and other causes can also take workers out of the workforce.
Every lost worker still counts toward replacement cost.

### Outpost repairs

Classic skipped 611 individual repair attempts across 96 buildings.
Of those, 448 had local threats and no local defense, 39 were
outnumbered despite some local cover and 124 had a clear destination
but a visible threat on the trip with nobody defending the building.
A single wall can trigger repeated checks. Map 343 alone accounted
for 423 postponements.

Land losses fell on seven maps, stayed level on five and rose on
four. Income rose on ten, tied on four and fell on two. Removing
the two largest drops in land losses, 342 and 343, still leaves
47 fewer land losses and 33,479 additional resources. Wood accounts
for 81,049 of the full 97,110 increase. Gold fell by 973. The
median difference in time to Bronze was zero among the eleven
pairs that both got there. 334 and 337 reached Bronze 29 and
36 minutes later. 333 and 343 reached it only with the rule.

On 333 the control had one land worker and no army left. With
the rule there were 142 workers and 19 soldiers. Income in the last
five minutes went from 150 to 3,774. On 334 the remaining force
fell from 115 to 42 and income fell by 29,267. Adding the number
of soldiers across games hides that reversal.

### The long walk alone

This wider rule also applied to exposed trips to buildings within
24 tiles of town. The win on 335 turned into a time limit. 337 fell
before the cutoff and 343 lasted until the limit. Ten games had
higher military losses. Its economic advantages did not justify
extending the restriction toward town.

### Tower placement

Targeting the original patch cut land losses on seven maps,
left seven unchanged and increased losses on two. The largest
gains came from 333, 342 and 343. Excluding all three leaves
57 additional land losses and just 3,276 more resources across
the other 13 maps. On 331 alone, 114 additional land citizens died.
The reduction on the collapse maps is valuable, but the average
overstates the benefit in a typical game.

There were 128 fewer lost farms and 14 fewer lost Granaries. Unlike
the short pilots, the longer comparisons favored the new sites on
this measure. Troop costs rose from 165,970 to 188,145. The enemy
also spent more on lost troops, from 186,695 to 201,080. A stronger
army at the cutoff came with a worse military exchange.

The 21 targeted site selections on nine maps were each followed
by a tower start. This measures the builder's decision. A start
can still leave a foundation without a completed tower.

On 333 we also saved during the wait for a tower. The order entered
the queue at 2,776,902 ms. After a reload at 3,000,724 ms the
builder still chose tile (34,71) to cover the six workers on
resource 302. Construction started at 3,080,287 ms in both games.
All 704 remaining communication ticks matched.

### Combining the decisions

`combined` applies the outpost rule, the targeted tower and the
[land patrol correction](CLASSIC_TERRITORY.md#a-patrol-that-could-never-select-land).
The same three wins remained. Three losses and ten limits replaced
four losses and nine limits. Bronze was reached by the common sample
in 13 games, up from 11. Ten reached the Dark Age, up from nine.

| Sixteen Copper replays | Control | Combined |
| --- | ---: | ---: |
| Land losses | 2,364 | 2,030 |
| Land removals off the map | 228 | 284 |
| Land deaths in combat | 2,104 | 1,718 |
| Killed within 12 tiles of town | 988 | 607 |
| Killed at 13 to 24 tiles | 829 | 689 |
| Killed at 25 tiles or farther | 287 | 422 |
| Killed while moving | 1,639 | 1,370 |
| Sum of each game's worst minute | 400 | 342 |
| Boat losses | 255 | 295 |
| Buildings lost | 1,018 | 831 |
| Military losses | 2,122 | 2,218 |
| Military exchange at resource cost | +18,535 | +20,710 |
| Land workers left | 2,294 | 2,829 |
| Gathering at cutoff including boats | 2,101 | 2,459 |
| Soldiers left | 600 | 725 |
| Army strength | 5,777,792 | 5,172,947 |
| Raids sent | 133 | 115 |
| Resources gathered | 1,332,122 | 1,440,224 |
| Gathering in the last five minutes | 73,713 | 78,788 |
| Net resource advantage | −229,245 | −108,304 |

Distance uses the rounded-down town distance at death. All combat
deaths in these games had a location. Classic postponed 471
repairs at 150 distinct buildings. All 21 targeted tower selections
on ten maps had a corresponding start.

The combined policy kept more people alive at home while more
died in the field. Eight maps had fewer lost land workers, three
tied and five got worse. More soldiers remained, yet the sum of
current hit points times attack fell by 10.5%. The AI launched
18 fewer raids. Leaving out 333, 342 and 343 gives 132 **more**
land losses and 8,387 fewer resources.
Those three maps are part of the result. They explain why an
independent comparison against the latest Classic is important.

## What happened after the cutoff?

The [extended games](results/classic_territory_extended.csv) revisit six
maps with large changes in the state of either town. They are a
diagnostic sample. Each run starts in Prehistoric, follows the same
game through the original endpoint and continues to 180 minutes or
defeat. `verified_ticks` counts the communication ticks checked
against the first run, starting at the checkpoint for a changed
policy. Values in this file describe each side at its own last
observation. Use the earlier paired table for equal-time scores.

On 333 the control fell at 152:02. The repair rule alone kept it
alive until 176:43. On 343 the corresponding defeats came at
149:55 and 172:20. Both towns reached the Dark Age and survived
to 180 minutes with targeted towers alone. On 333 the AI had 238
land workers and 38 soldiers against 235 and 64. On 343 it had
159 land workers and five soldiers against 230 and 68. These
extra 30 minutes show how misleading a town's worker count can be.

| Seed | Control | Outpost repairs | Targeted towers | Combined |
| --- | ---: | ---: | ---: | ---: |
| 331 | 123 / 20 | 232 / 44 | 236 / 15 | 200 / 8 |
| 333 | Lost 152:02 | Lost 176:43 | 238 / 38 | 236 / 43 |
| 334 | 242 / 73 | 232 / 48 | 242 / 73 | 241 / 66 |
| 340 | 240 / 53 | 242 / 28 | 239 / 34 | 241 / 48 |
| 342 | 72 / 11 | 235 / 1 | 101 / 3 | 103 / 3 |
| 343 | Lost 149:55 | Lost 172:20 | 159 / 5 | 201 / 16 |

Each pair gives remaining land workers and soldiers at 180 minutes.
On 340 the combined policy left 48 soldiers facing 19. On 342 only
three remained against 97. On 333 and 343 the combined policy held
on in Bronze. Both towns gathered fewer than 1,500 resources in
the last five minutes. The towers alone worked better there on both
epoch progress and late income.

## Selecting the finalists

The targeted tower had the best land survival, total gathering and
net resource advantage of the three individual changes. The
combination had more workers gathering and more soldiers at the
cutoff, with lower army strength and fewer raids. It postponed
471 repairs compared with 611 for the repair rule alone. We kept
both tower strategies for the final comparison and held the
corrected patrol code constant.

A separate check of `tower_patrol` on 339 caught the one return
order logged with targeted towers after Copper. Four soldiers went
to (70,75) to guard workers. Across that game losses rose from 23
to 29 land workers and fell from 181 to 177 soldiers compared with
the tower change alone. On 329 the [full opening](results/classic_patrol_openings.csv)
with the tower and patrol changes reached epoch six with 227 workers
and 73 soldiers. The original control finished in epoch five with
229 workers and 38 soldiers.

The fresh test uses seeds 344 through 359 and starts all three games
on each seed in Prehistoric. Both control players run the same
Classic scripts as `80fcb09bd5`. The opponent in the second seat
keeps those scripts throughout. Compare targeted towers and the
corrected patrol with and without the repair rule. First check
defeats and collapses, then worker losses, the remaining economy
and the ability to fight. Inspect changes per map, including the
cost of losses and raids, before choosing the default.

## Sixteen fresh starts

The [48 games](results/classic_territory_holdout.csv) used the same Small
Continental setup and random civilizations. Every run started in
Prehistoric and ended in a win, a loss or at 150 minutes. We
compared each seed at the **earliest last sample across all three
games**. This includes the opening economy. The win and loss
columns refer to the completed games. Time limits remain unresolved
even when a player has lost the entire land economy.

| Player one, totals across 16 starts | Control | Towers and patrols | With outpost repairs too |
| --- | ---: | ---: | ---: |
| Wins / losses / time limits | 3 / 3 / 10 | 3 / 3 / 10 | 3 / 3 / 10 |
| Reached Bronze by the shared sample | 13 | 13 | 12 |
| Reached Dark by the shared sample | 8 | 11 | 11 |
| Land losses | 1,786 | 1,411 | 1,660 |
| Land removals off the map | 243 | 225 | 243 |
| Land deaths in combat | 1,508 | 1,130 | 1,349 |
| Killed within 12 tiles of town | 551 | 408 | 630 |
| Killed at 13 to 24 tiles | 700 | 456 | 493 |
| Killed at 25 tiles or farther | 257 | 266 | 226 |
| Killed while moving | 1,184 | 817 | 1,095 |
| Sum of each game's worst 30 seconds | 219 | 131 | 164 |
| Sum of each game's worst minute | 293 | 179 | 243 |
| Fishing boats lost | 256 | 295 | 271 |
| Food credited from fishing | 120,793 | 115,513 | 118,931 |
| Buildings lost | 649 | 492 | 531 |
| Farms lost | 258 | 137 | 167 |
| Granaries lost | 21 | 8 | 14 |
| Military losses | 2,541 | 2,484 | 2,443 |
| Cost of lost workers and boats | 102,100 | 85,300 | 96,550 |
| Cost of lost military | 207,375 | 193,830 | 186,755 |
| Cost of enemy military losses | 182,525 | 175,385 | 163,195 |
| Military exchange | −24,850 | −18,445 | −23,560 |
| Land workers left | 2,661 | 2,689 | 2,648 |
| Gathering at cutoff including boats | 2,352 | 2,613 | 2,477 |
| Soldiers left | 853 | 998 | 1,004 |
| Army strength | 5,187,846 | 5,466,367 | 6,706,523 |
| Raids sent | 149 | 181 | 198 |
| Resources gathered | 1,507,550 | 1,543,238 | 1,539,871 |
| Gathering in the last five minutes | 80,015 | 89,493 | 88,880 |
| Net resource advantage | −135,848 | +48,837 | +56,598 |

### How much depends on the map?

With towers and patrols the same 13 towns reached Bronze.
Eight got there sooner, four at the same time and one later.
The median improvement was 69 seconds. The same three games
ended in victory and the same three in defeat. On 357 the town
won at 107:15 instead of 126:54. On 344 it lost at 101:25
instead of 119:27.

Five entire tick files matched the control. In ten of the other
eleven games the first different decision was a tower for an
active crew. The 26 recorded choices led to 26 construction starts
for 25 distinct targets. On 344 the first change was a patrol
of two soldiers. Treat all later differences as results of
playing out that game, including the opponent's response.

Land losses fell on eight maps and rose on three. Four maps
accounted for **379 fewer losses**. Across the remaining twelve,
the AI lost four more land citizens, lost four more buildings
and gathered 48,796 fewer resources (4.2%). The improvement is
concentrated in large fights. Income rose on just four of the
sixteen maps and fell on seven.

| Seed | Land losses | Workers left | Soldiers left | Resources gathered | What to check |
| --- | ---: | ---: | ---: | ---: | --- |
| 345 | 294 → 184 | 101 → 55 | 27 → 11 | 76,961 → 61,056 | A smaller economy can lose fewer workers. |
| 346 | 112 → 44 | 237 → 232 | 14 → 70 | 117,060 → 144,871 | The other army shrank from 44 to 11. |
| 352 | 156 → 29 | 241 → 227 | 28 → 143 | 106,140 → 150,308 | The enemy had one worker left, down from 229. |
| 356 | 160 → 86 | 0 → 111 | 3 → 21 | 41,204 → 69,614 | The surviving town still faced 63 soldiers. |

On 345 alone the AI lost 73 boats, up from 21. Food from fishing
fell from 10,210 to 4,630. Across the other fifteen games, boat
losses fell by 13 and fishing food rose by 300. The
[replacement tests](CLASSIC_TERRITORY.md#when-fishing-boats-keep-dying)
explore a different approach to this weakness on earlier saves.

### What did the repair rule add?

The extra rule postponed 802 orders for 132 buildings on 15 maps.
Of these, 450 were for danger along the approach, 265 for an
unguarded building and 87 for an outnumbered defense. In these
games 24 targeted towers started. The larger army, extra 17 raids
and lower cost of lost troops are real benefits in the totals.
The military exchange still worsened by 5,115 compared with
towers and patrols alone.

With the rule the AI lost **249 more land workers** and 39 more
buildings. It suffered 222 more combat deaths within 12 tiles
of town and 40 fewer beyond 24. The town on 344 lasted until
148:12 with the rule. On 356 it had only two land workers left
at 150 minutes, down from 111. Even a rule restricted to distant
buildings can change which troops and workers are available later
at home.

## Beyond 150 minutes on the five disputed maps

The [15 longer games](results/classic_territory_followup.csv) cover the
five seeds where all three games timed out and at least one
town had fewer than 60 land workers or the stronger army changed
sides between control and `tower_patrol`. Both selection criteria
use just those two policies. This is a diagnostic sample chosen
after seeing the first results. It cannot estimate the win rate
across maps. Each replay started in Prehistoric and matched the
original through 150 minutes. The [verification](CLASSIC_WORKER_TESTS.md#following-a-time-limit-to-180-minutes)
covered 158,160 communication ticks and 1,106,904 game and AI
events across the fifteen reruns.

| Seed | Control | Towers and patrols | With outpost repairs too |
| --- | ---: | ---: | ---: |
| 345 | 70 / 6 | 4 / 1 | Lost 175:21 |
| 346 | 197 / 29 | 232 / 95 | 234 / 112 |
| 349 | 241 / 71 | 243 / 22 | 242 / 53 |
| 352 | 153 / 6 | Won 153:27 | Won 171:45 |
| 356 | Lost 161:47 | 97 / 12 | Lost 169:05 |

Unfinished games show land workers / soldiers at 180 minutes.
Each result refers to player one. On 345 both surviving towns
were badly behind. The tower and patrol version collected only
404 resources in its last five minutes against 8,545 for the
opponent. On 346 the opposing army went from 120 soldiers to
two. On 349 the tower and patrol version went from having the
larger army in the control to facing 54 soldiers with only 22.

On 352 the original player still had 153 workers at 180 minutes,
yet gathered just 632 resources against 9,825 over the last five
minutes. Both tower policies won. On 356 the town that survived
had 97 land workers at the limit and gathered 2,910 in those
five minutes. The opponent had 228 and gathered 11,396. That is
a rescue from immediate defeat with a long way left to recover.

### Why the extra repair rule stays experimental

The extra repair rule looked promising in the short trials and
helped a few weak towns hold out longer. It also saved troops and
sent more raids in the fresh games. Against that, it cost 249
land citizens over the tower and patrol version in the fresh
comparison, lost 345 and 356 in the extensions and took 18 more
minutes to win 352. Keep the existing repair behavior. The
[repair patch](../../tools/classic_ai/pilots/territory/outpost_trial.patch)
and [tests](../../tools/classic_ai/pilots/territory/repair_tests.lua)
remain available. A future test can isolate a single exposed
building and follow the next job of each worker spared the trip.

## Testing both starting positions

**The first seat overstated the benefit.** Fewer citizens died in
large attacks near town, but losses at distant sites increased.
The second seat lost more land workers and gathered less. A
separate bug in how hiring counted upgraded fishing boats inflated
the loss total on 345. These results retain that bug so that the
effect of a correction can be measured separately.

The [two-seat table](results/classic_territory_both_seats.csv) uses the
same 16 maps, towns and civilizations as the first fresh test.
We reused the original 16 control games and 16 tower and patrol
games, then played 16 new games with the change in seat two.
The opponent always ran `80fcb09bd5`. The [instructions](CLASSIC_WORKER_TESTS.md#changing-the-other-seat)
give the commands and a short calculation that works with just
the CSV. These are **16 maps and 48 games**. Both control rows
for a map come from the same match. Exchange and net advantage
sum to zero in the control for that reason.

Compare all three games through the earliest last sample on
the map. The return game takes the place of the repair trial in
setting that cutoff, so some seat-one totals have changed. Each
cell below gives control → towers and patrols. Outcomes use
the full games.

| Measure | Seat one | Seat two | Both positions |
| --- | ---: | ---: | ---: |
| Wins / losses / time limits | 3/3/10 → 3/3/10 | 3/3/10 → 3/3/10 | 6/6/20 → 6/6/20 |
| Reached Bronze | 13 → 13 | 13 → 13 | 26 → 26 |
| Reached Dark | 9 → 11 | 10 → 10 | 19 → 21 |
| Land citizen losses, all causes | 1,743 → 1,379 | 1,185 → 1,618 | 2,928 → 2,997 |
| Land deaths credited to enemy, on map | 1,476 → 1,108 | 849 → 1,133 | 2,325 → 2,241 |
| Within 12 tiles of town | 522 → 396 | 281 → 325 | 803 → 721 |
| 13 to 24 tiles | 698 → 446 | 393 → 514 | 1,091 → 960 |
| 25 tiles or farther | 256 → 266 | 175 → 294 | 431 → 560 |
| Killed on the move | 1,158 → 797 | 632 → 801 | 1,790 → 1,598 |
| Sum of each position's worst minute | 293 → 178 | 181 → 196 | 474 → 374 |
| Fishing boats lost | 242 → 288 | 336 → 243 | 578 → 531 |
| Buildings lost | 616 → 465 | 637 → 686 | 1,253 → 1,151 |
| Soldiers lost | 2,498 → 2,466 | 2,256 → 2,409 | 4,754 → 4,875 |
| Military replacement cost | 203,035 → 190,195 | 178,815 → 177,550 | 381,850 → 367,745 |
| Military exchange | −24,220 → −19,910 | +24,220 → +15,115 | 0 → −4,795 |
| Land workers left | 2,682 → 2,694 | 2,903 → 2,844 | 5,585 → 5,538 |
| Gathering, including boats | 2,373 → 2,674 | 2,779 → 2,541 | 5,152 → 5,215 |
| Soldiers left | 875 → 994 | 788 → 767 | 1,663 → 1,761 |
| Raids | 148 → 180 | 162 → 128 | 310 → 308 |
| Resources gathered | 1,486,987 → 1,514,035 | 1,559,466 → 1,471,641 | 3,046,453 → 2,985,676 |
| Last five minutes | 81,557 → 89,831 | 87,610 → 81,663 | 169,167 → 171,494 |
| Net resource advantage | −121,699 → +47,973 | +121,699 → −31,130 | 0 → +16,843 |

### When the results changed

At each checkpoint we stopped at the earlier of the indicated
minute and the shared cutoff. These are differences summed over
both positions, with positive numbers indicating more of the
named quantity. At 90 minutes the new version had a larger army
and **425 fewer gatherers**. At 120 minutes land losses were down
77 and the number gathering was nearly even. By 150 minutes,
combined army strength was up 14.2%. Higher gold and iron
production together added 18,422 resources, while wood fell
63,407. Net advantage rose on eight maps and fell on eight.

| Through minute | Land losses | Buildings lost | Gathering | Soldiers left | Gathered | Net advantage |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 90 | +34 | −24 | −425 | +99 | −28,157 | −56,602 |
| 120 | −77 | −80 | −14 | +237 | −42,560 | −36,243 |
| 150 | +69 | −102 | +63 | +98 | −60,777 | +16,843 |

On the 13 paired Bronze arrivals per seat the median change was
69 seconds earlier for seat one and 162 seconds later for seat
two. Building losses fell on eleven maps, rose on four and held
steady on one. Enemy-attributed losses in the worst minute fell
on eight, rose on four and tied on four. Each comparison averages
both positions within the same map.

- On **344** the second seat won the control at 119:27. With the
  changes it ran out of time despite facing no remaining enemy
  workers or soldiers. On **356** it won at 133:09. In the control
  it had already reduced the other player to zero workers and
  soldiers by the time limit. The scoreboard alone hides both
  problems finishing a game.
- On **349** the second seat lost 99 citizens to enemies beyond
  24 tiles, up from 17. It gathered 34,357 fewer resources and
  had 18 soldiers against 106 at the limit.
- On **352** the second seat lost 192 citizens to enemy action,
  up from 19. It still had 234 workers but only two soldiers
  facing 54. Its last five minutes brought in 6,861 resources,
  down from 9,766.
- Excluding the four maps that supplied the large gains for seat
  one (345, 346, 352 and 356), combined land losses rose by 98,
  building losses rose by 17 and net advantage fell by 97,064.
  This sensitivity check uses the first test's results to choose
  maps. It shows the need to keep checking both positions.

### What the towers actually did

Nine of the 32 changed-seat games matched the control tick for
tick. In 21 the first different decision concerned protection
of a resource crew. In two it concerned a land patrol. In the
[construction records](results/classic_territory_towers.csv), 53 targeted
tower choices led to 53 starts for 51 distinct targets counted
within games. Thirteen original foundations later dealt a total
of 10,174 damage to enemies. Two of those towers were later lost.
On 347 one foundation was lost unfinished. For the other 39
there was no direct evidence of damage dealt or a loss under the
original ID. The [ID checks](CLASSIC_WORKER_TESTS.md#what-happened-to-the-tower-foundations)
explain why a quiet tower can be hard to follow after an upgrade.

### Why the land total rose

On 345 the second seat reached Imperial at 138:58.874. It had
226 land workers and 17 boats, exactly the target of 243.
The boats upgraded from class 109 to 365. Hiring still looked
for Bronze boats, while the army counted every fishing boat.
Classic kept training replacement citizens and deleting
workers to get back to 243 even with roughly 180 population
slots free.

From 139:48.521 to 149:33.341 the army requested **179 deletions
in 20 batches**. All 20 had successful delete receipts and the
same number of on-map citizen losses at that time. In those
batches 176 workers were cutting wood. Nine victims still had a
player as the last attacker and one had an animal. These ten
show why the last attacker alone is imperfect evidence of cause.
The table retains all losses, including the nine enemy credits.
Two other workers went off map during the period after Imperial.
The AI ordered 188 citizens after the transition. The older
[worker target investigation](AI_RESEARCH.md) found a different
cause of the same train-and-delete cycle in earlier games.
The [fishing fix and retest](CLASSIC_FISHING_UPGRADES.md) cover
this town and paired starts in all 15 epochs.

## Returning to the second playtest

The [paired games](results/classic_territory_playtest.csv) use seed
1627443, High resources, the player's custom civilization and
its bonuses, and Byzantine Rome as the opposing AI. The local
AI has normal fog and pays for garrison upgrades. Both games
matched the map, initial stocks, capital, resource scan and
both players' civilization upgrades in the original log.
The [reproduction steps](CLASSIC_WORKER_TESTS.md#the-second-playtest-setup-with-the-selected-scripts)
use Classic to play the human seat. The human's orders and raids
are absent. Treat this as one additional setup.

At **93:30** in the actual playtest, the human had 146 land
workers and 60 soldiers and had gathered 57,465 resources.
The AI had four workers and no soldiers and had gathered
26,696. In the two AI games the defender still had a large
workforce at this point. It was under less pressure from the
other Classic player than it had been from the human.

| Defender, seat two | Control at 93:30 | Towers at 93:30 | Control at 150:00 | Towers at 150:00 |
| --- | ---: | ---: | ---: | ---: |
| Land workers left | 179 | 184 | 4 | 62 |
| Gathering, including boats | 138 | 72 | 2 | 1 |
| Soldiers left | 3 | 12 | 0 | 4 |
| Land losses | 88 | 77 | 502 | 451 |
| Buildings lost | 15 | 33 | 157 | 130 |
| Resources gathered | 44,770 | 46,883 | 70,436 | 77,079 |
| Last five minutes | 5,642 | 5,409 | 443 | 1,212 |

The first different decision at 60:59.988 assigned a tower to
four workers at resource 201. The foundation at (47,52) took
its first damage 44.776 seconds later and fell unfinished at
61:52.766. By 115 minutes the defender had 195 land workers
against 34 in the control. Both games ended at the time limit
with the defender still in Copper facing a Renaissance economy.
The tower and patrol version lost 49 fewer workers to enemy
action, including 90 fewer deaths while moving. One gatherer
at the limit is a collapse even with 62 workers still alive.

### Checking the price of Bronze

Both defenders requested Bronze around minute 62. Neither
paid. The base database lists 1,000 food and 500 of each
metal. A [queue trace](CLASSIC_WORKER_TESTS.md#checking-live-bronze-costs)
showed the actual price here was **2,640 food, 1,320 gold and
1,320 iron**. The technology was available. No funded attempt
appeared in either traced window. At 74:30 in the tower game
the stock was 3,752 food, 1,140 gold and 964 iron. In all 177
half-minute samples from 62:00 through 150:00 the two metals
were never both sufficient in either game. For this position
the next question concerns metal income and spending under
pressure.

### Integrity of the final comparisons

We checked 822,889 communication ticks across the 48 fresh
games, 15 extensions, 16 return games and two playtest setups.
A temporary storage quota had interrupted trace writes in ten
runs. Each affected run was repeated from the start with the
same executable, settings and scripts. All 89,185 intact earlier
ticks matched. Only complete runs enter the tables.
