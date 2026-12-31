# Complete a waiting attack with local reserves

When Red issued a town attack in a replay of [game eight](CLASSIC_GAME_8.md),
it had 29 of the 30 troops it needed, including two Catapults. It
also had enough local fighters to lend one and still keep 20 near
town. The original order stalled and was cancelled.

## Rule in 1a739fec0e

Strategy can finish a waiting land attack between Bronze and
Industrial on the usual review of the reserve. The army needs its
normal minimum and two siege weapons in the field. Take only enough
fighters from the pool to march at full strength. A fighter must
be armed, available, outside a building, within 20 tiles of town,
at half health or better, and free of a current attack order.
Neither group may be fighting. Leave the usual guard of one tenth
of population capacity, bounded between four and twelve, in healthy
local fighters excluding siege. Double the guard if another full
column is out. Two such columns already out block the transfer.

A home alarm, a recent attack recorded by the army, visible armed
enemies within 12 tiles, or unresolved roster changes block the
transfer. The existing muster then settles the order before strategy
prices new recruits. No extra rolls, purchases or lowered departure
threshold. Look for `column.spare`, `army.release` and `army.march`
with the same group ID. The march can be recalled.

## Seven selected stalls

Use the [selection and control](CLASSIC_RECRUIT_EXPIRY.md#other-cancellations)
fixed for the recruitment study. In the first replay, unfillable
orders expired in three seats and play changed in two. The next
march came 24½ minutes earlier on 59632 and 208 seconds later on
59608. Seat one still won 59608, 115 seconds earlier. See the
[checks](results/classic_pace_complete_expiry_checks.csv),
[orders](results/classic_pace_complete_expiry_stages.csv) and
[paired outcomes](results/classic_pace_complete_expiry_values.csv).
The original games ran longer. Compare only through the common time.

Hold that fix in both branches. Use `6ac293e400` on `2b8e411853`
against the same `5303cb261f` opponent. Compare an exploratory transfer
at planning time (`stock1549`, `10e0370bbc`) and the release rule just
before muster (`stock1555`, `b3a2d43961`). The release applies the
same change to `b3e1a46c8b`. Each departure counts once even if
the roster needs multiple log lines. End at minute 136 or the
earlier finish. These are selected failures.

| Seven seats | Previous | At planning | Before muster |
| --- | ---: | ---: | ---: |
| Stalled orders | 13 | 5 | 5 |
| Town attack departures | 13 | 24 | 27 |
| Next march earlier in changed seats | — | 6/6 | 6/6 |
| Median time saved | — | 8m 18s | 8m 19s |

[Paired checks](results/classic_pace_complete_pairs.csv) put the
first change at or after a transfer in every affected game. One
game was unchanged. Mean time saved was 12m 23s. The next march
may use a different order in the control. In the release pilot
all 17 [completed groups](results/classic_pace_complete_march.csv)
marched within 31 seconds. They added 1–17 fighters, left 12–34
near home and set off with 19–30 troops each. All reported roster
counts matched the number of distinct unit IDs.

Of 38 siege weapons in those groups, 36 hit a target in the first
five minutes and nine were lost. Of 476 marching members, 172 died.
In the 16 full ten-minute windows, 33 of 35 siege weapons hit and
23 were lost. The groups took down 26 towers, 24 of them by siege,
and lost 306 of 446 members. [Contact records](results/classic_pace_complete_contact.csv)
follow members through upgrades, recall and reassignment. A unit
can appear in more than one window. Use the full game for totals.

## Cost of getting out sooner

Measure both branches from the **first transfer** in each of the
six affected seats. The table sums the [whole armies and economies](results/classic_pace_complete_army.csv).
Use the last common samples around the interval for income and
standing forces, event time for casualties. Exchange is enemy
military cost destroyed less own military cost lost. Adjusted exchange
also accounts for relative production during the interval.

| Totals, previous → before muster | +10 min | +30 min | Common end |
| --- | ---: | ---: | ---: |
| Own worker deaths | 10 → 4 | 27 → 20 | 54 → 60 |
| Enemy worker deaths | 48 → 98 | 239 → 364 | 440 → 595 |
| Troops alive | 420 → 371 | 437 → 459 | 580 → 480 |
| Workers alive | 1,053 → 1,073 | 1,009 → 1,041 | 950 → 979 |
| Gold and iron delivered | 22,524 → 22,714 | 71,495 → 72,643 | 116,854 → 118,711 |
| Military exchange | +1,590 → +1,380 | +9,080 → +8,735 | +23,865 → +21,000 |
| Adjusted exchange | +7,291 → +10,438 | +27,369 → +32,468 | +43,494 → +51,133 |

At 30 minutes the mean and median changes in exchange were −58
and +305. Adjusted changes were +850 and +1,044 and improved in
five of six. Deposits increased 5,944 with 5,442 less growth in
stored wood. By the common end, adjusted exchange gained 1,273
on average and lost 358 at the median. The army was smaller by
17 on average and nine at the median. On 59617 the enemy lost
124 extra workers, accounting for most of the end difference.
On 59631 we lost 26 extra workers, including 20 additional cutters.
Only 59608 finished in both branches. It remained a win, 434
seconds earlier. [Means, medians and tails](results/classic_pace_complete_summary.csv)
use 300 as the code for the common end.

### Should strategy wait for four siege weapons?

Require four only for the transfer (`8a0e494ff9`, `stock1602`).
Start with the six affected games above. One already had five
and played identically. In the other five, the next attack was
later in every case by a median 445 seconds. Across the six, stalls
rose from two to nine and departures fell from 26 to 16. Two
transfers occurred, both with five weapons. At ten minutes the
stricter rule had 51 more soldiers across five games. By the end
it had 115 more, but enemy worker deaths fell by 145 and own
metal deliveries by 1,481. Keep two as the minimum. Test how to
fund more siege while the infantry forms.

[Four-weapon checks](results/classic_pace_complete_four_pairs.csv)
and [paired outcomes](results/classic_pace_complete_four_army.csv)
use the two-weapon rule as control. The [order](results/classic_pace_complete_four_march.csv)
and [contact](results/classic_pace_complete_four_contact.csv) files
use the no-transfer control for roster reconstruction.

## A departure can turn into home defense

In the game-eight replay all three seats use Classic, including
Blue. The [control](results/classic_pace_complete_map_proof.csv)
matched the previous replay through all 9,492 checks. In the
[trial](results/classic_pace_complete_recall.csv), Red's alert
cleared at 97:02.324 and the 30 marched at 97:03.350. A fresh
hit at 97:19.766 recalled all 30. They returned at 97:20.792.
Their first outgoing damage came 51 seconds after departure.
The [later losses](results/classic_pace_complete_map_party.csv)
include defense after disbandment. They do not measure an assault on Blue.
At minute 112½ Red had nine more land workers, but at 135 it had
27 fewer. See [orders](results/classic_pace_complete_map_moves.csv),
[samples](results/classic_pace_complete_map_trio.csv),
[accounts](results/classic_pace_complete_map_accounts.csv) and
[losses by opponent](results/classic_pace_complete_map_deaths.csv).

## Independent comparison

The reason to adopt the rule is that the AI can finish an existing
attack at the requested marching strength while retaining a real
guard. The selected games cannot establish a win rate. On 31 December
2026 the fresh run started with `1a739fec0e` against `b3e1a46c8b`,
seeds 60701–60724, 12 Low and 12 High, random civilizations and a
Prehistoric start. Use the same paid PGO simulator and ordinary
permissions as the [release comparison](CLASSIC_RELEASE_CLAIMS.md).
Run a prior mirror and replace each side in turn, up to minute 300.
Keep both seats together when comparing results, retain unfinished
games, report unused opportunities and separate any simulator errors.
Track actual departures and home losses alongside map results, metal,
raw and production-adjusted exchange, and income after storage.

See [buying more siege during assembly](CLASSIC_ESCORT_PURCHASES.md) for the follow-up.
