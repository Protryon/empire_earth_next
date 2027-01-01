# Keeping artillery with a fortified attack

## Decision

In `ca627430f9` an army that asked for siege equipment remembers the
request during a home alarm. If the player researched an upgrade, the
army checks the trainable successor before deciding to march. This
happens before purchasing renews the order for the turn. Only strategy
can pay for the guns. The original factory, progress, era and home
defense rules still apply. Losing a producer can release the army.
A raid against an open target still has no such requirement.

## What went wrong

Start with [the 32-map release](CLASSIC_RELEASE_BATTERIES.md) at
`a2c3e6b0c6` on 61701–61732 and its predecessor `3098eb7f38` on
61001–61032, excluding interrupted map 61010. Use both candidate
seats through the last common sample. Count the first `army.pair`
per order. This line means a formation actually waited for a pair.

| Sample | Waited | Went home | Stalled | Pending | Left with zero | One | At least two |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 617xx | 75 | 31 | 3 | 1 | 3 | 9 | 28 |
| 610xx | 83 | 33 | 9 | 2 | 5 | 3 | 31 |

The eight zero-gun columns lost 54 and 74 troops respectively to
towers in the first ten minutes. Logging the slot, unit tree and
availability immediately before release reproduced all eight starts,
including 73,525 matching tick records and 110,260 matching command
and sample records. Seven orders checked obsolete Catapults with
Trebuchets available. At 124:35 on 61706, the home alarm cleared.
The request still listed Trebuchets, but payment was paused and the
release check missed it. The earlier diagnostic that failed to format
an optional field was discarded.

[Waits](results/classic_pace_gun_release_waits.csv) ·
[Observer checks](results/classic_pace_gun_release_observers.csv) ·
[Order and factory detail](results/classic_pace_gun_release_tickets.csv)

## Replay the failures

Apply the two changes to each original candidate, leaving the opponent
unchanged. Replay all eight zero cases and five selected one-gun seats
on 61710, 61717, 61718, 61720 and 61730. Use the first affected order
on each seat, including only the first such order on 61730. Stop at
the earlier ending or minute 145 on 617xx and 147 on 610xx. These
cases test the mechanism. They cannot estimate the change in win rate.

* Five of eight zero cases now left with two and one with a single gun.
  On 61706 the original army went home, then another army marched with
  two at minute 137. On 61005 order 40 already changed before the
  original order 50, so we cannot match the attacks.
* All five one-gun cases left with two. The median extra wait among
  the eleven comparable departures was 2.31 minutes. Four took over
  ten extra minutes. On 61031 a 31-unit column grew to 77 and still
  had only one gun after 15.3 extra minutes. Check the ability to
  fund a second weapon while saving for the next age.
* On 61026 the column grew from 59 to 70. In ten minutes deaths fell
  from 51 to 23, tower kills from 43 to seven and raw exchange rose
  from −800 to +2,800. On 61720 the later column lost 56 of 61,
  including 39 to towers. The previous column lost three of 33.
  A pair alone does not secure a breach.

[Replay checks](results/classic_pace_gun_release_proof.csv) ·
[First affected orders](results/classic_pace_gun_release_first.csv) ·
[Events](results/classic_pace_gun_release_orders.csv) ·
[All orders](results/classic_pace_gun_release_marches.csv) ·
[Column outcomes](results/classic_pace_gun_release_hits.csv)

## Did delaying the attack pay off?

Follow the whole game from the first different command or sample.
Include cancellations and fights elsewhere. Compare matched samples
with the earlier policy on each seat. Changes in losses and troops are
totals. Exchange is enemy military losses less our own at unit prices.
The adjusted total uses each side's deposits during the window.

| Minutes | Seats | Army | Own citizens killed | Enemy citizens killed | Enemy buildings lost | Raw total | Raw mean | Raw median | Better / worse | Adjusted total |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 5 | 13 | +141 | 0 | −151 | −8 | +3,285 | +253 | +280 | 10 / 3 | +35 |
| 10 | 13 | +116 | −9 | −122 | −16 | +12,835 | +987 | +1,150 | 8 / 5 | +8,641 |
| 20 | 12 | +188 | −25 | +59 | +23 | +12,380 | +1,032 | +1,145 | 8 / 4 | +11,513 |

On the same twelve seats at ten and twenty minutes the change in
enemy citizen kills went from −105 to +59. The median stayed at −4
and seven seats still killed fewer workers. The army advantage was
more consistent, with nine of twelve fielding more troops at twenty
minutes. The change in metal deposits totaled −3,313 by then, and
deposits less stockpile growth rose by 4,251. Treat the slower first
strike and metal as costs to investigate.

[Whole-game windows](results/classic_pace_gun_release_towns.csv)
use milliseconds. The `alarm` column is the first difference here.
The value 300 in `minutes` marks the end of shared coverage, which
varies by seat. Use `ms` for the actual end sample. In the column
table, use `full` to exclude partial observations. Losses there follow
the departing units through upgrades. A later column can reuse troops.

## Campaign check

Freeze `ca627430f9` against `3fd1a96ab8` on fresh 62201–62224.
Run the mirror and both seat changes on each map, starting in
Prehistoric with ordinary Classic permissions on Low and High.
Include unchanged games. Give each map equal weight, report signs,
means and medians and show outcomes at 150, 210 and 300 minutes.
Check the first changed order for alarms or upgrades. Compare the
first ten minutes after departure and twenty after the first different
command. Track both armies, citizen losses, buildings, spending, metal
and raw and economy-adjusted exchange.

## Check after correcting the short-run harness

The [pilot runner issue](CLASSIC_GAME_8_FOOD.md#short-run-harness-correction)
applied to the 617xx short replays. Repeat the three observer runs and
all eight order trials with the candidate's own shared modules.
All eleven [checks](results/classic_pace_gun_release_retest.csv)
matched through the end. This includes 79,932 state checks and
118,637 commands and samples in the eight order trials. The earlier
610xx reference already used the same supporting files as its opponent.
The tables above stand.

The same review caught a difference at 136:10 on 61708 seat one in
two separate reserve pilots. With the matching raid code both
[reserve reruns](results/classic_pace_gun_release_reserves.csv)
matched the unmodified policy through minute 141. Count that seat
as unchanged in both. Neither pilot changed the default.
