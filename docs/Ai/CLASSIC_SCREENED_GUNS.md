# A guarded cannon at the edge of town

On 3925 seat two the reserve sent 23 soldiers after one Basilisk
Cannon. The attack order saw one legal target. Six armed escorts
were **already visible** within eight tiles of the cannon, just
beyond the reserve's 25-tile post. Ten seconds later there were
12 escorts including six shooters. At 36 seconds there were 34
escorts including 30 shooters.

The post limits whom the reserve can pursue. Use the wider view
to decide whether to pursue at all. Keep the counter-battery
order on one cannon through the approach, and decide separately
whether infantry should follow. These are movement experiments.
The [archer purchase experiment](CLASSIC_BOW_VOTES.md) that
produced this position stays out of the default.

## Replay the first attack

The cannon was at (40, 45), the town at (34, 69). Start with
the [same saved armies](results/classic_screen_replays.csv)
at 10,680,206 ms. Measure the five minutes from the first attack
at 10,710,359 ms. The last census was 351 ms before the end of
the window. Exchange is the resource cost of enemy military
killed less own military lost. It excludes workers and buildings.

| Order | Peak batch against gun | Gun destroyed after | Damage by gun | Soldiers left | Civilians killed | Buildings lost | Exchange |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Original | 24 | 58 s | 1,754 | 22 | 22 | 17 | −3,725 |
| Ignore the screened gun | 1 | 204 s | 3,891 | 14 | 31 | 24 | −3,865 |
| Also keep clear of its escorts | 1 | Survived | 9,769 | 48 | 12 | 21 | −885 |
| Allow counterfire | 2 | 275 s | 8,697 | 16 | 25 | 20 | −3,575 |
| Keep the original gun target | 2 | 98 s | 2,630 | 9 | 25 | 18 | −2,555 |
| Also send up to six guards | 2 | 74 s | 2,163 | 0 | 47 | 17 | −2,825 |
| Keep clear of the firing line after the gun falls | 2 | 98 s | 2,630 | 53 | 19 | 21 | −645 |

The last trial (`ranklive`) kept the first attack down to the two
trebuchets. Losses 17–25 tiles from town fell from 48 soldiers
to ten. The town lost an extra tower. An order to follow a gun
can itself pull the guards into the enemy line. The peak batch
is the largest single accepted attack order for the target over
five minutes. Other groups can still shoot it.

### Change the starting position

Repeat the last trial on three earlier positions. Count the
whole interval from the actual load in each case. The second
3925 observation overlaps the first. These are selected tests
of a failure mode, not independent games.

| Start | Seconds | Soldiers left | Workers left | Civilian deaths | Buildings lost | Exchange |
| --- | ---: | --- | --- | --- | --- | --- |
| 3886 seat one | 500 | 13 → 17 | 66 → 59 | 42 → 49 | 11 → 10 | −2,940 → +100 |
| 3924 seat two | 1,200 | 15 → 21 | 85 → 104 | 45 → 38 | 47 → 37 | −6,505 → −3,675 |
| 3925 seat two, earlier | 1,000 | 21 → 2 | 95 → 93 | 39 → 35 | 37 → 34 | −75 → −695 |

Starting 3925 at 10,000,481 ms gave a very different fight.
Allowing the firing-line rule on small squads as well
(`rankmass`) improved exchange to +2,385 but cost 66 civilians.
Widening the protected area and raising the required number
of shooters (`rankstack`) cost 97. Check both the initial
interception and the subsequent defense of workers.

## Pilots from Prehistoric

[Seven pilots on three starts](results/classic_screen_pilots.csv)
use the same `midwhole` purchases as the saves. Compare
[complete intervals after the first difference](results/classic_screen_first_change.csv).
The [artillery record](results/classic_screen_pilot_artillery.csv)
covers supply and attacks. The first difference can occur long
before the saved fight. Each pilot therefore has separate control
windows. Values below are **total changes**. A positive civilian
death count means more losses.

| Trial | Changed games | Five-minute exchange | Twenty-minute exchange | Twenty-minute civilian deaths | Twenty-minute lead excluding wood |
| --- | ---: | ---: | ---: | ---: | ---: |
| One defender per shooter against large lines, rankcount | 3 | −650 | −1,930 | −18 | +124 |
| Same ratio when half the reserve is vulnerable, rankrisk | 2 | −1,630 | +3,995 | +1 | +417 |
| Ignore a screened gun, rankescort | 3 | −580 | +1,005 | −2 | −2,020 |
| Ignore all distant guns with eight defenders, rankwall | 3 | −4,295 | −4,340 | +53 | −13,317 |
| Avoid the escorts too, rankring | 3 | −1,685 | −5,660 | +34 | −9,167 |
| Counterfire and avoid six shooters, rankmass | 3 | +1,215 | +590 | −6 | +2,581 |
| Counterfire and avoid ten shooters, rankstack | 3 | +1,235 | −3,065 | +3 | +330 |

