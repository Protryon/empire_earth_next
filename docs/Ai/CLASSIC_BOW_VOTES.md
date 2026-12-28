# When to increase the archer target

Classic already uses the [counter table](CLASSIC_COUNTER_SLOTS.md)
to fill attack slots. For the [standing army](CLASSIC_BOW_LINE.md),
count visible, armed enemy soldiers outside transports and buildings
within 40 tiles of town. If four or more list the available foot
archer's AI kind as their first counter and those votes cover at
least half the group, increase the bow quota for three minutes.
Each of four batches trades one more infantry place for an archer,
subject to income. This rule stops at Renaissance.

## Pilot

[Eight selected starts](results/classic_bow_votes.csv) changed
from one win, four losses and three timeouts to one win, three
losses and four timeouts. Two games were unchanged. Military
exchange improved in five and fell in one. Mean gain was 2,750,
median 3,005. With income adjustment and stored wood discounted
these gains were 4,867 and 1,186. Workers fell by 2.1 on average,
with median change zero.

The lead excluding wood rose 10,774 on average with median zero.
One game, 3920 seat two, gained 74,086. Without that game the mean
gain was 1,730 and mean military exchange was up 1,282. The
[twenty-minute windows](results/classic_bow_vote_windows.csv)
had 260 civilian deaths against 255. Military exchange improved
by 4,460 in total.

### Which troops actually changed?

Only one first changed payment bought an archer. The [first
twenty minutes after different training receipts](results/classic_bow_vote_receipts.csv)
show how the size of a role affects the entire budget. These are
totals for the six changed starts.

| Measure | Normal quota | Larger quota |
| --- | ---: | ---: |
| Archers paid | 100 | 110 |
| Phalanxes and Pikemen paid | 321 | 235 |
| Workers paid | 201 | 217 |
| Archers killed | 116 | 95 |
| Phalanxes and Pikemen killed | 298 | 254 |
| Enemy soldiers killed by archers | 64 | 113 |

On 3920 seat two, archer kills alone went from 11 to 60. Across the other
five changed starts archers killed 53 soldiers under each rule.
The lower spear casualty count also came with markedly fewer orders
for spears. Distinguish reduced exposure from better survival per
soldier. On 3927 seat two, for example, the town had 60 fewer
workers left despite gaining 4,565 in military exchange.

[Buying the existing quota sooner](results/classic_bow_vote_priority.csv)
was a separate test. In the first four starts the rule kept the
same ticks throughout. The normal alarm order can already try a
bow first, and a full role has no outstanding need.

## Does the benefit survive a full schedule?

Repeat the [32 starts](CLASSIC_BOW_LINE.md) on two different
purchasing rules. The first uses [the early gun reserve](CLASSIC_GUN_BUDGET.md)
from Bronze, the second uses no special gun reserve. All starts use
the same bow line. Each comparison changes 15 games. The maps
overlap, so do not add these up as independent games.

| At the last common sample | With early reserve | Without reserve |
| --- | ---: | ---: |
| Wins / losses / timeouts, normal | 10 / 11 / 11 | 12 / 11 / 9 |
| Wins / losses / timeouts, larger quota | 9 / 10 / 13 | 11 / 10 / 11 |
| Mean worker change | +2.3 | +5.5 |
| Mean army change | +0.6 | +2.7 |
| Mean civilian combat deaths change | −4.2 | −3.9 |
| Mean military exchange change | +272 | −132 |
| Mean income-adjusted exchange change less stored wood | +679 | +508 |
| Mean lead change excluding wood | +2,672 | +3,225 |
| Mean lead change excluding wood without the biggest gain | −160 | −73 |

All medians over 32 starts were zero. Among the 15 changes, median
military exchange fell 135 in both comparisons. The median lead
excluding wood fell 1,040 [with the early reserve](results/classic_bow_vote_early.csv)
and rose 473 [without](results/classic_bow_vote_alone.csv).
The earlier increase of 74,086 on 3920 seat two is in the latter
sample. It is no longer the largest. On 3921 seat two, workers
went from zero to 121 and the lead excluding wood rose 105,448.
On 3923 seat two, workers fell from 166 to 111 and the lead fell
63,551. The first different order on both starts was a Phalanx
that the new rule skipped.

### Twenty minutes of play

Use the [first changed order or tick](results/classic_bow_vote_alone_orders.csv)
to count fighting and [changed training receipts](results/classic_bow_vote_alone_paid.csv)
to count the actual units involved. Each pair below gives totals
for the normal quota followed by the larger quota.

