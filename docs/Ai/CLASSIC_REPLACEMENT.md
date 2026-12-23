# How long would replacing the army take?

A bank of iron can pay for a rush. It tells us little about how long it will
take to recover from a defeat. These tests use recent deliveries to size
land recruitment and look at whether the town survives the next attack.
The [pilot positions](results/classic_army_trials.csv) and
[reproduction instructions](CLASSIC_REPLACEMENT_TESTS.md) include the
unselected policies.

The [independent games](#decision-after-sixteen-new-maps) ruled out this
recruitment limit as the default. Three of its sixteen towns sustained
large increases in deaths close to home. The same experiments led to
a separate correction for [shore fights](#why-the-shore-needed-a-separate-fix).

## What the budget measures

The candidate recruitment policy in `98b696100d`
starts in Copper and skips Deathmatch. Both the Prehistoric opening and
Stone play through normally.

1. Sample credited deliveries about every 30 game seconds. Divide the
   change in each cumulative counter by the actual elapsed time, using
   roughly the last three minutes. Until a minute of history exists, use
   the simulator's recent income. A quiet mine gradually loses its budget.
2. Price the living armed land soldiers, including land siege, and the
   active and queued recruits already paid for. Use this player's current
   unit prices. Deduct orders accepted earlier in this update too. Unpaid
   requests still tell the economy manager what the army wants.
3. For each resource a recruit uses, take eight minutes of production
   minus the value already committed in that resource. Divide by the
   price per recruit, round down and clamp at zero. The tightest resource
   sets the order size. Cash, population, the epoch reserve and production
   requirements still apply. Existing units stay in service.

At 64 iron per minute the limit is 512 iron. With 570 iron committed,
the army represents 8.9 minutes of iron deliveries. A Spearman has to wait.
A Bowman that needs gold and food can still train. Even a very large food
surplus cannot supply iron. The estimate excludes time at the barracks
and assumes the measured rate continues. It gives a ceiling on new orders,
so field strength can fall short of it.

### Keeping a defense while saving for an age

A full reserve can stop all military orders while one missing resource
holds up the advance. In that case an idle producer within 24 tiles of
town can start one requested soldier if the army including that recruit
fits within four minutes of each resource it uses. Classic keeps the food
for two citizens and respects the opening's University savings. A fully
funded age takes precedence.

The next such order waits three times the new recruit's replacement
time. For example, a unit costing 30 iron at 60 iron per minute implies
a wait of at least 90 seconds. This limits spending during the reserve.
The army manager decides where the unit goes. No permanent defensive
group is assigned by this rule.

Use [the attack report](CLASSIC_LOCAL_DUEL.md#check-whether-classic-sent-an-attack)
to see the limiting resource and the value already committed. `army.limit`
is sampled at most once per 30 seconds across all classes and resources.
`army.guard` records each accepted order under the reserve exception.

## Seven short comparisons

We played from Prehistoric and checked the saved games before changing
one seat. The seven original games have 47,847 checksum records. All
22,110 checks after loading the original scripts matched uninterrupted
play. Six games use Low resources and vary the local civilization. The
seventh changes seat two on the High-resource playtest map. Both players
are computers. The recorded map and civilizations are shared. The
player's later decisions cannot be replayed from the log.

These are sums from the loaded position to each map's cutoff, between
minute 92 and minute 104. All seven games in each column reached that
cutoff. The columns share the same seven positions and opponent. They
are a screen for a separate validation run.

| Metric | Original | Eight minutes | Two-minute guard | Four-minute guard |
| --- | ---: | ---: | ---: | ---: |
| Reached Bronze | 4 | 6 | 6 | 5 |
| Land workers lost | 197 | 215 | 225 | 152 |
| Fishing boats lost | 43 | 38 | 35 | 51 |
| Soldiers and other military losses | 568 | 471 | 492 | 479 |
| Buildings lost | 121 | 158 | 125 | 110 |
| Land workers left | 1,280 | 1,325 | 1,333 | 1,382 |
| Gathering orders at cutoff, including boats | 1,214 | 1,240 | 1,195 | 1,421 |
| Income | 248,859 | 260,595 | 259,418 | 268,534 |
| Stock and surviving assets | 219,678 | 225,135 | 224,684 | 241,576 |
| Enemy land workers lost | 152 | 70 | 71 | 113 |
| Military exchange | +1,550 | +8,535 | +6,480 | +1,715 |
| Net production advantage | −104,393 | −83,493 | −91,763 | −74,864 |
| Raids sent | 17 | 17 | 16 | 22 |
| Orders under the guard exception | 0 | 0 | 34 | 64 |

The four-minute version reduced land losses on four maps. It raised them
on 297, 303 and 309. Citizen combat deaths within twelve tiles of town
fell from 37 to 19 across the seven games. On 305 the eight-minute limit
alone lost 66 land workers and 59 buildings. Adding four minutes of guard
allowance brought those down to 29 and 19. On 297 the opponent lost 99
land workers in the original game and 19 against the candidate. Counting
raids alone would hide that decline.

On the High-resource map the original lost 72 land workers and the
candidate lost 55. Income rose from 35,750 to 39,564. Neither reached
Bronze before the cutoff. The stricter eight-minute version reached
Bronze and lost just 36 land workers there. Selecting on that map alone
would have missed the damage on 305.

The [exchange calculation](../../tools/classic_ai/exchange.py) uses standard
list prices for both seats. Military exchange is opposing military losses
minus our military losses in resources. Net production advantage compares
credited income after paying the replacement cost of lost military units,
workers and support units. Building losses are reported separately.
Land losses include off-map removals, including some garrison upgrades.
The combat columns require an opposing killer.

### Other ideas

- Moving the limit earlier into army planning also changed demand for
  miners. We kept the order-time test so unfilled requests remain visible.
- Pooling resources hid metal shortages. On 297, 305 and 1627443, the
  three- and five-minute pooled policies lost 224 and 186 land workers.
  The four-minute guard with separate resource ceilings lost 93.
- Waiting to deploy until replacements were ready or a timeout elapsed,
  and trimming dedicated raids, cost 132 buildings on five maps. The
  control lost 89. On 305 and 1627443, defending a choke under the strict
  limit lost 102 land workers but 86 buildings, against 119 and 60 in
  the original. Moving to a nearby tower or choke after an evacuation
  lost 168 workers. Neither placement test adds walls.

### Why the shore needed a separate fix

On seed 303 the strict eight-minute test sent 20 citizens and three
soldiers into a fight with a galley among the raiders. In `80fcb09bd5`
the militia excludes citizens from its strength estimate and attack
order when a visible ship is in that fight. A nearby tower cannot make
a citizen hit the ship. The first 2,074 checks matched. At 78:28.886
the new order sent just the three soldiers.

On that branch warship kills of land citizens fell from 51 to seven,
all land worker losses from 75 to 25, and gathering orders rose from 97
to 190. Military losses rose from 102 to 124. The original without the
army limit lost eleven workers on that map. The shore correction by
itself did not change any of its 3,235 remaining checks. The final
four-minute candidate and the separate four-minute pilot matched on
all seven games.

## Decision after sixteen new maps

**Keep the shipped recruitment rules.** The extra income in the pilot
survived in aggregate. The drop in citizen losses did not. Classic was
also less effective at killing the opponent's workers. The trial code
remains available in `98b696100d`. The warship correction in `80fcb09bd5`
is independent and remains in use.

Both slots start in Prehistoric on seeds 312–327. Player one alternates
between `80fcb09bd5` and `98b696100d` against the same `2a8b35ede9` rival.
Each game runs to victory, defeat or minute 150. The controls had three
wins, four losses and nine timeouts. The candidate had two wins, four
losses and ten timeouts. On 313 a loss became a timeout. On 321 a timeout
became a loss. On 327 a win became a timeout.

The [full positions](results/classic_army_validation.positions.csv) and the
[90-minute positions](results/classic_army_validation_90.positions.csv) come from
uninterrupted games. These sums include the identical opening on each
map. The common window ends at the earlier finish on that map, rounded
down to a 30-second sample. Two maps ended in defeat before Copper for
both versions. A blank breakdown by building type on 312 means the
last loss notification fell outside the sample. The total is available.

| Metric | Original at 90 | Candidate at 90 | Original shared end | Candidate shared end |
| --- | ---: | ---: | ---: | ---: |
| Reached Bronze by sample | 7 | 8 | 10 | 10 |
| Land workers lost | 723 | 863 | 1,879 | 1,979 |
| Land workers killed in combat | 668 | 809 | 1,621 | 1,705 |
| Of those, within 12 tiles of town | 277 | 444 | 718 | 905 |
| Boats lost | 148 | 202 | 271 | 362 |
| Military losses | 1,062 | 947 | 2,137 | 1,944 |
| Buildings lost | 405 | 442 | 1,184 | 1,083 |
| Land workers left | 2,102 | 2,076 | 2,094 | 2,158 |
| Gathering orders | 1,987 | 1,991 | 1,984 | 2,091 |
| Income | 622,320 | 626,814 | 1,309,521 | 1,374,896 |
| Opposing land workers killed in combat | 413 | 325 | 1,220 | 957 |
| Raids sent | 81 | 85 | 118 | 122 |
| Military exchange | +2,160 | +5,390 | −2,205 | +24,825 |
| Net production advantage | −120,189 | −128,616 | −254,289 | −183,112 |

The candidate reached Bronze in an eleventh game after the shared
cutoff. Across complete games, eight controls and seven candidates
reached Dark. Seven on each side reached Middle.

### Where the totals came from

- On 324 the candidate gained 65,296 income. The sum across all sixteen
  was +65,375. Nine games improved, five declined and two were unchanged.
- On 325 the candidate lost 177 extra land workers. It suffered 247 more
  combat deaths near town. That exceeds the net increase across all maps.
  At minute 75 it had 179 workers, nine towers and two military units.
  Its opponent had 157 workers and 53 military units at minute 74,
  rising to 65 military units by minute 76. At 78:30 the candidate had
  180 land workers. Five minutes later it had 35. It placed 30 citizen
  orders and suffered 167 citizen kills in that interval. New orders,
  completions and losses are different counts.
- On 320 the candidate had 101 land workers, 911 gold, 491 iron and
  no military at minute 80. The town was out of defenders while it
  could still pay for training. A Horseman at 75:58.976 set a 400-second
  wait for the next guard order, even for units using different resources.

Across all maps, the number of Copper or later samples with zero
military strength rose from 164 to 178. Samples with zero strength,
less than 30 of each metal and nobody assigned to either rose from
15 to 30. A defense needs time to replace losses before the workers
flee. A hiring rule alone cannot protect citizens from a force this large.
