# Classic recovery after a raid

The second playtest raised two questions about rebuilding. How many
farm plots can workers use when the town is under attack? What happens
to an economy that survives the initial raid but has almost no army
to protect it? These tests follow the [Temple construction change](CLASSIC_RETREATS.md#rechecking-the-temple-queue)
at `2a8b35ede9`.

## Decisions

- [Granaries](#when-to-wait-for-better-farmland) can wait for better land
  at the claim limit when eight finished fields are vacant and the town
  has enough food. Classic still plants on a cramped site if it needs
  the food. This change is in `745f0526b8`.
- [The decision log](#reading-the-granary-decision) records what
  the town could afford when choosing a cramped site. We also
  [tested a wider search for enemies](#planting-under-fire) after
  finding that some towns lost new fields within seconds.
- [Retreat destinations](#where-retreat-and-temple-spending-helped)
  and the existing Temple training budget stay as they were. The
  experimental alternatives cost too many workers on some maps.
- [Emergency training](#spending-the-reserve-for-immediate-defense)
  helped in one seat but cost an advance or an entire town on other
  maps. Keep the normal reserve for the next epoch.
- [New raids](CLASSIC_ATTACK_TIMING.md#the-default-after-the-trials)
  wait one minute after an outnumbered evacuation near home from
  Copper onward. Regular attack orders keep their usual timing.
- The [extended playtest](CLASSIC_ATTACK_TIMING.md#surviving-the-next-attack) shows why
  preserving workers for another 15 minutes can overstate recovery.
  All three towns lost their armies.
- The [attack records](CLASSIC_ATTACK_TIMING.md#what-the-attack-groups-actually-did) separate
  forming a group, receiving an order, leaving town and causing damage.

## What happened after minute 95

The [playtest map runs](results/classic_playtest_recovery.positions.csv) used
seed 1627443 from Prehistoric with the same starts and civilizations
as the human game. Classic played both sides. Seat one used ordinary fog,
real garrison costs, Expansionism and all six Spearman bonuses. The
defender in seat two played Byzantine Rome. The last human economy
sample was at 93:30. The games here continue to 110:00. None of the
human orders were replayed.

- **Control** uses `2a8b35ede9` in both seats.
- **Retreat** (`rear-drop`) prefers a reachable drop site on the workers' side of the
  approaching force when the fallback would send them across it.
- **Temple** (`temple-budget`) protects Bronze savings from training Priests, Prophets and
  Emissaries during a mine interruption. Other units keep their usual
  budget rules.
- **Combined** (`stronghold`) includes both changes and the first Granary delay below.
  The Granary delay never triggered for seat two on this map.

| Seat two | Control | Retreat | Temple | Combined |
| --- | ---: | ---: | ---: | ---: |
| Land workers at 93:30 | 175 | 175 | 184 | 184 |
| Land workers at 95:00 | 70 | 77 | 151 | 149 |
| Land workers at 110:00 | 39 | 47 | 176 | 60 |
| Army at 110:00 | 7 | 0 | 4 | 4 |
| Opposing army at 110:00 | 123 | 120 | 154 | 104 |
| Buildings left at 110:00 | 53 | 78 | 117 | 105 |
| Citizen combat deaths by 110:00 | 280 | 280 | 204 | 320 |
| Military units lost | 116 | 126 | 105 | 106 |
| Fishing boats lost | 24 | 20 | 23 | 23 |
| Buildings lost | 77 | 54 | 35 | 34 |
| Resources gathered | 49,046 | 48,726 | 57,489 | 55,482 |
| Military exchange | +2,705 | +3,405 | +2,410 | +4,810 |
| Net production advantage | −43,330 | −44,270 | −28,812 | −34,393 |

All four games reached the time limit. The combined policy had the
best military exchange but the most citizen deaths. The Temple policy
preserved a workforce, yet faced 154 military units with four. The
military exchange is enemy replacement cost lost minus our own. The
production comparison subtracts the value of lost workers, military
and support units from each side's income before taking the difference.
[Building losses are separate](../../tools/classic_ai/exchange.py).
The CSV records seat one first. Its `enemy_*` fields describe the
defender, and its two exchange columns have the opposite sign to this table.

### When the metal ran out

At 74:58.955 seat two bought three Prophets and a Priest from one
Temple in a single update. The four orders used 725 gold and 650 food,
leaving 93 gold. In the Temple test Classic skipped those four orders.
It still bought nine Spearmen, a Super War Raft and a Horseman. The first
checksum difference appeared at 74:59.411.

In that test the militia saw **44 raiders** near a worker at 93:29.429
and ordered 30 workers to move. At 93:30.113 the town view still showed
zero threat. The [town view](../../crates/ee_sim/src/ai/next_game.rs)
counts visible military strength within 25 tiles of the town center.
The [militia](../../data/ai/classic_lua/militia.lua) looks within ten
tiles of the victim. A worker can be inside the town's radius with
the attacking troops just outside.

At 93:32.165 Classic paid for Bronze, leaving 20 gold and 11 iron. At
94:26.429 it sent 103 workers away from 48 raiders. Only one soldier
was available for that response. The town reached Bronze at 94:52.
The control and Retreat stayed in Copper through 110 minutes.

| Seat two from 95:00 to 110:00 | Control | Retreat | Temple | Combined |
| --- | ---: | ---: | ---: | ---: |
| Gold gathered | 3 | 99 | 234 | 303 |
| Iron gathered | 33 | 81 | 558 | 407 |
| Samples with neither metal staffed, out of 30 | 28 | 13 | 6 | 7 |
| Food gathered | 2,824 | 2,808 | 6,460 | 5,650 |
| Citizen combat deaths | 79 | 87 | 87 | 201 |
| Military units lost | 6 | 16 | 24 | 25 |
| Buildings lost | 47 | 24 | 14 | 13 |

### Check the continuation

Each experiment started from Prehistoric through minute 95.
To continue to 110 we loaded the matching save at 65:00.495 and
checked both seats' script memories. The initial 4,578 checksums matched
through the save. All 2,107 subsequent checksums matched the uninterrupted
game up to minute 95. We also compared every command receipt, death,
deposit, economy sample and field sample over the overlap. The loader
emits an initial sample and restarts diagnostic incident numbering. We
skipped that extra sample and ignored only the incident number in death
records. The 15-minute comparison begins after the common sample at
5,700,002 ms. The [reproduction commands](CLASSIC_RECOVERY_TESTS.md)
run straight through.

## When to wait for better farmland

The [pressure tests](results/classic_recovery.positions.csv) change seat one.
The control uses `2a8b35ede9` through seed 295. The opponent uses
`09e9c10871` below 280 and `12ce4966ac` on 280–295. For the
[nearby defender tests](CLASSIC_ATTACK_TIMING.md#holding-only-nearby-defenders)
on 298 and 303 we used `745f0526b8` against `2a8b35ede9`.
All start in Prehistoric on Continental with Low resources and
randomly drawn civilizations fixed within each pair. Both seats
on these random maps use Classic's standard full map vision and
automatic garrison filling. Only seat one on the playtest map
has the human player's visibility and garrison costs.
We chose maps for the problems observed in previous games. These tests
show how the rules work in a crisis. They cannot tell us how often
an ordinary game will reach one.

The total `lost_buildings` comes from the simulator. When the
[separate count by type](CLASSIC_LOCAL_DUEL.md) cannot account
for every loss, we leave the breakdown blank. This affects some
samples on 267, 274 and 298. A blank does not mean zero losses.

On 239 and 277 the towns ran out of good sites. All three trials
kept the [coastal placement checks](CLASSIC_HOME_DEFENSE.md#choose-a-granary-and-finish-its-fields).
Each considered a delay only after expanding to the full claim, finding
at most three plots and counting at least eight **finished, unstaffed**
fields. Empty fields include any that are unsafe to visit. We checked
the food budget as well because the existing fields may remain out of
reach.

- **Keep savings** (`vacant_ring`) sets aside food for the pending
  advance and 15 new workers.
- **Pay 15 workers** (`worker_food`) uses the ordinary affordability
  check. That check can release the savings if, for example, no one
  is gathering a required metal.
- **All urgent orders** (`field_priority`) uses the economy manager's
  estimate for replacement citizens, missing defenders and immediate
  construction. It reserves at least the price of 15 citizens for
  these needs, plus the food earmarked for the next epoch. If eight
  fields are still vacant and food still covers this budget, Classic
  can wait a minute before searching again. It can resume sooner if
  either condition changes.

Both games reached 150 minutes in every trial. The games were
unchanged at [minute 90](results/classic_recovery_90.positions.csv).
The site count uses initial plantings only. The staffing rate pools
all observations of completed farms at 30-second intervals.

| Seat one | Base | Keep savings | Pay 15 workers | All urgent orders |
| --- | ---: | ---: | ---: | ---: |
| One-minute deferrals | 0 | 4 | 15 | 3 |
| First plantings / exact previews | 43 / 43 | 33 / 33 | 30 / 30 | 39 / 39 |
| Plots per site | 4.30 | 5.03 | 5.20 | 4.67 |
| At most three plots | 14 | 3 | 1 | 8 |
| Share of completed farms staffed | 68.0% | 66.8% | 68.1% | 70.0% |
| Food gathered | 69,174 | 65,134 | 66,405 | 68,478 |
| Resources gathered | 160,421 | 158,360 | 159,125 | 161,716 |
| Land workers left | 348 | 248 | 269 | 350 |
| Citizen combat deaths | 512 | 530 | 539 | 489 |
| Buildings lost | 200 | 165 | 158 | 194 |
| Military units lost | 244 | 250 | 247 | 247 |
| Strength at cutoff | 5,000 | 0 | 0 | 0 |
| Military exchange | +11,945 | +11,150 | +7,030 | +10,485 |
| Net production advantage | −197,548 | −201,352 | −203,850 | −196,545 |

The largest reduction in small plantings cost 79 workers and 2,769
food. Accounting for all urgent orders left the checksums on 239 unchanged. On
277 it passed over three-plot sites at 133:35, 134:37 and 135:38.
Classic planted five fields at 136:40 and six at 149:08. These two
Granaries replaced six small plantings. The town lost 67 citizens in
combat, down from 90, and six fewer buildings. It still finished with
no military strength and gathered 696 less food.

The number gathering at the end of 277 rose from 84 to 173. The
town had 42 on food compared with 39 in the control. Most of the
other gatherers were on wood. The workers still had a large stockpile
of wood, while recent fighting had interrupted mining.

An additional search (`field_around`) on 239 checked the edges of the
claim near active drop sites with workers, rejecting known danger and
disconnected land. It ran only when the town could not wait
for a better site. The complete event log matched the baseline
byte for byte. There was no improvement to justify the extra search.

On 277 a separate run saved at 8,020,301 ms, during the first pause
in construction. The reload matched all 1,146 remaining checksums
through 9,000,131 ms and both players' script memories at load. This
run omitted the deposit and spending traces. All 10,544 checksums
also matched the original game with traces enabled.

### Sixteen other maps

We then tested `field_priority` on seeds 296–311. The control used
`2a8b35ede9` in both seats. Only seat one changed. The
[full comparisons](results/classic_recovery_validation.positions.csv) and
[90-minute samples](results/classic_recovery_validation_90.positions.csv)
contain two trials. The `field_priority` rows have identical results
for both policies. The game logs matched byte
for byte and all 154,901 checksums agreed. None of these maps needed
the delay. That makes this a check for side effects. The evidence for
the delay itself comes from 277.

| Seat one | At 90 minutes or earlier end | At 150 minutes or earlier end |
| --- | ---: | ---: |
| First plantings / exact previews | 104 / 103 | 179 / 178 |
| Plots per site | 7.04 | 6.48 |
| At most three plots | 0 | 0 |
| Share of completed farms staffed | 88.4% | 79.9% |

On 305 Classic predicted seven plots at (56,47) at 4,509,728 ms.
The first planting 798 ms later produced six in both games. The
preview describes available space when choosing a site. It cannot
reserve tiles through construction.

### A three-plot site after an evacuation

The [other seat on 307](CLASSIC_ATTACK_TIMING.md#changing-the-other-seat)
offers a second test with a shortage of good sites. We kept seat
one on `745f0526b8` and started all three games from Prehistoric.
In the [comparison](results/classic_recovery_granary.positions.csv) read
the `enemy_*` columns for seat two. The control uses `2a8b35ede9`,
`raid_only` adds the raid delay and `candidate` uses `5645fad958`
with both the delay and the new Granary policy. The last two games
matched on all 10,544 checksums and 67,459 existing game and AI
events after excluding the roster and save messages.

At 126:30, workers staffed 25 of 55 finished fields. At 126:48.761
the economy manager requested another Granary. That request requires
zero **safe** vacancies. The [farm search](../../data/ai/classic_lua/resource.lua)
skips land near an enemy or a recent attack. The site decision, made
7.182 seconds later, counts all unstaffed fields and checks the
food budget. Classic chose (37,46) and planted three plots at
126:56.741. At 127:00 it still had 55 finished fields, with 22
staffed, and three unfinished ones. That was the only planting
with three plots or fewer in 15 sites.

We saved at 127:00.161 with those three foundations unfinished.
Both players' script memories, all 1,614 remaining checksums and
the later order rosters matched after reloading.

### Why the town planted three fields

At 126:55.943 on 307 the town had 3,706 food. The immediate orders
cost 520. A batch of 15 citizens would cost 600, and the town was
reserving 3,168 toward Dark. Classic needed 3,768 food to wait. It
was short by 62 even though it could pay the current orders and
the advance with 18 to spare.

We [tested removing the minimum batch](results/classic_recovery_demand.positions.csv).
On 239 and 277 only seat one changed, starting from `745f0526b8`
against `09e9c10871`. On 307 we changed seat two starting from
`5645fad958` against `745f0526b8`. We reran all three from Prehistoric.
On 239 and 277 all 10,544 checksums per game stayed the same. On
307 the trial waited one minute, then selected (72,40) and planted
four plots. The [control](#a-three-plot-site-after-an-evacuation)
planted three at (37,46).

The new site was under attack almost immediately. Starting 1.995
seconds after planting, four opposing hits dealt 1 HP each at
(70,42), (70,40), (74,40) and (70,38). Four different units took
those hits. A farm loss followed each one within a second, the
last 20.748 seconds after planting. A citizen who had been building
died at (71,38) during that attack. At 128:30 the trial had 55
finished fields and no unfinished ones. At 133:19.781 it planted
four plots again at (72,40). We counted that site once.

| Seat two on 307 at 150 minutes | Keep the batch | Current orders only |
| --- | ---: | ---: |
| Initial plots at 15 sites | 85 | 86 |
| Food gathered | 32,613 | 34,261 |
| Resources gathered | 91,182 | 94,811 |
| Land workers left | 237 | 237 |
| Citizen combat deaths | 128 | 161 |
| Buildings lost | 47 | 85 |
| Military units lost | 255 | 218 |
| Military strength left | 40,786 | 61,030 |
| Military exchange | −365 | +1,920 |
| Net production advantage | −51,304 | −59,036 |

The town stayed in Bronze in both games. The extra plot and higher
food income came with 33 more citizen deaths, 38 more buildings
lost and a worse production balance. Keep the reserve for the
next batch of workers.

### Reading the Granary decision

Starting with `6dc263659a`, the [field report](CLASSIC_LOCAL_DUEL.md#check-granary-placement-and-staffing)
can explain a small planting even if circumstances changed between
the last sample and the order. With fewer than eight unstaffed,
finished plots, `empty_at_order` gives the count. Otherwise `budget`
gives all five numbers used to make the decision. The eight small
site orders on 239 needed 4,818 food each. The largest stock at
any of those decisions was 4,097. The three deferrals on 277
recorded enough food to wait.

We checked the logging against the same games without it. The
[first run on 307](CLASSIC_RECOVERY_TESTS.md#explain-the-decision-on-a-cramped-site)
differed at 73:00.224. There was no 1 HP hit from Bowman 33555132
on the Bronze wall at (70,50), victim 16777980. The first differing
checksum was at 73:00.566. This was over 53 minutes before the
cramped site decision.

In four new pairs through minute 74 all eight starts matched
the control on 5,211 checksums each. The ten state captures and
50,000 random draws agreed. All 16 loads from just before the hit
matched the 88 remaining checksums and 435 combat hits per game,
including the hit on the wall.

We kept the first result and repeated the full 150 minutes with
the same configuration. This time the entire run agreed with the
control. Across 239, 277 and that repeat of 307, all 31,632 checksums,
the economy samples and 230,384 existing game and AI events matched.
We excluded save messages and the new placement details from the
event comparison. The first discrepancy remains unresolved.

## Planting under fire

We counted opposing hits on the eight farm positions around each
new Granary in the [16 games with the new raid timing](CLASSIC_ATTACK_TIMING.md#what-changed-on-the-16-maps).
Both seats count here. Across 339 sites with at least 30 seconds
of follow-up and 2,203 initial plots, 16 sites on eight maps showed
signs of losing new fields in those 30 seconds.

We matched 1 HP hits on [58 distinct victims](results/classic_recovery_first_hits.csv)
with a farm loss reported by the same owner within one second.
Three sites had as many matches as initial plots. Treat this as
an estimate. The [matching procedure](CLASSIC_RECOVERY_TESTS.md#check-how-soon-enemies-hit-new-fields)
checks location, owner and time but the loss report gives only
the class and count.

From Copper onward we tried rejecting a potential site if an armed
enemy was within six tiles of its center when Classic searched.
The [query](../../crates/ee_sim/src/ai/units_bind.rs) uses the player's
current vision. Both seats on these maps had full vision.
The [first three games](results/classic_recovery_exposure.positions.csv)
used seat one and ran to 95 minutes. On 297 and 305 the check
never ruled out a site. All 6,685 checksums per game matched.
The same five and four early losses respectively still appeared.

On 298 Classic rejected (64,71) at seven different times and
selected it 21.546 seconds later. By minute 95 the eight early
matches across two sites had fallen to zero. Farm losses fell
from 32 to 22 and citizen combat deaths from 121 to 116.
Both games had the same 617 observations of workers on completed
farms. Neither town had any military strength left at that sample.

The [follow-up games](results/classic_recovery_exposure_late.positions.csv)
change the seat in the `player` column. Positive exchanges favor
that player. On 306 the rule never triggered in 120 minutes.
All 8,439 checksums agreed. Eight fields appeared to be lost
across three early attacks. On 310 all 8,790 checksums through
minute 125 also matched. Six early losses remained at two sites.

On 309 seat two turned down an eight-plot site at (58,64). It
chose a five-plot alternative at (84,71) 3.064 seconds later and
returned to (58,64) almost five minutes later. By minute 75 the
town had lost zero farms against eight and 12 citizens against
13. It had one more worker, gathered 729 fewer resources and
had 40,407 military strength against 46,296.

On 298 the game matched the short trial for all 6,685 checksums
through minute 95. The benefit did not last. By the final shared
sample at 138:30 the town had lost 119 farms against 114. It had
17 likely early losses against 13. Food gathered fell from 22,557
to 21,984, total resources from 60,709 to 57,953 and workers left
from 31 to one. Citizen combat deaths rose from 335 to 356.
The trial lost at 138:39.551. The control reached the time limit
with five land workers and no military strength.

We left the six-tile check out of the default. It missed the early
losses on four of the six selected maps. On the other two it saved
some fields at first, but neither town gathered more food and one
lost the game. These were selected cases of farms under attack.
They tell us little about a typical map.

## Where retreat and Temple spending helped

These comparisons use a separate baseline for each set of maps. Each
pair stops at the last half-minute sample reached by both sides. For
the combined trial on 239 that was 134:30. All other pairs in this
table reached 150 minutes.

| Seat one | Retreat, base | Retreat | Temple, base | Temple | Combined, base | Combined |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Reached Bronze | 0 | 0 | 1 | 1 | 2 | 2 |
| Resources gathered | 255,693 | 283,554 | 335,891 | 340,352 | 412,094 | 436,534 |
| Land workers left | 48 | 166 | 289 | 438 | 383 | 628 |
| Citizen combat deaths | 971 | 943 | 1,061 | 1,042 | 1,429 | 1,160 |
| Within 12 tiles of town | 344 | 332 | 355 | 473 | 512 | 352 |
| Military units lost | 489 | 543 | 633 | 619 | 733 | 697 |
| Buildings lost | 395 | 388 | 463 | 445 | 549 | 448 |
| Military exchange | +11,470 | +11,890 | +14,315 | +15,470 | +22,045 | +16,525 |
| Net production advantage | −240,177 | −211,702 | −337,252 | −322,527 | −410,541 | −373,078 |

- **Retreat** (`rear_drop`) improved survival on 266 and 274.
  On 267 it lost another 19 workers in combat but kept 49 working
  at the end, up from zero.
- **Temple** (`temple_budget`) saved 67 workers on 267 and cost 48
  on 274. It had no effect on 277. On 266 the town lost the same
  number of workers and another 25 buildings. A second version
  (`temple_batch`) restricted spending only when pending orders exceeded
  two per producer. Both versions gave identical event logs on 266,
  267 and 274.
- **Combined** (`stronghold`) used Retreat, Temple and Keep savings.
  Combat deaths fell by 156 on 266, 101 on 274 and 53 on 277.
  On 239 the new retreat destination took effect against four raiders
  at 72:37. The town never reached Bronze and was defeated at 134:34.
  The baseline survived to the time limit. The combined rule also
  lost another 40 citizens on the playtest map.

A further trial (`clear_drop`) changed course only against more than
four raiders. It screened out unreachable destinations, recent danger
zones and drop sites with a visible armed enemy within ten tiles.
Income increased by 12,017 and the military exchange improved by 1,640.
Yet combat deaths rose on every map, by 55 on 239, 28 on 267 and 68
on 277. These checks can find a clear destination but cannot establish
whether a group of workers will survive the trip. Keep the existing
retreat rule.

## Spending the reserve for immediate defense

The militia ordered 18 workers to evacuate at 64:45.399 on the
playtest map. It saw 38 raiders and had 29 available soldiers. A
recruitment trial (`guard_now`) let the town draw on epoch savings
for 12 seconds after a large home evacuation. An idle producer
could train one armed land unit, starting with a Horseman at
64:45.740. Distant mine raids and the Stone opening kept their
existing budgets.

The second version (`guard_ready`) required the raiders to outnumber
both the available soldiers and the four-soldier covering party. It
checked the current balance because earlier orders in the same update
could already have spent some of the starting stock. We matched the
reserve decisions to the unit types and command receipts. By minute
110 the original version had 28 accepted and one refused. Adding
the Temple rule (`guard_gold`) gave 33 accepted and three refused.
The live check preserved the accepted orders and removed the refusals
in both cases. Each version had identical game checksums to its
counterpart throughout the 110 minutes.

| Playtest defender | Base | Immediate defense | With Temple budget |
| --- | ---: | ---: | ---: |
| Land workers at 95:00 | 70 | 187 | 158 |
| Military units at 95:00 | 6 | 25 | 3 |
| Land workers at 110:00 | 39 | 159 | 202 |
| Military units at 110:00 | 7 | 3 | 13 |
| Military strength left | 3,402 | 0 | 99,825 |
| Opposing strength left | 777,453 | 1,112,028 | 1,441,966 |
| Citizen combat deaths | 280 | 154 | 122 |
| Military units lost | 116 | 127 | 122 |
| Buildings lost | 77 | 30 | 60 |
| Resources gathered | 49,046 | 52,428 | 57,334 |
| Military exchange | +2,705 | +2,000 | +1,250 |
| Net production advantage | −43,330 | −26,120 | −21,591 |

All three defenders were still in Copper at minute 110. The opponent
reached the Middle Ages at 107:17 against Immediate defense and 107:43
with the Temple budget. All four recruitment trials were run from
Prehistoric twice, through 95 and 110 minutes. Each pair agreed on
all 6,685 checksums through minute 95 and on the two early samples.
The epoch timestamps in the CSV include later advances.

### Pressure on three other maps

The broad rule saved 87 citizens across maps 239, 267 and 277. It
also lost another 99 military units, missed Bronze on 239 and turned
a timeout on 267 into a loss. The live check and stricter trigger kept
all 31 training orders they attempted on those maps. Neither version
was a reliable defense across the three maps.

| Seat one | Stricter, base | Stricter | With Temple, base | With Temple |
| --- | ---: | ---: | ---: | ---: |
| Defeats | 0 | 1 | 0 | 1 |
| Reached Bronze | 2 | 2 | 2 | 1 |
| Resources gathered | 221,412 | 231,515 | 220,912 | 207,693 |
| Citizen combat deaths | 763 | 768 | 744 | 790 |
| Within 12 tiles of town | 259 | 275 | 238 | 434 |
| Military units lost | 380 | 396 | 380 | 435 |
| Fishing boats lost | 14 | 26 | 20 | 97 |
| Buildings lost | 361 | 269 | 354 | 352 |
| Military exchange | +14,715 | +12,650 | +13,825 | +12,260 |
| Net production advantage | −288,622 | −278,456 | −311,887 | −315,587 |

On 277 the stricter rule killed 110 enemy citizens, up from 32, and
saved ten citizens and 29 buildings. Reaching the Dark Age took an
extra 128 seconds. On 267 the town fell at 132:39. The control had
zero land workers and two buildings at minute 150, so surviving to
the time limit there was a poor result too.

On 239 the stricter rule left all checksums unchanged. But the
combination with the Temple budget (`ready_gold`) blocked a Priest at
72:37.880 following a mining interruption. Four raiders were present,
too few to trigger emergency spending. The town trained a citizen
and had 222 gold left compared with 97 in the stricter trial. The town lost the game at
146:00.

### Link the two decisions

The next version (`guard_active`) required a current emergency before
changing Temple spending. On 239 all checksums matched the baseline.
On 267 the training orders and outcome matched the stricter rule with
the Temple budget. Five attackers drove off five workers at 81:38,
while one soldier was available. A Prophet requested less than a
second later would have used 200 gold. The town trained a Spearman
for 30 iron and 30 food. The stricter rule alone had led to an outright
loss. With the linked alarm 332 citizens died in combat, up from 253 in the
control. Both games ended with zero land workers.

On the playtest map this rule spent 300 food, 345 wood, 515 gold and
60 iron on 14 emergency recruits. At 95 minutes the town still had
191 workers, ten military units and 109 buildings. At 110 it had 212
workers, five military units and 105 buildings. Citizen combat deaths
fell from 280 to 125, but the town remained in Copper.

### Waiting until Bronze

The next defense trial (`guard_bronze`) kept the stricter alarm, restored
ordinary Temple spending and left the Bronze reserve untouched.
It played 239 and 277 against `09e9c10871` and two more maps, 286
and 293, against `12ce4966ac`. All eight games reached 150 minutes.
The checksums on 239 matched. All three other towns lost fewer citizens in combat.

| Seat one | Base | From Bronze |
| --- | ---: | ---: |
| Reached Bronze / Dark Age | 4 / 2 | 4 / 1 |
| Resources gathered | 278,106 | 291,226 |
| Land workers left | 511 | 527 |
| Citizen combat deaths | 947 | 882 |
| Within 12 tiles of town | 471 | 434 |
| Military units lost | 608 | 621 |
| Buildings lost | 402 | 349 |
| Military exchange | +14,365 | +9,820 |
| Net production advantage | −393,437 | −374,444 |

On 286 the extra ten recruits left 29 workers and 41 buildings,
up from two and 30. Seat one had no military strength in either game at
the end. On 293 the town spent 2,580 food, 1,340 wood, 2,900 gold
and 600 iron on **56 emergency recruits**. These sums use the stock
before and after each accepted command. The Dark Age required 1,650
gold. The control reached it at 146:04. The trial stayed in Bronze
and lost 24 fewer citizens in combat, but ended with 13 fewer workers.

Two details stood out on 293. The engine puts some siege weapons
in the soldier category. Two Catapults and two Rams qualified as
defenders. Also, even one or two workers fleeing a large force
could prompt the town to draw on savings repeatedly.

### Limit how often the town can draw on savings

`guard_wave` waited until Bronze. It let idle producers use savings
for 12 seconds only if more than four workers were retreating at home,
more than four raiders were attacking and those raiders outnumbered
the available soldiers. Four is the maximum size of the covering party.
After each window the town had to wait 90 seconds before opening
another. Only mobile, armed land soldiers qualified. The filter
excludes the siege and artillery lines, healers and converters. This
and the following trials include `field_priority`.

On the same four maps the town bought 44 recruits. All 44 training
receipts matched the requested class, quantity and stock change.
There were no Granary deferrals. This time 286 ended at 145:59.
Its paired totals stop at 145:30. That changes the control totals
from the previous table.

| Seat one | Base | Limited recruitment |
| --- | ---: | ---: |
| Defeats | 0 | 1 |
| Reached Bronze / Dark Age | 4 / 2 | 4 / 1 |
| Resources gathered | 277,900 | 287,239 |
| Land workers left | 512 | 497 |
| Citizen combat deaths | 943 | 928 |
| Within 12 tiles of town | 467 | 449 |
| Military units lost | 608 | 610 |
| Buildings lost | 375 | 358 |
| Military exchange | +12,475 | +11,025 |
| Net production advantage | −387,172 | −369,417 |

- On 239 no purchases used the reserve and all checksums matched.
- On 277 seven raiders drove off 63 workers at 104:26. No available
  soldier was close enough. The first four orders arrived 627 ms
  later. The army ended with 91,853 strength compared with 5,000
  in the original and zero with the Granary delay alone. Citizen
  combat deaths were 80, compared with 90 and 67 respectively.
- On 286 the control survived with two workers and no army. The
  trial lost outright after ten emergency recruits.
- On 293 Classic spent 1,370 gold on 24 emergency recruits and again
  missed the Dark Age. It lost one fewer citizen in battle but ended
  with 20 fewer workers and 19 fewer buildings.

On 277 the save fell between the sixth and seventh emergency orders.
The reload at 6,270,116 ms reproduced both script memories and all
3,193 subsequent checksums through 9,000,131 ms. All 10,544 checksums
from the beginning also matched the run with stock tracing enabled.

The siege response shares the filter for mobile soldiers. Repeating
[all 72 attacks](CLASSIC_PLAYTEST_TRIALS.md#scripted-attacks) with
`field_priority` and `guard_wave` gave identical results on all
22,860 checksums. Both destroyed 224 of 234 Catapults and cleared
65 attacks. Every reported measure matched the earlier
[`protect_melee` results](results/classic_siege_escort.csv). These scripted
Bronze starts check the target filter. The emergency reserve is part
of the Prehistoric opening and needs separate games.

### Starting in Copper

`copper_wave` opened the same 12-second window in Copper too. It
retained the stricter Temple budget from `guard_active` while that
window was open in Copper. In the playtest seat, 34 accepted orders
used 780 food, 520 wood, 690 gold and 480 iron. The checkpoint at
3,888,577 ms fell between the first Horseman and the first Bowman.
For both `guard_active` and `copper_wave`, reloading reproduced both
script memories and the last 3,173 checksums through 6,600,146 ms.

The town still had 189 workers at minute 95 and 186 at minute 110,
with ten military units and 109 buildings. Citizen combat deaths
fell from 280 to 151. But the town remained in Copper. The opposing
army had 2,720,592 strength against just 6,903. A healthy worker
count alone gave a misleading picture of that defense.

On 239 the checksums matched. On 267 the AI bought 17 recruits
and lost at 146:32. Through 146:30 it gathered another 3,502 resources
but lost 24 more buildings and 12 more military units. In each game
253 citizens died in battle. Deaths within 12 tiles of town rose
from 54 to 113.

### Spending only in Copper

`copper_cover` limited the exception to Copper and to orders at the
point of training. Evaluating possible counters to siege used the
ordinary budget. That distinction matters because Classic compares
several candidates before it picks a unit. A budget check is not a
purchase.

The checksums matched `copper_wave` throughout the playtest map and
on 267. On the playtest map the save at 3,888,577 ms again reproduced
all 3,173 remaining checksums. We also tried the rule on 266 and 274.
All three pairs started in Prehistoric against `09e9c10871` and compared
the defender in seat one. Neither side of any pair reached Bronze.

| Seat one on 266, 267 and 274 | Base | Copper only |
| --- | ---: | ---: |
| Defeats | 0 | 1 |
| Resources gathered | 255,693 | 239,852 |
| Land workers left | 48 | 73 |
| Citizen combat deaths | 971 | 1,006 |
| Within 12 tiles of town | 344 | 519 |
| Military units lost | 489 | 492 |
| Fishing boats lost | 68 | 105 |
| Buildings lost | 395 | 430 |
| Military strength left | 38,288 | 4,014 |
| Military exchange | +11,470 | +9,925 |
| Net production advantage | −233,848 | −264,458 |

Classic paid for 28 emergency recruits on 266, 17 on 267 and 18 on
274. Every request had a matching training receipt. On 266 the rule
saved ten citizens in combat and cost 8,612 income. On 274 it cost
45 extra citizen deaths and 10,731 income. Keep the existing
training budget.