| Across 15 affected starts | With early reserve | Without reserve |
| --- | ---: | ---: |
| Own civilian combat deaths | 460 and 338 | 416 and 386 |
| Enemy civilian combat deaths | 67 and 107 | 113 and 112 |
| Raw military exchange | −12,445 and −1,260 | −12,820 and −2,705 |
| Archers paid | 203 and 222 | 207 and 229 |
| Phalanxes and Pikemen paid | 610 and 501 | 653 and 499 |
| Workers paid | 296 and 247 | 248 and 255 |
| Archers lost | 217 and 184 | 231 and 200 |
| Enemy soldiers killed by archers | 142 and 210 | 132 and 187 |

With [the earlier reserve](results/classic_bow_vote_early_orders.csv)
12 of 15 towns lost fewer workers. Without it ten lost fewer.
In both comparisons 11 of 15 improved military exchange with a
median gain of 655. [The first 10 minutes](results/classic_bow_vote_early_paid.csv)
are less conclusive. The job of guarding the line still matters,
and buying fewer spears changes how many can die.

[Gun use with the early reserve](results/classic_bow_vote_early_use.csv)
and [without it](results/classic_bow_vote_alone_use.csv) include
all departures from the first changed order or tick. These two
panels test whether the effect depends on another purchase rule.

### Combining two changes on one map

On 3923 seat one the early reserve alone ended with zero workers
and adding the larger quota ended with 114. Use a different
comparison here. Replay the *combination* against the original
policy with neither rule at the first reserve decision. At one,
five and ten extra draws, [the lead excluding wood](results/classic_bow_vote_joint_rolls.csv)
changed by −8,577, −49,210 and −42,452. The combined rule lost
more citizens on all [three branches](results/classic_bow_vote_joint_use.csv).
These branches measure the risk of using both rules early. They
cannot isolate the effect of bows.

## Reproduce

For the two full panels start at `4140d84d2d`. Apply
[archvote](../../tools/classic_ai/pilots/campaign/archvote.patch)
alone for the second panel. For the first panel use
[metalarch](../../tools/classic_ai/pilots/campaign/metalarch.patch)
in both arms and then [voteline](../../tools/classic_ai/pilots/campaign/voteline.patch)
in the trial. For the combination use the first panel's trial
and the second panel's control. Follow the matching procedure in
[the gun study](CLASSIC_GUN_BUDGET.md), including the artillery
report and the standing purchase hook for the extra draws.

Use [the bow quota schedules](CLASSIC_BOW_LINE.md), labels
`bowquota` and `quotaswap`, as controls. Read seats from the
score files. Apply [bowvotes](../../tools/classic_ai/pilots/campaign/bowvotes.patch)
or [bowcall](../../tools/classic_ai/pilots/campaign/bowcall.patch)
separately. Give the runs directory, output CSV and paired scores
to [bow_windows](../../tools/classic_ai/pilots/recovery/bow_windows.py)
and [defense_reach](../../tools/classic_ai/pilots/recovery/defense_reach.py).

## With the shipped gun reserve

Use the [reserve from the Middle Ages](CLASSIC_GUN_BUDGET.md)
in both arms. Apply [the extra bow rule](../../tools/classic_ai/pilots/campaign/midvote.patch)
to `704fb2105e`. Both panels start in Prehistoric and run to
victory or 210 minutes. The [twelve old starts](results/classic_bow_vote_gun.csv)
were selected because the reserve itself had changed their
trajectories. The [sixteen fresh starts](results/classic_bow_vote_fresh.csv)
use both seats of 3928 through 3935 against `4140d84d2d`.
Use high resources for seeds with remainders zero and three
modulo four, low otherwise. Each game uses one seed and one
seat. The two seats of a seed share a map.

| At the last common sample | Selected 12 | Fresh 16 |
| --- | ---: | ---: |
| Games with different orders | 5 | 4 |
| Wins / losses / timeouts, normal | 8 / 0 / 4 | 6 / 6 / 4 |
| Wins / losses / timeouts, larger quota | 7 / 0 / 5 | 6 / 7 / 3 |
| Mean change in workers | −1.4 | +5.1 |
| Mean change in military exchange | −1,585 | +676 |
| Mean change in adjusted exchange less stored wood | −2,148 | +137 |
| Mean change in lead excluding wood | −4,425 | −1,292 |

All four medians were zero on each panel. On the selected
starts the [first twenty minutes of fighting](results/classic_bow_vote_gun_orders.csv)
improved by 1,080 in total military exchange and saved 11
citizens. [Direct training orders](results/classic_bow_vote_gun_paid.csv)
show 94 archers instead of 42 and 109 enemy soldiers killed by
archers instead of 52. On the [fresh starts](results/classic_bow_vote_fresh_orders.csv)
civilian deaths stayed at 98, exchange fell 215, and military
deaths close to home rose from 20 to 65. The
[training records](results/classic_bow_vote_fresh_paid.csv)
show a Phalanx or Catapult for three of the first four
different orders in the control. The first intervention can be
a purchase the new quota prevented. See also the
[old](results/classic_bow_vote_gun_use.csv) and
[fresh](results/classic_bow_vote_fresh_use.csv) siege reports.