The screened-gun check looks for four escorts within eight
tiles. The firing-line check looks for six ranged soldiers in
the same radius, even behind melee units. Both require fewer
friendly soldiers there than visible enemy escorts. The
`ranklive` version leaves small detachments under eight with
their usual rally rule against shooters, keeps the gun check,
and respects the existing prohibitions on pursuing under towers.
Neither rule excludes threats within 16 tiles of town.

## Reproduce the saved fights

Use the [split PGO setup and opponents](CLASSIC_RELIEF_POSTS.md)
and [midwhole](CLASSIC_BOW_VOTES.md) as the control in
[local_duel.py](../../tools/classic_ai/local_duel.py). The
`--verify-save-at-ms` requests below are absolute. The game
resumes on the first recorded simulation boundary. Every
reloaded interval matched the original uninterrupted run.

| Seed | Seat | End, seconds | Requested ms | Actual ms | Matched ticks |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 3925 | 2 | 11,021 | 10,680,000 | 10,680,206 | 399 |
| 3925 | 2 | 11,021 | 10,000,000 | 10,000,481 | 1,194 |
| 3886 | 1 | 8,817 | 8,300,000 | 8,300,741 | 604 |
| 3924 | 2 | 6,951 | 5,670,000 | 5,670,761 | 1,498 |

Use the [campaign patches](../../tools/classic_ai/pilots/campaign/)
on the control. `rankspot` reports the cannon's escorts and
`rankscan` observes firing lines among eligible targets. The
direct pilots are `rankcount`, `rankrisk`, `rankescort`,
`rankwall`, `rankring` and `ranklive`. To reproduce the other
trials, apply `rankanswer` after `rankring`, then `rankpin`.
Apply any one of `rankpost`, `rankpair`, `rankmass` or
`rankstack` to `rankpin`. The first two try following a
friendly gun with the reserve or with up to six guards.

Run [local_trial.py](../../tools/classic_ai/local_trial.py)
with the duel directory as `--source`, the same opponent
and candidate seat, the original candidate as `--control`,
the requested time as `--at-ms` and the patched overlay as
`--candidate`. The [reader](../../tools/classic_ai/pilots/recovery/screened_guns.py)
takes a new output CSV, trial folders and `--seconds`.
For the first 3925 fight use `--at-ms 10710359 --target 16784256`
and lengths of 60, 180 and 300 seconds. For the other three
use the full observation lengths in the second table. The
reader checks the saved position, scripts on both sides and
the first different command and tick. It rejects a target
unless the control attacked it at the requested instant.

Empty target fields mean no target was requested. With a target,
a blank death time means the log recorded no death in that
interval. Hits use the damage in the hit log. Building and unit
kills by the gun use the last recorded attacker. Building
losses include farms and unfinished buildings. The same control
appears alongside each trial. Count it once when comparing
several trials at the same position.

## Recheck on the released economy

Apply `ranklive` to `12525924db` for `postlive`. Play the
[25 coastal starts](CLASSIC_INLAND_WOOD.md) from Prehistoric.
At the common sample the [sixteen newer games](results/classic_guard_live.csv)
averaged 11.7 more workers, 7.2 more soldiers and 1,593 better
military exchange. The income-adjusted gain discounting stored
wood was 2,381. All four medians were zero. One previous loss and
one win timed out, both on seed 3931. The mean lead excluding
wood rose by 5,633. Without 3929 seat two that gain was 388.

The nine earlier stress tests averaged 12.2 fewer workers,
12.2 more soldiers, 618 worse military exchange and 2,449 worse
adjusted exchange. The medians were +3 workers, −4 soldiers,
−3,070 exchange and −7,149 adjusted. The timeout on 3923 seat
one became a loss.

| First 20 minutes after the change | Newer seats | Earlier seats |
| --- | ---: | ---: |
| Changed games | 9 of 16 | 9 of 9 |
| Civilian deaths | 117 → 163 | 146 → 89 |
| Enemy civilian deaths | 155 → 122 | 62 → 66 |
| Military deaths 17–25 tiles out | 196 → 205 | 240 → 166 |
| Raw military exchange | +1,315 → −5,395 | −8,720 → −9,745 |
| Lead excluding wood | −6,018 → −16,161 | −35,578 → −31,516 |

