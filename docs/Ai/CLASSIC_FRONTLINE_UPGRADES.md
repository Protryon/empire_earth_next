# Upgrade the troops already in the field

A barracks was still training spearmen while dozens of them were due
for an upgrade. There were two distinct delays. In a town with one
barracks the AI had already paid for the upgrade, behind every waiting
recruit. With two it could wait for an idle building for the whole
battle. The cause shows up in the [town that lost its barracks](CLASSIC_WOODLINE.md#keep-the-collapses-in-the-report).

## Where the delay occurs

Read the 64 trial seats from the [replacement](CLASSIC_FIELD_REPLACEMENTS.md)
and [woodcutting](CLASSIC_WOODLINE.md#sixteen-fresh-maps) comparisons
through minute 170. Include a missing payment only if there are ten
minutes of follow-up. Of 61 Bronze arrivals, every town paid for
phalanxes. The median time to payment was 15 seconds, with two waits
of at least two minutes. Of 49 Middle arrivals, 45 paid for pikemen.
The median among payments was 41 seconds, ten took at least two
minutes and the longest took 1,411 seconds. See [the 110 observations](results/classic_pace_conversion_delays.csv).
A payment can also wait on resources, prerequisites or the decision to save.

## One bill per order

* `24d019e5e7` keeps the active trainee and moves a frontline
  conversion ahead of a uniform waiting list for that same unit.
  Check affordability before any refund. Count actual removals, pay
  the ordinary research price and restore that many recruits, even if
  research fails. The `line.front` report shows the number still owed.
  A restored trainee is a second command for the same purchase.
* `8b98ac7243` prefers an idle building. If all barracks are busy,
  let the least busy one upgrade at least four fielded phalanxes to
  pikemen. Mixed queues keep their original order. The existing
  budget and admission checks still apply. Both changes use the
  standard land opening that hires for jobs.

## Replaying known queues

Keep the archived opponent, civilization and original player seat.
For maps 651xx use `63dbeaaafa` through minute 100 for a single
producer and 143 for busy buildings. For 652xx use `a4178e9b7b`
through 127 and 139 respectively. Replay from Prehistoric with the
same PGO executable and trace settings as the woodcutting comparison.
Check simulation samples and orders through the first difference.
Use `army.swap` to see when an upgraded member first appeared in a
group. That is an observation of a unit, not an exact research clock.
A blank is unobserved.

In the single-producer trial, five of ten selections changed. Nine
waiting recruits moved and all nine were restored. The five observed
upgrades came 61, 31, 75, 92 and 30 seconds sooner. The extra guard
against a retired or unavailable unit matched the prototype through
minute 100 on all three repeat checks.

In the busy-building trial, three of six selections changed.
65203 P1 reached Middle at 84:21 and took 605 seconds to order
pikemen. The shorter queue took the order after 51 seconds. A
pikeman appeared after 156 seconds instead of 649. Moving the
waiting trainee as well cut that to 125 seconds. On 65209 P2 the
earlier order saved 123 seconds to first observation. Neither
version reported a swap for 65212 P1 before the cutoff.

| Trial and window | Pairs | Army | Workers | Citizen deaths | Military deaths | Exchange | Adjusted exchange |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Single, 20 minutes | 5 | +35 | +14 | −2 | −91 | +3,095 | +2,005 |
| Single, end | 5 | +83 | +41 | −19 | −112 | −12,025 | −6,884 |
| Busy, 20 minutes | 2 | +23 | −14 | +1 | −19 | +1,025 | −339 |
| Busy, end | 3 | +29 | +4 | −5 | −25 | +3,400 | +4,282 |
| Combined, 20 minutes | 3 | −27 | 0 | 0 | +3 | −3,260 | −4,004 |
| Combined, end | 4 | +47 | +41 | −31 | −42 | +420 | +10,325 |

Each cell totals the paired changes from the first different order.
Exchange is the other side's military losses less ours. The adjustment
uses both sides' income after stock growth. In the single trial, our
final losses fell by 7,370 but the opponent lost 19,395 less. This
explains the worse exchange despite better survival. The combined
trial increased final headcount while total army strength fell by
432,263. Track both. These replays were selected for queue delays and
some seats recur. Do not pool the rows as independent games.

[Orders, timestamps and repeat checks](results/classic_pace_conversion_orders.csv) ·
[Each observed window](results/classic_pace_conversion_cases.csv) ·
[Means, medians and signs](results/classic_pace_conversion_metrics.csv).
The value 300 in the window column means the last common observation
at the replay limit. Three of the four combined replays first changed
at the pikeman payment. The fourth first changed at the earlier
phalanx conversion. Only count a 20-minute window when both players
were observed for that long.