On 3929 seat one at 5,271,020 ms the control had 11 foot
soldiers, one rider, one gun and 15 archers including paid
orders. Income could replace six archers. The control paid for
a Phalanx. The larger quota left less room for infantry without
funding more than eight archers. The Phalanx request came
10.26 seconds later, with six foot soldiers left. The trial
gained 2,770 in exchange over 20 minutes but eventually lost
all its workers. The control had 109 left at the same time.

### Shift the next draw

Add the same one, five or ten draws before the first different
standing purchase in both games. Check the prefix and draw
sequence. Repeat the [best and worst returns](results/classic_bow_vote_return_rolls.csv)
on the earlier schedule without a reserve. Then replay the
[fresh loss](results/classic_bow_vote_new_rolls.csv) with the
shipped reserve. Entries give the change in lead excluding wood.

| Start and seat | Original | One | Five | Ten |
| --- | ---: | ---: | ---: | ---: |
| 3921 second | +105,448 | +2,492 | +38,591 | −13,555 |
| 3923 second | −63,551 | −7,983 | +22,268 | −4,106 |
| 3929 first | −69,969 | +60,353 | −74,128 | +22,017 |

The first six shifts averaged +6,285 with a median of −807.
Over the [first twenty minutes](results/classic_bow_vote_return_use.csv)
two of six improved military exchange. On 3929 two of three
[shifted games](results/classic_bow_vote_new_use.csv) lost
fewer citizens early and all three lost ground excluding wood.
One loss became a timeout and one timeout became a loss.
Treat these as sensitivity checks on three maps. The purchase
issue at the original decision is reproducible even if a single
battle cannot predict the eventual result.

### Only increase a target the economy can support

Run [midwatch](../../tools/classic_ai/pilots/campaign/midwatch.patch)
on top of `midvote` to exclude missing unit identifiers and
only log the start of each period of higher demand. The four
changed fresh starts kept the same simulation ticks. Then apply
[midfund](../../tools/classic_ai/pilots/campaign/midfund.patch).
Use the smaller quota if income could replace at most eight
archers or the town has already filled the larger goal.
On 3929 seat one this restored the Phalanx order at the
original tick. Both 3929 seat one and 3935 seat two returned to the
control trajectory.

Use the [four fresh starts](results/classic_bow_funded_fresh.csv)
and [fifteen earlier ones](results/classic_bow_funded_old.csv)
where the extra quota had changed the original play. The old
set uses the five changes on the selected twelve and the ten
changes from the other twenty games of the earlier panel.
Compare both with the shipped reserve. These are deliberately
selected opportunities to change the mix.

| Change at the common sample | Earlier 15 | Fresh 4 |
| --- | ---: | ---: |
| Wins / losses / timeouts, normal | 4 / 8 / 3 | 0 / 2 / 2 |
| Wins / losses / timeouts, funded | 2 / 8 / 5 | 0 / 2 / 2 |
| Mean and median workers | −5.2 and 0 | +9.8 and 0 |
| Mean and median civilian combat deaths | +2.1 and 0 | −20.8 and −16.5 |
| Mean and median raw exchange | −2,804 and −930 | +3,779 and +2,730 |
| Mean and median adjusted exchange less stored wood | −4,408 and 0 | +3,588 and +1,712 |
| Mean and median lead excluding wood | −10,505 and 0 | +3,456 and 0 |

On the [13 earlier starts with different orders](results/classic_bow_funded_old_orders.csv),
the first 20 minutes had 354 civilian deaths instead of 439
and a total raw exchange gain of 2,135. The median change
was −90. [Archers killed 154 enemy soldiers](results/classic_bow_funded_old_paid.csv)
instead of 118. On [the two changed fresh starts](results/classic_bow_funded_fresh_orders.csv)
the town lost eight more civilians in that window and 83
fewer by the last common sample. [Archer kills](results/classic_bow_funded_fresh_paid.csv)
rose from nine to eleven. The [earlier](results/classic_bow_funded_old_use.csv)
and [fresh](results/classic_bow_funded_fresh_use.csv) artillery
records track these encounters from the same change in orders.

On 3875 seat two the first different receipt was a twelfth
archer with five wood left after payment. The later loss of
223 more civilians on that game outweighs most of the gains
elsewhere. On 3923 seat two the town could pay for 39 soldiers
with the usual mix. With 38 already in the field, the new
quota still caused it to skip a Phalanx. The next test keeps
the original headcount and artillery allowance as minimums.

## Preserve the original force size and siege allowance

Apply [midwhole](../../tools/classic_ai/pilots/campaign/midwhole.patch)
after `midfund`. Compute both affordable armies before committing
the extra bows. Accept the new mix only when it preserves the
headcount and the planned number of guns. Compare with the usual
first-gun reserve on the same [earlier 15](results/classic_bow_fixed_old.csv)
and [fresh four](results/classic_bow_fixed_fresh.csv).

