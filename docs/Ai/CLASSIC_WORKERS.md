# Classic workers, outposts and the route home

The [paired positions](results/classic_worker_trials.csv) and
[worker orders](results/classic_mine_orders.csv) cover short Classic versus Classic
experiments on four selected maps. The [reproduction notes](CLASSIC_WORKER_TESTS.md)
explain how to replay them and read a playtest log.

## Where the core ends

In `80fcb09bd5` the economy's claim starts at 25 tiles and can grow by
five at a time to 45. From Copper onward, militia calls for a worker
more than 24 tiles from town can reach soldiers within 12 tiles.
Nearer workers can call soldiers within 30. A land patrol that would
head far away can instead protect an occupied local drop site.
These rules use different boundaries. A claim can include a mine
on the other side of an exposed crossing.

The working distinction for the experiments is how the citizen can
reach the site and return.

- **Core.** A continuous line of protection connects the workplace
  to town even when the attacking army leaves. Fill shortages here
  first. Extend that protection with towers and, later, barriers
  defending the approaches.
- **Outpost.** A tower may protect the crew at the other end of an
  exposed walk. Soldiers gathering there for an attack provide temporary
  cover. After a raid, check the approach and local support again
  before spending more workers on it. A replacement can work elsewhere.
- **Payback.** Count resources credited while the assignment lasts,
  travel and idle time, worker losses, construction and repair costs.
  An isolated patch can still be productive. A long-lived outpost
  building tells us little about what its crews brought home.

The repair trials sampled a coarse land route from town at intervals
of at most four tiles on each axis. A core site had built tower coverage
at every sample including both ends. The separate trip estimate started
at the actual worker. Mobile cover meant two or more armed land soldiers
within eight tiles on connected land. Buildings at the far end and
troops in passing do not establish permanent control of the intervening
ground. This first estimate cannot tell whether walls close a chokepoint
or predict the exact path a crowded citizen will walk.