These [matched intervals](results/classic_guard_live_windows.csv)
start at a different time in each game. Also check the
[gun and attack orders](results/classic_guard_live_artillery.csv).
Keep the two schedules separate. A common-sample gain in the
newer games can obscure a poor first defense.

### Did the reserve have a better order already?

On 3929 seat one there were 32 soldiers in reserve, 18 allies
near the enemy and five workers at risk. The first line
contained 33 escorts including eight shooters. At 7,014,194 ms
the original commander ordered all 32 to attack. `postlive`
held them back. `posthalf` required more than two enemies per
nearby ally and gave the attack order. At +2,052 ms the local
count shifted, and at +4,104 ms it sent the 32 back to town.
The engine still reported movement during the approach.

Check the group's assigned targets to tell whether an attack
is under way. On 3929 this avoided changing any order during
the first 15 minutes. Worker deaths over 20 minutes went from
45 with `postlive` to nine, the original count. Always
advancing would have recreated the [first cannon charge](#replay-the-first-attack).

On 3928 seat two, four of five defenders were already attacking
when a Catapult appeared with 19 escorts. On 3935 seat two,
five of six were attacking when a Trebuchet appeared with 12
escorts. In both fights the reserve had **no gun**. Ordering
these small squads to stop contributed to the cases selected
for replay. On 3931 seat two a reserve with 27 soldiers saw a
line with fifteen shooters, few current attackers and no local
support at the front.

### Four fixed positions

Use the same trial procedure on the [four saves](results/classic_guard_replays.csv).
All use the released rule as the checkpoint control. Give
`screened_guns.py` the decision time as `--at-ms`, leave
`--target` unset and use 300, 600 or 1,200 seconds. The
`postlive` replay matched the full game on every recorded tick
after normalizing the input count with the standard save
comparison. The `postview` observer also reproduced every trial
tick.

| Seed | Seat | End seconds | Requested ms | Actual ms | Decision ms | Matched ticks |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 3928 | 2 | 6,546 | 5,290,000 | 5,290,286 | 5,325,911 | 1,469 |
| 3929 | 1 | 8,235 | 6,980,000 | 6,980,621 | 7,014,194 | 1,468 |
| 3931 | 2 | 7,054 | 5,800,000 | 5,800,721 | 5,833,781 | 1,466 |
| 3935 | 2 | 7,848 | 6,590,000 | 6,590,741 | 6,627,905 | 1,471 |

The next table sums four independent positions over 20 minutes.
Compare the same interval in each trial, including cases where
the order never changed. A later fight may be the first one
affected.

| Order | Soldiers left | Workers left | Civilian deaths | Enemy civilian deaths | Buildings lost | Exchange |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Original | 152 | 694 | 96 | 59 | 82 | −6,965 |
| Broad screen, postlive | 149 | 616 | 149 | 8 | 80 | −7,050 |
| Wait near a friendly tower, postcover | 128 | 616 | 124 | 9 | 126 | −7,710 |
| Always defend the inner 19 tiles, postwide | 161 | 620 | 158 | 8 | 98 | −1,660 |
| At least eight reservists, postcount | 155 | 652 | 122 | 17 | 99 | −9,135 |
| Stronger lines only, postready | 147 | 555 | 143 | 4 | 92 | −8,700 |
| Consider exposed workers, postfarm | 146 | 618 | 154 | 12 | 94 | −4,585 |
| Require local two-to-one disadvantage, posthalf | 184 | 617 | 119 | 19 | 95 | −8,810 |
| Require a friendly gun, postwith | 156 | 637 | 114 | 41 | 84 | −2,605 |
| Keep active attacks, postkeep | 150 | 703 | 102 | 43 | 92 | −3,565 |
| Keep assigned targets, postaim | 142 | 674 | 87 | 34 | 78 | −4,745 |
| Require one shooter per two reservists, postform | 153 | 647 | 105 | 41 | 116 | −5,320 |
| Both assignment and shooter checks, postopen | 154 | 704 | 84 | 34 | 95 | −6,705 |

For the [campaign patches](../../tools/classic_ai/pilots/campaign/),
apply `postview` through `postfarm` separately to `postlive`.
Apply `posthalf` to `postcount`. Use it as the starting point
for `postwith`, `postkeep`, `postaim` and `postform`. Apply
`postopen` to `postform`. `postfire` on `postaim` prioritizes
a gun over a closer escort entering range. It matched the
`postaim` scores in these saves. In the [earlier cannon fight](results/classic_guard_cannon.csv)
it left 44 soldiers and 98 workers, up from 22 and 95. The
cannon still died in 98 seconds. In that table the same group
changes use the prefix `rank` on the earlier `midwhole` control.

## Check the damage table before withholding the reserve

The 3923 replay had 15 Phalanxes among 20 reservists. The
lead Cataphract took 140% damage from them. Seven Composite
Bowmen behind it had no damage bonus against the Phalanxes.
On 3927 eight Short Swordsmen dealt 150% to the lead enemy.
Holding the reserve whenever six shooters appeared missed
these opportunities.

For each exposed melee type count visible shooters that deal
more than 100% damage to it. Hold back if at least half the
reserve faces six such shooters, or if a gun has four escorts.
Require more than twice as many escorts as local friendlies.
Keep the earlier rules for active charges and close threats.
Use the same `fire_support.exposed` check as the worker
defense. The test counts soldiers assigned to other duties in
its denominator. That needs a separate check.

| Seed | Seat | End seconds | Requested ms | Actual ms | Decision ms | Matched ticks |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 3923 | 1 | 6,838 | 5,580,000 | 5,580,131 | 5,617,808 | 1,472 |
| 3927 | 1 | 6,002 | 4,750,000 | 4,750,781 | 4,781,618 | 1,464 |
| 3886 | 1 | 8,082 | 6,830,000 | 6,830,141 | 6,861,320 | 1,465 |
| 3925 | 2 | 8,323 | 7,070,000 | 7,070,396 | 7,102,943 | 1,466 |

Use the [four positions](results/classic_guard_counters.csv)
as above. Count 20 minutes from the decision, even if the
trial leaves that decision unchanged. Apply `postread`,
`posttable`, `postmatch` or `postratio` individually to
`postfire`. The observer `postread` reproduced every
`postfire` tick. The refactor `postshield` on `posttable`
also reproduced its parent on all four saves.

| Rule | Soldiers left | Workers left | Civilian deaths | Enemy civilian deaths | Buildings lost | Deaths 17–25 tiles out | Exchange |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Original | 172 | 499 | 100 | 12 | 27 | 115 | −2,320 |
| Count six shooters, postfire | 133 | 487 | 120 | 20 | 29 | 218 | −5,290 |
| Check damage to the reserve, posttable | 155 | 498 | 92 | 21 | 27 | 107 | −835 |
| Attack if a third counter the lead soldier, postmatch | 165 | 501 | 96 | 22 | 28 | 137 | −2,790 |
| One shooter per two reservists, postratio | 134 | 477 | 127 | 26 | 38 | 139 | −2,305 |

The damage check left the orders in the [four coastal replays](results/classic_guard_counter_coast.csv)
unchanged. In the [original cannon attack](results/classic_guard_counter_gun.csv)
23 of 25 reservists were exposed to six Arquebusiers after ten
seconds. At five minutes `rankshield` left 44 soldiers, 98
workers and 19 civilian deaths. The original had 22, 95 and
22. Buildings lost rose from 17 to 20.

### Play from Prehistoric

Repeat on the same four earlier games and six later games.
The [paired census](results/classic_guard_comparison.csv)
uses the last common sample in each pair. Each entry below
gives the mean change followed by the median. Adjusted exchange
accounts for relative income and discounts stored wood.

| Trial | Earlier worker change | Earlier exchange | Earlier adjusted | Later worker change | Later exchange | Later adjusted |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| postaim | −45 / −63 | −1,641 / −2,733 | −7,608 / −9,788 | +42 / +47 | +318 / +3,438 | +2,976 / +5,469 |
| postfire | −36 / −44 | −1,843 / −2,825 | −7,618 / −10,033 | +42 / +47 | +318 / +3,438 | +2,976 / +5,469 |
| postshield | −17 / −17 | −535 / +1,565 | −3,717 / −2,948 | −6 / 0 | −473 / 0 | −985 / −950 |

The original lost one earlier game and timed out in three.
`postaim` lost three, `postfire` two and `postshield` one.
Each later trial had one win, two losses and three timeouts.
Compare [order windows](results/classic_guard_comparison_windows.csv)
and [artillery use](results/classic_guard_comparison_artillery.csv)
before interpreting the final scores.

In three complete 20-minute windows from the later games,
`postshield` cut military deaths 17–25 tiles out from 258 to
101. Exchange improved from −20,440 to −14,310. Civilian
deaths rose from 194 to 204. In the earlier games those
military deaths fell from 173 to 106 while civilian deaths
rose from 160 to 193. A better exchange alone gives no
assurance that workers are protected.