Eight earlier games changed. The first different training receipt
and the first different order were on the same tick in every game.
The first ten minutes look promising even after looking at medians.
The next ten expose a problem with maintaining the attack.

| Total for eight games | Usual first 10 min | New first 10 min | Usual next 10 min | New next 10 min |
| --- | ---: | ---: | ---: | ---: |
| [Archers bought](results/classic_bow_fixed_old_paid.csv) | 33 | 38 | 48 | 39 |
| Phalanxes and pikemen bought | 144 | 103 | 129 | 140 |
| Enemy soldiers killed by archers | 27 | 58 | 38 | 25 |
| Citizens lost | 86 | 75 | 106 | 125 |
| [Soldiers lost 17–25 tiles from town](results/classic_bow_fixed_old_orders.csv) | 94 | 100 | 122 | 190 |
| Own military cost lost | 20,305 | 17,020 | 28,495 | 28,795 |
| Enemy military cost destroyed | 17,645 | 22,045 | 30,460 | 19,170 |
| Raw exchange | −2,660 | +5,025 | +1,965 | −9,625 |
| [Artillery hits on forts](results/classic_bow_fixed_old_use.csv) | 4 | 0 | 24 | 0 |

At ten minutes the change in raw exchange averaged +961 with
a median of +1,335. Six of eight improved. At 20 minutes three
improved, the mean change was −488 and the median was −800.
Own losses in the second interval were nearly level in value.
The much bigger change was the fall in damage done. Nine marches
including six with guns became five marches including four with
guns. Only five distinct guns marched across these games, down
from thirteen. No tower fell in those 20 minutes, down from two.
A quota protects neither delivery of the guns nor their escorts.

Across the full 15, two wins became timeouts. The win on 3923
seat two survived the new rule. Of the two former wins, 3875
seat two lost 223 more citizens and 3920 seat two lost 26 more.
At the last common sample mean raw exchange fell 2,719,
income-adjusted exchange discounting stored wood fell 4,203
and the lead excluding wood fell 10,240. All three median
changes were zero. On the [fresh starts](results/classic_bow_fixed_fresh_orders.csv)
only 3928 seat two changed. Its raw exchange fell 4,480.
The [purchases](results/classic_bow_fixed_fresh_paid.csv)
and [artillery record](results/classic_bow_fixed_fresh_use.csv)
are available for those games too. Keep this larger quota as
an experiment. Follow the assignments of soldiers lost near town
before changing the purchase targets again.

### Who was fighting outside the core?

Replay each changed seat through 20 minutes after the first change.
Use [rankbase](../../tools/classic_ai/pilots/campaign/rankbase.patch)
on each control and `midwhole` army for both sets of observations.
Every recorded simulation tick in all 16 replays matched the
corresponding ordinary game. The [duty reader](../../tools/classic_ai/pilots/recovery/battle_posts.py)
uses the last post observed within 35 seconds, for a matching
unit type and identifier. The [observations](results/classic_bow_fixed_duty.csv)
account for all but two of the 190 deaths in the new mix in the
second interval. A militia commitment takes precedence over the
soldier's group. The last duty alone cannot tell us who initiated
the fight.

| Losses 17–25 tiles from town | Usual first 10 min | New first 10 min | Usual next 10 min | New next 10 min |
| --- | ---: | ---: | ---: | ---: |
| Town reserve on defense | 70 | 72 | 91 | 129 |
| Other groups on defense | 11 | 15 | 6 | 45 |
| Offensive groups | 1 | 0 | 13 | 1 |
| Militia, retreat, other or unassigned | 12 | 13 | 12 | 15 |
| Of the reserve, no recorded hit | 40 | 28 | 8 | 43 |

All 129 reserve deaths in that last column happened with an
attack goal. On 3925 seat two, 28 of 40 had landed no recorded
hit. The opposing Arquebusiers killed 37 of those 40 defenders.
Group 58 had 25 units in one sample. Thirty seconds later it
had eight with the cumulative loss count up by 20. Group sizes
can rise during a fight as more units join. On 3924 seat two,
17 of the dead belonged to a separate guard group assigned
32 tiles out. Address fighting from the reserve and the choice
of an outpost separately.

The observer starts at 4,560,000 ms, before the earliest
changed purchase in this set. A hit counts from the soldier's
first observation until death. `reserve_new` means first
seen after that initial scan and lost within two minutes of
appearing. To rerun, give `battle_posts.py` the game directory,
the earlier 15-game order table, a new output path and the
mappings `midsteel=rankbase midwhole=rankwhole`.

[Replay the first cannon attack](CLASSIC_SCREENED_GUNS.md) to
separate the reserve order from the earlier purchase decision.