That distinction still guides the experiments. The current AI
uses local tests for patrols, towers and dispatch. It keeps no
permanent map of the core. The [long games](CLASSIC_TERRITORY_VALIDATION.md#why-the-extra-repair-rule-stays-experimental)
show why we left the continuous road test out of repair orders.

## What the player saw

In the second human playtest, 208 land citizens belonging to the AI
were killed by the other player. In the worst 30 seconds, ending at
92:40.592, **30 of 31** were moving when killed. The worst minute cost
40, including 39 moving. In the first playtest all 21 killed in the
worst 30 seconds were moving. These totals describe the AI seats.
A moving worker may be leaving a raid, returning to work or approaching
a construction site.

In game two the AI sent 21 distinct workers on 23 individual repairs
within 30 seconds after the target took damage. For six deaths such a
repair was the last recorded individual action before first contact.
This playtest predates the [group receipts](CLASSIC_WORKER_TESTS.md#reading-a-playtest)
in `584845b47a`. It cannot tell us whether a subsequent group move
redirected the worker.

### Did the army send the whole town into combat?

Classic has an explicit last resort. After its attack phase begins,
`check_raids` in `army.lua` can send every citizen outside a
building toward an enemy building. Unarmed citizens get a forced
move. It requires fewer than nine buildings with the default
`bonzai_attack_level` (row 120 of `dbcpbehavior.csv`). The count
excludes existing walls and farms but includes queued buildings
other than walls. A scenario can change the threshold.

Look for `classic_lua army.retaliate` on the AI seat. There were
no such orders in either playtest, the 16 uninterrupted controls
on 328 through 343 or the 70 branches testing the three main
policies, their combination and the two sets of three patrol checks.
The last resort did not account for the moving casualties here.
Militia calls, evacuations and individual jobs are separate decisions.

### Which orders preceded the losses?

We replayed the four short control games with individual victim IDs
and recorded the accepted membership of each group. These are
selected fights against Classic. Seed 1627443 recreates the playtest
setup with an AI in the human seat. The original playtest cannot
identify the last group move for each victim.

| [Replays](results/classic_withdrawals.csv) | Killed in combat | Moving when killed | Last order a militia retreat | Last order a danger zone recall | Last order an attack |
| --- | ---: | ---: | ---: | ---: | ---: |
| 305 | 39 | 26 | 23 | 0 | 0 |
| 320 | 112 | 73 | 64 | 2 | 0 |
| 325 | 100 | 69 | 61 | 5 | 0 |
| 1627443 | 63 | 42 | 39 | 1 | 1 |
| Total | 314 | 210 | 187 | 8 | 1 |

The last three columns refer only to workers moving at death.
**195 of 210** had a confirmed withdrawal as their last accepted
order. The other 15 had 11 repairs, one attack, one gathering job,
one move without a known purpose and one unknown order.

Timing changes the interpretation. Of those 195 final withdrawals,
171 came at or after the worker's first recorded hit in the fight.
Across all 314 casualties, the last order **before** the first hit
was a withdrawal for 131, a repair for 121 and an attack for 13.
These counts answer different questions. The receipts show where
the player sent the worker. They cannot show whether staying put
would have saved them.

For comparison, the combined strategy on 333 had 195 land combat
deaths. Of 176 moving at death, 172 had a militia retreat as their
last order. Of those, 141 were in orders for at least 20 workers.
This longer game covers a different time interval.

Seven other workers on 333 had an enemy recorded against them but
were removed at coordinates (−10000,−10000) after a garrison order.
For example, worker 16777365 took its last hit at 4,307,093 ms,
deposited eight wood at 5,410,670 ms and left the map in the same
tick. The [garrison code](../../crates/ee_sim/src/units/unit/cu_cargo/mod.rs)
removes a worker from the map before recording its loss. An old
attacker can survive in that record. We count all off-map removals
separately. They still cost a replacement. A missing town distance
alone does not indicate a garrison.

### Were workers sent through the raiders?

On the four short controls, **180 of 187** moving workers with
a final militia retreat were already close to a raider when that
order went out. We checked the [worker and raider positions](results/classic_withdrawal_routes.csv)
at the time of the decision. We drew a circle around each raider
using its attack range plus one tile, with a minimum radius of two
tiles. We checked the worker's tile first, then the destination,
then the straight line between them.

| Militia orders in the four controls | Already close | Only destination close | Crossed a circle with both ends clear | Clear | Reversed direction |
| --- | ---: | ---: | ---: | ---: | ---: |
| All 13,427 worker assignments | 4,646 | 67 | 907 | 7,807 | 1,281 |
| Last order before the first recorded hit, 120 victims | 92 | 0 | 11 | 17 | 13 |
| Last order for 187 victims moving at death | 180 | 0 | 1 | 6 | 21 |
| Of those 187, order preceded the first hit | 12 | 0 | 1 | 5 | 1 |

Each withdrawal can move many workers. The 338 group orders include
7,128 repeat assignments within eight seconds. The last column
overlaps the others and uses the [earlier definition of a reversal](CLASSIC_RETREATS.md#when-classic-sent-the-same-workers-back).
Of the 21 final reversals, 13 occurred on 320 and six on 1627443.
On the separate longer test on 333, 169 of 172 moving victims
with a final militia retreat were already close to a raider. Thirteen
of those 172 orders reversed direction.

The earlier order matters. Of the **11 possible crossings before
contact** on 320 and 325, eight workers received a later militia
withdrawal and two died fighting. On 320 worker 16777416 was
gathering at (46,63) when a group of 51 was sent to (41,79).
Five raiders stood between rows 66 and 69. The worker took its
first hit 4.2 seconds later, received the same destination again
and died at (45,64) less than two seconds later.

The remaining worker on 325 got the order **52 seconds** before
the first hit. The probe sees only the raiders that triggered the
militia decision. It cannot reconstruct the actual walk, advancing
enemies, congestion or the effect of staying put. In both
[evacuation trials](CLASSIC_TERRITORY.md#withdrawing-large-groups)
the sum of the four worst minutes increased.

## When a seventh miner is sent

The engine reports a worker's current gather goal. A worker on the way
to a mineral deposit can have an accepted gather order while reporting
a move with no target. Classic knows the order in `mine_orders` but the
capacity check only counts gather goals and sends made in the current
update. At 62:22.730 on the playtest map, one gatherer and five workers
still walking already accounted for six places on gold patch 205.
Another five were sent to the same patch.

The estimate below adds moving citizens with an outstanding mineral
order once, after rebalancing. It measures assignments, including
workers who might never arrive. It does not measure simultaneous use
of a patch. Each map starts in Prehistoric and branches near Copper.

| Map | Mineral orders | Sent above six | Highest reserved count | Evacuation within 3 s | No matching delivery |
| --- | ---: | ---: | ---: | ---: | ---: |
| 305 | 223 | 43 | 15 | 0 | 155 |
| 320 | 194 | 45 | 14 | 2 | 155 |
| 325 | 295 | 61 | 16 | 77 | 214 |
| 1627443 | 302 | 44 | 16 | 27 | 194 |
| Total | 1,014 | 193 | 16 | 106 | 718 |

Of the 155 orders whose estimated trip came within eight tiles of a
visible armed enemy, 148 had no matching delivery and 126 ended with
an evacuation. An enemy near the starting point counts too. One trip
returned no route. The log matches a worker's credited loads of the
same mineral until another order, death or cutoff. A load can already
be in hand and a later delivery can fall outside this window. Existing
jobs from before the checkpoint have no new dispatch in this table.
These are observations of assignments, not a profit estimate.

### Did the next crew make a delivery?

The [individual patches](results/classic_mine_sites.csv) group orders by
resource ID, distance from town, defenders, interrupted work and
threats on the assigned worker's route. Here a return is any new
order to a patch in the 90 seconds after a miner there fled or died.
It can be the same citizen or a replacement. All four instrumented
games matched the uninterrupted simulation after loading.

| Return trip | Orders | Fled | Fled in 3 s | Delivered | Credited | After first loads |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| No enemy seen on trip | 322 | 186 | 11 | 113 | 7,939 | 6,240 |
| Enemy seen on trip | 92 | 82 | 69 | 5 | 180 | 105 |

Visible danger along the worker's own trip was informative even
when the patch was near home. A long trip alone was a poor reason
to close a mine. At distances over 24 tiles there were 46 return
orders, 12 with deliveries totaling 1,219. Removing the first
load of each order left 1,035. One exposed stone patch on 325
accounted for 1,200 of the 1,219. Individual outposts vary widely.

Of all 1,014 mineral orders, two ended with a recorded death while
still on the assignment. Eight had a death notification within a
minute, including deaths after a retreat or another job. Only one
of those eight followed a return order. These counts associate a
death with the most recent mineral order. They do not establish
where the miner died or how much of the crew's travel was wasted.
The larger immediate cost in these four games was disrupted work.

### Did the cap send miners to their deaths?

In the two initial pilots, counting miners on the way eliminated all
87 estimated orders above six. The number of land workers lost rose
from 111 to 217. Early reporting used a control from before the
shoreline fix on 305. That older control lost 47 instead of 39.
The table uses the corrected control throughout.

| Post-load observation on 305 and 1627443 | Control | Count arrivals |
| --- | ---: | ---: |
| Accepted mineral orders | 525 | 532 |
| Killed by the opponent | 102 | 209 |
| Latest identified job before first hit was mining | 4 | 4 |
| Latest identified order before first hit was to flee | 41 | 108 |
| Moving at death with a retreat as the last recorded job | 63 | 146 |
| Credited income from all sources | 57,478 | 47,131 |

The instrumentation matched the uninstrumented replay checksums for
both versions on both maps. The first redirected worker on each map
survived to take another job. A separate diagnostic returned to ordinary
counts immediately after the first changed assignment cycle. That alone
changed final losses from 39 to 132 on 305 and from 72 to 87 on 1627443.
The order change shifted later fights. The extra deaths are concentrated
around withdrawals. An order to flee can also be a response to danger
that was already present.

## Can the town rebuild while it is still under attack?

On 320 and 325 we reserved idle training slots for confirmed citizen
losses when age savings had prevented hiring for a minute. Through
minute 90, 320 lost 107 workers instead of 81 and 325 lost 32 instead
of 58. Requiring a persistent shortage of six changed those results to
96 and 39. The two maps respond differently even though their combined
totals look similar. Refilling only the former patch of a confirmed
casualty with a nearby idle worker made no change to any of four traces.

Holding recent evacuees back from new work while they were in a danger
zone saved 12 land workers on the playtest map, but on 325 losses rose
from 100 to 269 and only nine land workers remained. Holding all idle
citizens there increased deaths on both maps. Both versions were rejected.

## Repairing the same building under fire

Classic sends an idle citizen to each damaged building below 80% health,
including unfinished construction. It considers the nearest worker on
connected land. On 325 this included a Copper wall more than 42 tiles
from town. Between minutes 80 and 100, 21 different workers received a
repair order for segment 16778146 within 30 seconds of a hit on that
segment. For 11 deaths that job was the last individual order before
contact. On 305 the gate at (63,57) received 18 such orders involving
17 workers. It was 32 tiles from town.

The four-map sums run from the checkpoint to 100 minutes, or 104 on
305. The towns still in play at the cutoff may collapse later. Counts
of gathering orders include fishing boats.

| Policy | Land losses | Killed within 12 | Boats lost | Military losses | Buildings lost | Land left | Gathering | Income |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Control | 323 | 116 | 30 | 262 | 126 | 537 | 475 | 99,609 |
| Outnumbered outside the core | 199 | 75 | 73 | 346 | 226 | 646 | 535 | 122,130 |
| Outnumbered and walk over 12 tiles | 252 | 87 | 65 | 305 | 180 | 639 | 483 | 115,152 |
| Previous repairer lost | 252 | 63 | 75 | 251 | 154 | 594 | 227 | 106,333 |

In the first variant, the extra building losses included 58 farms, ten
settlements and ten gates. The last notification on 320 fell outside the
sample, so one loss could not be classified. Refusing an unsupported
repair saved some workers at the price of more rebuilding. In the last
variant the 227 gathering orders at the cutoff and 24 additional land
losses on the playtest map were concerns.

Limiting extra help at distant walls to workers within eight tiles
cut losses from 100 to 32 on 325 and raised them from 39 to 124 on 305.
Skipping construction of distant walls without a nearby tower also
hurt 305. A wall can buy useful time even far from town. None of these
short comparisons establishes a general rule for abandoning a site.

The [later investigation](CLASSIC_OUTPOST_REPAIRS.md) follows
the victims back to individual wall sections on two more maps.
It separates repeated repairs under fire from the rush to finish
a new wall before anyone has hit it.
