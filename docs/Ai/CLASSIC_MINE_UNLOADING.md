# Getting the production bonus at a working mine

## Test on new maps set on 1 January 2027

Compare `2e69259b1a`, including `a51040a26a`, against `22944dd305`.
Keep the same PGO executable, unit data, starting settings and
civilization lists for each comparison. Play seeds 64101–64124
from Prehistoric, using Low and High in pairs, one mirror of the
older policy and one game changing each seat separately. Keep
unchanged games, check traces for drift and report errors.

The first question is whether the miners deliver more metal.
Through minute 90, count loads after the first delivery of each
assignment, metal credited on those loads and the bonus above
the carried amount. Count fully staffed mines with no such bonus.
Include the whole player's iron and gold separately, totals after
growth in stocks, time to Copper and Bronze and failure to advance.
Compare seats against their own mirror through shared time.
Look for changes to food, citizen losses and the army as well.

For strength, record wins, losses and games still open at minutes
150, 210 and 300. Score wins +1, losses −1 and the rest zero.
Average the two seats within each map before reporting the mean,
median, signs and the effect of excluding any one map.
Keep these games separate from the selected mine replays below.

### Cost and sight

The standard comparison uses the normal Classic permissions. It
pays for buildings, research and recruits at the regular rates.
Classic can also receive extra enemy reports and fill missing
garrison places. Those two optional permissions were on in
[game eight](CLASSIC_GAME_8.md#conditions). The reports can change
where a settlement is safe. Filling places can speed up a Town
Center upgrade.

Repeat the same 24 seeds and both policies with ordinary sight
and real citizens required in garrisons for **both** seats, as in
the [paid promotion test](CLASSIC_MINE_CREWS.md). Set this
comparison before running the second panel. Score these maps
separately. A seat here and its counterpart above share a map
and starting civilization. Do not double the map count.

## Why a full crew could miss its bonus

Follow each miner's gather orders and actual deliveries through
minute 90 in 167 archived Classic seats. Keep a patch if at least
five workers were reported assigned in 20 consecutive observations
with gaps of at most 75 seconds, and it had at least 20 repeat
deliveries. A delivery can contain metal carried from the previous
job. Exclude the first load after a change of assignment from the
repeat count. The [delivery reader](../../tools/classic_ai/mine_deliveries.py)
also counts all observed loads separately.

Of **1,021** qualifying patch histories, 20 received no bonus
on any repeat load. These came from 20 different seats. Six of
501 iron histories and 14 of 520 gold histories had the problem.
The selection is deliberately narrow. An occasional bonus can
hide a long walk, and repeated orders can leave too few repeat
deliveries to qualify.

### Space at the mine

On 62503, seat one, the regular search could not fit a settlement
at the iron mine at (69,32). It made 438 unsuccessful calls through
minute 74, including 309 with six miners assigned. The instrumented
replay matched all 5,211 recorded state checks through that time.
A footprint at (72,31) fit when we dropped the extra margin.
Classic ordered the settlement at 24:33, requested the Town
Center upgrade at 28:06 and ordered a tower at 55:04.

`a51040a26a` tries this last search from Stone onward when the
normal options fail at a worked metal mine. Keep the ordinary
price and builder checks. Require at least five gatherers, no
nearby store, a legal footprint, access from home, clearance
for woodcutters and a safe mine and destination. Prefer the
nearest center. Break ties toward home, then by coordinates.
Respect the existing search budget.

Replay the 20 selected seats with this change alone. Four iron
orders changed. Sixteen traces matched until the cutoff. The
clean version reproduced the four changed runs. Two proposals
went through the building queue, 256 and 45 seconds before the
accepted order. Start measuring at the first changed command,
so those waits precede the comparison.

### Spacing for gold

A more common problem was a store close enough to prevent new
construction and too far away to serve the gold crew well.
`2e69259b1a` extends the [iron spacing rule](CLASSIC_IRON_STORAGE.md)
to a full gold crew from Stone onward, within the mining radius
of home. Leave a store within three tiles plus its half-width
alone. To displace the usual spacing requirement, the proposed
settlement must fit against the deposit. Keep the normal safety,
production and affordability checks.

Test this change alone in the 14 selected gold seats. Ten changed
and four remained identical. Across both comparisons all 14
changed seats placed a paid settlement, requested promotion and
received a bonus on repeat deliveries at the affected patch.

## How much metal got home

Measure deliveries from the first differing command until the
indicated cutoff. The last observation is minute 93 except for
62503, which ends at 87. The whole-town columns include first
loads and deliveries from every patch. Use each seat's own
original policy and opponent. These are selected replays.

| Trial and time | Repeat loads | Repeat metal | Of which bonus after | All town gold | All town iron |
| --- | ---: | ---: | ---: | ---: | ---: |
| Space, four crews, first 20 min | 154 → 139 | 2,310 → 2,621 | 536 | 8,846 → 8,797 | 9,455 → 10,047 |
| Space, to cutoff | 413 → 442 | 6,195 → 8,378 | 1,748 | 29,100 → 27,610 | 30,494 → 31,293 |
| Gold, ten crews, first 20 min | 209 → 267 | 3,135 → 5,051 | 1,046 | 23,495 → 25,236 | 23,977 → 22,888 |
| Gold, to cutoff | 699 → 866 | 10,485 → 16,432 | 3,442 | 63,365 → 67,322 | 66,954 → 61,231 |

At cutoff, median repeat metal rose by 635 at the four iron
patches and 621 at the ten gold patches. All 14 rose. The first
20 minutes show two different effects. The iron crews delivered
fewer repeat loads. Promotions more than made up the difference.
Gold crews increased both trips and bonus. Issuing a new job
can also move a load out of the repeat count. Including first
loads, credited metal rose from 6,510 to 9,012 on the four iron
patches and from 12,810 to 19,202 on the ten gold patches by cutoff.

**The rest of the town is a separate question.** All town metal
rose by 543 and 652 in the respective 20-minute windows. At cutoff
it fell by 691 across the four iron cases and by 1,766 across
the ten gold cases. Per town the mean and median changes at cutoff
were −173 and −191 for the iron test, −177 and +159 for the gold
test. In the gold test Bronze arrived later in seven towns and
earlier in three, a median delay of 47 seconds.

* On 62503 the two other gold patches lost 525 and 475 credited
  metal attributed to miners. At (79,55) there were 29 citizen
  deaths within five tiles, up from one. Copper arrived nearly
  19 minutes later. The empty gold crew also released savings
  for a string of recruits at a single barracks.
* On 62310, seat two, gold patch 268 lost 852. Samples with five
  or more assigned fell from 74 of 78 to 45 of 80. Citizen deaths
  within five tiles rose from zero to 18. Nearby deaths include
  workers on other jobs. Overlapping areas can share deaths.
* On 62406, both runs bought a settlement at the same instant.
  The old target was gold at (54,35), the new target gold at
  (37,52). An accepted order can redirect wood and a builder.
  Similarly, 62503 redirected an order from stone and 62303
  redirected one from gold.

Keep both storage changes for the direct gain. Check competing
construction, the ability to defend the other crews and the
cost of prepaying soldiers. These data support the local fix.
They leave overall strength to the new-map tests.

## Reading the tables

The screen counts repeat **loads** that earned a bonus in
`bonus`. The load and neighboring-mine tables use `bonus` for
the extra **metal** above cargo. In the load table `paid` is
credited repeat metal, `plain` the corresponding carried metal
and `credited` includes first loads. Count a mine in the
neighbor table whenever it was worked in the interval. Its
`workers` column sums the assigned counts over `samples`.
The `minutes` value 300 selects the shared cutoff in these
short replays. Times in the files are simulation milliseconds.
The checks include any settlement bought at the first difference.
A matching building ID in different games can refer to different
locations. The promotion request is an order. The credited loads
show the bonus actually received.

[Qualifying mines](results/classic_pace_ore_screen.csv) ·
[Matched prefixes](results/classic_pace_ore_checks.csv) ·
[Construction evidence](results/classic_pace_ore_requests.csv) ·
[Mine deliveries](results/classic_pace_ore_loads.csv) ·
[Other crews](results/classic_pace_ore_neighbors.csv) ·
[Army and economy](results/classic_pace_ore_towns.csv)

[Failed placement searches](results/classic_pace_ore_sites.csv) ·
[Observer check](results/classic_pace_ore_observer.csv) ·
[Release code against the placement pilot](results/classic_pace_ore_repeat.csv)

## Both changes together on the same starts

Apply `a51040a26a` and then `2e69259b1a` to each of the
20 archived seats. The [checks](results/classic_pace_stores_trace.csv)
identify the reference and local replay revisions. Four seats
matched throughout. Follow the **original** mine even when the
first changed order concerned a different deposit.

Through minute 90 the original mines gained repeat deliveries
in 16 seats and tied in four. Median gain was 468.5 metal.
The bonus reached 14 of these mines. The two others improved
through extra trips. Across all mines in these towns, the number
meeting both staffing and load requirements without getting
a bonus fell from 20 of 134 to 7 of 127.

| Credited metal after each first load | Previous | Both changes | Difference |
| --- | ---: | ---: | ---: |
| Six selected iron deposits | 8,805 | 11,107 | +2,302 |
| Fourteen selected gold deposits | 11,805 | 17,256 | +5,451 |
| All remaining deposits | 248,138 | 237,409 | −10,729 |
| All deposits | 268,748 | 265,772 | −2,976 |

Nine towns gained, seven lost and four tied. Median change
was zero. The total number of repeat loads earning a bonus rose
by 674, but there were 378 fewer repeat loads overall. For these
counts `paid` and `all_repeat` are quantities of metal. The
`bonus` and `all_bonus` columns count repeat loads with a bonus.
[Deliveries through minute 90](results/classic_pace_stores_delivery.csv)

The [other crews](results/classic_pace_stores_neighbors.csv)
explain why checking just the new store misses part of the
story. Use the interval from the first change to minute 93
for this table. The 24 other sites losing over 250 credited
repeat metal account for 14,512 less in total. Only ten also
had an increase in nearby citizen deaths. Some losses involved
access to a whole deposit.

* On 62409 P1, iron at (73,38) first appeared in the reference
  reports at 61½ minutes and delivered 1,178 in repeat loads.
  On 62510 P2 the equivalent figures at (91,63) were 58 minutes
  and 892. Neither was reported in the changed game, and the
  iron reports listed no omissions. The opening dog had the
  same survey orders on each side and died at 30.1 and 36.3
  minutes respectively. A report requires discovery and access.
* On 62210 P1 the gold at (65,52) was reported as enemy held
  62 times, up from 12. It went from 52 samples with five or more
  assignments to none. There was one citizen death within five
  tiles on each side.

Among the 16 changed seats at minute 93, seven had more workers
and nine fewer. The median difference was −2.5 workers and
−2.5 army. Median changes were −2 civilian combat deaths, +885
in military exchange and −477 resources used. All 16 reached
Bronze on both sides, with a median delay of 11 seconds. These
are repeat observations on selected maps. The independent games
measure the overall effect.
[Matched army and economy](results/classic_pace_stores_towns.csv)
