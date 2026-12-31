# A crew stuck on one tree

On 59308 P1, Classic issued 2,071 successful gather orders to tree
105 at (42,83). Its 500 wood never decreased in any of those readings.
The orders came from 163 different workers. The first was at 18:04,
the last at 103:02. Adding a trace to inspect workers and resources
preserved all 10,676 commands and samples from both players through
minute 105. This was distinct from the
[blocked exit](CLASSIC_BLOCKED_HIRES.md) problem. Workers got to
the tree, then repeatedly came back idle.

## What changes

An idle worker receives a woodcutting order. If the next employment
scan finds that worker idle on the same tile, right beside the tree,
check for progress. The order must have been accepted at the preceding
scan, with no intervening job, hit during the trip, or exit clearing
assignment. The tree must have exactly the recorded wood left and no
active gatherers.

Remember that tree and amount for the crew. Prefer another reachable
tree that passes the existing travel checks. Continue to allow the old
tree if there is no alternative and drop the preference once the amount
changes. Inspection alone cannot create or consume this evidence. Old
saves missing the order time or amount wait for a new observation.
Look for `cutters.stall` in a playtest. The regression cases are in
[`cutter_exit_tests.lua`](../../tools/classic_ai/cutter_exit_tests.lua).

## Six selected starts

The search for workers with repeated jobs in the blocked exit panel
turned up this case. Replay from Prehistoric, keeping the opposing
script at `973d991d80`. Compare `d07deaa3c7` with just the tree
change on top. The first 948 commands and samples agree on 59308 P1.
At 30:51.905 worker 16777460 is back idle at (41,84). The first
changed order sends **another worker**, 16777474, to tree 106.
Sharing the evidence is important. Redirecting just one worker would
leave a broken destination at the head of the list for the others.

| 59308 P1 | Previous | Redirect |
| --- | ---: | ---: |
| Orders to that tree by 105 | 2,071 | 13 |
| All gather orders by 105 | 3,032 | 1,005 |
| Workers with 20+ assignments before a first delivery | 22 | 0 |
| Of those, still without any delivery at 105 | 16 | 0 |
| Deliveries by 105 | 2,096 | 5,008 |
| Wood credited by 105 | 4,500 | 21,117 |
| All resources credited by 105 | 35,057 | 81,043 |
| Army at 104:30 | 1 | 33 |
| Bronze | Never | 71:52 |
| Land workers at 130:30 | 2 | 131 |
| Army at 130:30 | 0 | 36 |
| Civilian combat deaths at 130:30 | 277 | 57 |
| Deposits used at 130:30 | 31,878 | 81,835 |
| Result | Lost at 130:54 | Lost at 181:56 |

The early cost was real. In the first five minutes, wood credited
between snapshots rose from 105 to 255 with six more civilian deaths.
At twenty minutes the comparison was 330 to 1,515 wood and four fewer
deaths. At the common late reading, 10,492 wood had gone into stock
on the new side. Used deposits exclude the positive stock increase
separately for each resource. Even after this charge the improvement
was large.

59301 P1, both seats on 59307, 59316 P2 and 59322 P1 had identical
commands and samples through 105. Some of those also had high repeat
counts. This detector is intentionally specific. High counts alone
cannot tell us whether the site is unproductive.

These six starts were selected during diagnosis. Only one changed.
The longer match is the extension of that one case using the initial
rule, with all 7,826 commands and samples reproduced through 105 by the
final rule. They are evidence of recovery and limits, not an estimate
of win rate. The changes in the released script also include the
[updated Copper guard](CLASSIC_COPPER_GUARD.md).

* [Orders and deliveries](results/classic_pace_stranded_tree_orders.csv)
  include the precise cutoff in `stop`. Columns with the
  `credited_` prefix come from individual deposits. Bare resource
  names use the last common snapshot, usually thirty seconds earlier.
* [First intervention windows](results/classic_pace_stranded_tree_windows.csv)
  measure from the last common snapshot before the order. Event
  counts use the exact order time.
* [Long match and common endpoint](results/classic_pace_stranded_tree_end.csv)

## Check with the new guard in place

On the same 59308 seat, compare `99241b1768` with `2b8e411853`
against the original fixed opponent. The guard alone reproduced all
10,676 commands and samples. After the redirect, the new guard
ordered a defender at 64:44.208. The combined run therefore differs
from the isolated fix. It also cut orders to the tree from 2,071 to
13 and cleared all 22 high retry counts. By 105, wood credits went
from 4,500 to **23,988**, total credits from 35,057 to **80,302**.
The army stood at 10 instead of one at the common sample. This
repeats the recovery on the shipping build on one known map.

[Orders and deposits](results/classic_pace_live_tree_orders.csv) ·
[First intervention](results/classic_pace_live_tree_windows.csv)
