# One worker, one construction site per decision

At 190,791 ms on 3001, Classic paid for a settlement and told the
same worker to repair a different settlement in the same update.
On 3006 the only free worker was committed to two different repairs
at 4,120,174 ms. The second order replaced the first before the
worker could move.

[Dispatch](../../data/ai/classic_lua/dispatch.lua) now records the
first accepted construction, repair, wall or garrison job per worker
on this update. [Builder selection](../../data/ai/classic_lua/build.lua)
and [garrison selection](../../data/ai/classic_lua/purchasing.lua)
skip a busy worker and consider the next candidate. The purchasing
step checks the group again before sending it. No extra resources
are reserved. A worker can finish the same foundation, and a refused
order leaves everyone free. The record expires at the next update.

If the engine accepts only part of a group, it reports a count. For
this step hold the whole proposed group, since the accepted workers
could be any subset. Do not remove all their gathering assignments
or top up the garrison with a grant on the assumption they all went.
The next update can see who actually left. The [crew checks](../../tools/classic_ai/crew_orders_tests.lua)
cover a rejected order, a second site, a replacement worker and
expiry. The [promotion test](../../tools/classic_ai/pilots/recovery/capitol_dispatch_tests.lua)
also exercises an incomplete Town Center group.

## Why choose the worker before issuing the order?

Take the [eight busiest maps](CLASSIC_WOOD_EXITS.md#three-hours-on-the-eight-busiest-maps)
before the woodcutter correction. In the first pass the
[52 conflicting selections](results/classic_crew_veto_sites.csv)
included 3 workers sent to another repair after construction, 8
to a garrison after construction, 14 to a second repair and 27
to a garrison after repair. The first pass blocked the conflicting
command at the end. That can also turn away the rest of a valid crew.
The second pass [selected free workers](results/classic_crew_select_sites.csv)
at the start. No conflicting assignments survived either change.
The second comparison ended earlier on 2965, leaving 51 conflicts on
its matched control clock.

| Eight games per rule | Wins / losses / unfinished | Mean net change | Median | Mean / median adjusted exchange |
|---|---|---:|---:|---:|
| Original | 1 / 0 / 7 | — | — | — |
| [Reject conflicting commands](results/classic_crew_veto.csv) | 2 / 0 / 6 | −4,167 | −2,405 | −1,448 / +1,927 |
| [Choose free workers](results/classic_crew_select.csv) | 1 / 0 / 7 | +1,776 | +11,140 | +1,041 / −155 |

The largest setback in both versions was 2947, down 101,959 and
100,925 respectively. Do not discard that map. The shorter orders
and the final game scores are different evidence.

## With the woodcutter fix

Compare the previous default at `6afb56a23e` with the new worker
selection at three hours. The [eight busy maps](results/classic_crew_tight.csv)
had [31 conflicts](results/classic_crew_tight_sites.csv) and the
[other eight](results/classic_crew_other.csv) had [22](results/classic_crew_other_sites.csv).
All 53 disappeared. No crew was declined by the final check. There
were still 55 selections for compatible work such as helping to
finish the same foundation.

| Per-game change across the 16 | Mean | Median |
|---|---:|---:|
| Net resource advantage | −970 | −1,680 |
| Raw military exchange | −178 | +2,368 |
| Exchange adjusted for deposits | −357 | −251 |
| Our / enemy land citizen combat deaths | −9.2 / +13.0 | −3 / +16 |
| Workers / soldiers remaining | +2.1 / +14.9 | +1.5 / +13.5 |

Both policies won four. The new policy lost 3006 where the control
ran to time. The first conflict on that seed came at 68:40. By minute
60 both runs already had one soldier to the opponent's 42 and had
lost 25 citizens to eight. The control finished with no army and 25
workers versus 256 soldiers and 165 workers. On 3001 and 3004 wins
became time limits, and on 3000 and 3005 time limits became wins.

For the [combined effect on the first eight](results/classic_crew_combined.csv),
compare against `aa064895e9`, before either change. It gained 10,731
on average and 15,361 at the median. The woodcutter check made no
change on the other eight. Across both sets the combined net gain was
3,636 on average and 13,484 at the median. Removing the best result
changes the mean to −148. These games establish that worker orders
are consistent. They leave the win rate uncertain.

### How much of the gain was usable?

The combined result includes 5,811 more deposits per game, of which
3,580 were wood. Ending wood rose from 12,712 to 16,622. The tested
seat's [purchase records](results/classic_crew_combined_payments.csv)
show 23,603 wood spent before and 23,144 after, down 459. Wood spent
on soldiers fell 202 and wood for construction fell 327. Gold
deposits rose 142 and iron fell 221. Use the same spending periods in
each pair through its common cutoff. The final spending report can
trail the stock sample by up to 32 seconds.

Give neither player credit for wood added to stock above the opening
balance, capped at their actual wood deposits. After that adjustment
the mean net gain is 558 and the median is 5,906. Excluding all wood
gives +1,093 and +5,329. Excluding stock growth in all five resources
gives −2,092 and −2,722. The order fix has a direct benefit but these
games provide little evidence of better economic performance.

### Later games

On [eight further maps](results/classic_crew_fresh.csv) compare the
same combined changes against `aa064895e9`. The
[stock comparison](CLASSIC_STOCKPILES.md) covers all 24 and reports the
new maps separately. The smaller sample overstated the economic benefit.

We also [replayed all nine timeouts](results/classic_crew_longer.csv) on
3000–3007 through four hours, verifying all 113,850 original checks.
The placement-only version finished with five wins and two losses,
the crew version with four wins and one loss. On 3006 both lost,
at minutes 198 and 150 respectively. On 3002 a loss became a
timeout and on 3007 a win became a timeout. The net change after
discounting wood stock was −4,427 on average and −8,263 at the median.

## Replay

Use the [same simulator, opponent, seats and resources](CLASSIC_WOOD_EXITS.md#replay)
as for the wood checks. For the first two passes apply
[crewshare](../../tools/classic_ai/pilots/campaign/crewshare.patch)
or [choosecrew](../../tools/classic_ai/pilots/campaign/choosecrew.patch)
alone to `7a4ffa8308` on the tested seat.

For the next two sets use the placement fix as `openland`. For
`bothland` use `90e26c72a6` with the earlier partial garrison
condition (`if crew and sent ~= #ids then return end`). The label
`bothlow` on 2965 uses identical code. Only the Low start matches
that control. The release corrects partial receipts for both types
of building. With the complete release use `paidcrew`. The final
release reproduced the earlier runs on 2958, 2960 and 2965 at all
33,563 recorded checks.

Use the paired panel and [site audit](../../tools/classic_ai/pilots/recovery/site_orders.py)
from the [placement report](CLASSIC_WOOD_EXITS.md#replay). Count
different accepted jobs with the same seat, worker ID and simulation
time, using the selection roster and the command receipt. Each pair
ends at its earlier common sample, so a change in game length can
change the control count.
