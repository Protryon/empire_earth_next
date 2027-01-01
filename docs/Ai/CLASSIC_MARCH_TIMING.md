# When the siege and the raid need the same troops

On 61011 seat one, four Catapults and 14 other troops waited
for reinforcements. Two raids went out with 20 and 23 soldiers
before the artillery left. A third group of 16 left seconds after
the guns. Would sending the first available troops with the guns
have made a stronger attack?

## What was available at dispatch

Replay six seat substitutions in the
[column comparison](CLASSIC_RELEASE_COLUMNS.md) at `3098eb7f38`
with extra observations in `5129174030`. Stop at minute 153 or
an earlier end. All [six controls](results/classic_pace_march_observer.csv)
matched on 63,690 state checks and 90,284 commands and samples.

At dispatch ask where the [raid](results/classic_pace_march_potential.csv)
would go using the normal town as origin. Actual first destinations
can differ when the group moves. Among 53 raids of at least 20 troops
without siege between Bronze and Industrial, 41 had the target town
as their predicted destination. In 30 of those, there was an
[attack still recruiting](results/classic_pace_march_formations.csv).
Sixteen had at least one gun in a waiting attack and **nine had at
least two**. On 13 of the 41 a separate land attack was already
in the field.

The observation uses `rg`, `pg` and `tg` for siege in the party,
pool and total soldier list. The corresponding `f` fields count
non-siege soldiers healthy and near enough to guard the town.
The `h` fields count guns meeting the same health and distance
test. `guns` and `feet` refer to the waiting armies. The
`target` on a waiting group can still be unset. The trial uses
the enemy from the formation order.

## Keep the infantry for the first battery

Test `3349741f07` on four of those seats to minute 148. Hold a
proposed town raid of at least 14 without siege if it could fill
the waiting land attack on that enemy. Require a planned breach
and at least two guns already in the group. This is a decision
to keep the reserve available. The
[ordinary guard and reinforcement rules](CLASSIC_RESERVE_COLUMNS.md)
still apply.

The [first change](results/classic_pace_march_comparison.csv)
was the hold on all four seats. All seven [affected formations](results/classic_pace_march_hold.csv)
took reinforcements from the pool and left at least 12 soldiers
for defense. Compare the [first affected army](results/classic_pace_march_columns.csv)
on each seat with itself. Match by formation ID before the first
difference. Compare ten minutes from each departure.

| Seed | Seconds sooner | Guns | Guns lost | Towers down | Workers killed | Raw exchange |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 61005 | 17 | 2 | 1 → 2 | 2 → 0 | 4 → 2 | −1,160 → +665 |
| 61008 | 0 | 2 | 2 → 2 | 0 → 0 | 5 → 12 | −515 → −1,030 |
| 61011 | 210 | 4 | 1 → 4 | 6 → 1 | 42 → 9 | +1,620 → −1,430 |
| 61017 | 82 | 4 | 4 → 3 | 4 → 2 | 7 → 8 | −1,610 → +330 |

The [escorts](results/classic_pace_march_troops.csv) changed too.
On 61005, 23 Phalanxes became 11 and more bow units came along.
On 61011, eight Chariot Archers and two javelin troops became
ten javelin troops, with other changes. We cannot isolate the
effect of marching earlier from the effects of those swaps or
of fewer distractions for the defenders.

Follow [all troops](results/classic_pace_march_effects.csv) for
ten minutes from the decision. The four armies together ended
with 45 fewer troops and lost 9,015 more in military exchange.
Across all subsequent [army requests](results/classic_pace_march_requests.csv)
and [marches](results/classic_pace_march_arms.csv) with ten minutes
of observation, guns that actually hit an enemy increased from 32
to 43 and tower kills from 13 to 15. [Raid departures](results/classic_pace_march_raids.csv)
fell from 55 to 44. By minute 148 the overall military exchange was
1,420 worse in total, but the production-adjusted exchange was
4,961 better. Keep the broad hold off. Filling a group earlier
doesn't establish that the force is ready for the fight.

## The timing of the upgrade

On 61011 the first group left at 98:28 with the trial and at 101:58
with the original rules. Both towns paid for Middle Ages at 101:14
and reached it at 102:27. With the trial the
[four guns](results/classic_pace_march_guns.csv) came under attack
as Catapults. Classic paid for Trebuchets at 102:37. All four died
between 103:40 and 103:55, before the nominal 80 seconds of research
could finish. In the original game the same four guns were recorded
as Trebuchets at 104:24. One died just inside the ten-minute window.
The other three died within 23 seconds after it.

How often is that window relevant? Take the first march for each
[distinct Catapult](results/classic_pace_march_departures.csv)
in the available substitutions from six campaigns. Count each ID
only once per map and seat, even if reassigned. Follow reported
upgrade swaps, deaths and accepted Trebuchet orders through
Renaissance or game end. The table includes the study and actual
seeds. Exclude maps with interrupted scripts. This snapshot includes
the first available blocks of ongoing comparisons and measures
opportunities rather than final policy effects.

There were 715 guns. Only 25 died as Catapults in the first 80
seconds after the upgrade payment. Thirteen were already in the
65 that left during Dark Ages with a readiness message and at
least 3,000 food, 1,500 gold and 1,500 iron banked. The fractions
in `ready0` through `ready3` use quarters of 4,000 food and
2,000 of each metal at the last sample. They are diagnostic bins.
Of 36 guns that marched between paying for and reaching Middle
Ages, 32 were later recorded as upgraded. This suggests testing a
decision based on the actual remaining price and current deliveries.

## Let a formed column wait for the advance

The first pilot changed four of six departures. Before using that
as evidence for a default, replay 11 other starts from the siege
purchase and recall comparisons. Select Dark Age departures with at
least two Catapults, a ready advance and substantial stock, before
paying for Middle Ages. This selection deliberately favors a wait.
The first set used `5f55cc1a53` on `3098eb7f38`. The five recall
examples use the same scripts with the opponents from that comparison.
The six siege purchase examples use `f91965a2db` on `e2f38e1c85`.

The departure rule checks a ready land assault at the rally point.
Require two Catapults, no fighting, no local threat and an unpaid
Middle Ages request within two minutes of current income. Release
the moment this no longer holds or the existing recruitment
deadline passes. There is no new countdown. Paying for an advance
opens a window to convert weapons while the force travels. It
does not guarantee the new weapons will arrive.

In 13 of 17 games the decision changed. The median delay was
32.8 seconds, with a range of 2.1 to 104.7 seconds. Seven waited
until payment. Six went before it. In those six, the group destroyed
four towers instead of seven and 14 buildings instead of 29 in
the first ten minutes. The seven that waited until payment took
11 towers instead of six and 35 buildings instead of 30. This is
a split by what happened **after** the change. It suggests a follow-up. Keep all 13 pairs in
the result.

### Following each soldier after the first ten minutes

Count each first affected column from its own departure. Follow
the actual members through conversions and later reassignments.
Measure ten minutes in every game, then extend each pair to the
shorter available follow-up, at most 40 minutes. The shortest
pair had 15 full minutes. Nine pairs did no further damage after
the first ten. The extra period still matters on 61020, where
the later groups killed 44 and 77 enemy workers respectively.

| Result across the 13 changed pairs | Depart at once | Wait | Immediately, extended | Wait, extended |
| --- | ---: | ---: | ---: | ---: |
| Troops on departure | 377 | 373 | 377 | 373 |
| Catapults converted by minute ten | 14 / 45 | 28 / 45 | 14 / 45 | 28 / 45 |
| Damage by siege | 83,541 | 95,258 | 113,430 | 144,111 |
| Towers destroyed | 13 | 15 | 20 | 20 |
| All completed buildings destroyed | 59 | 49 | 88 | 80 |
| Attacker deaths to towers | 60 | 26 | 68 | 37 |
| All attacker deaths | 328 | 277 | 363 | 325 |
| Enemy worker deaths | 150 | 104 | 211 | 193 |
| Military exchange | −5,680 | +3,065 | −5,250 | +4,555 |

The extended exchange improved in seven and worsened in six.
The mean improvement was 754, the median 370. Remove 61020 as
a sensitivity check and exchange still improves by 10,495
in aggregate, but total towers fall from 13 to 11, all
buildings from 55 to 38 and enemy worker kills from 148 to 104.
Several crews survived by doing less. An order to wait across
the board needs better evidence of follow-through.

### What happened to 61011

Adding the wait on top of the earlier raid change had no effect
in two replays (`1b7ef5369b`). With a four-minute income estimate
(`1c142c6fe9`), only 61011 changed. The group left 13.3 seconds
later, still well before the payment. All four guns survived ten
minutes instead of none. That is a useful timing example but weak
evidence for a rule about conversions. Keep both replays separate
from the 17 above.

[Replay checks](results/classic_pace_march_tests.csv) ·
[Decisions](results/classic_pace_march_gather.csv) ·
[Recruitment](results/classic_pace_march_recruits.csv) ·
[Gun identities](results/classic_pace_march_upgrades.csv) ·
[First column](results/classic_pace_march_paid.csv) ·
[All marches](results/classic_pace_march_strikes.csv) ·
[Ten-minute intervals](results/classic_pace_march_follow.csv) ·
[Matched follow-up](results/classic_pace_march_extended.csv) ·
[Distributions](results/classic_pace_march_stats.csv) ·
[Whole game from decision](results/classic_pace_march_strategic.csv)
## Keep a formed attack together through a short dip in income

The two-minute rule sometimes sent the force out when a small
change in deliveries put the price just out of reach. Test
`59888e7b80` and `ea4c0b3d30` on the six failures above. Require
the same two minutes of income to start waiting. After that,
release if the price moves beyond four minutes of income. This
is a forecast from the current stock and recent receipts, with
no new timer. Keep the existing assembly deadline. Release on
contact, fewer than two Catapults or the end of the request to
save for Middle. A home alarm can still cancel the column.

Three of six now left after payment. In the other three,
threat strength had risen above zero. The departure log in the
test labels this `alert`. It measures local threat strength and
differs from the separate home alarm. Use the difference in
departure times for the delay. The diagnostic `wait` includes
time spent gathering before the decision.

| First ten minutes, six groups | No wait | Two-minute rule | Revised |
| --- | ---: | ---: | ---: |
| Catapults at departure | 22 | 22 | 21 |
| Converted within ten minutes | 7 | 10 | 16 |
| Damage by the guns | 36,573 | 35,497 | 57,062 |
| Towers destroyed | 7 | 4 | 7 |
| Buildings destroyed including towers | 29 | 14 | 23 |
| Enemy citizens killed | 81 | 60 | 89 |
| Own soldiers lost | 150 | 138 | 124 |
| Military exchange for these soldiers | −2,075 | +1,995 | +3,175 |

At the longer matched times the revised columns lost ten fewer
troops than with no wait and improved raw exchange by 5,245. They
took the same eight towers but seven fewer buildings. Across the
**entire army** after the decision the comparison went the other
way. Raw exchange fell by 13,440 and income-adjusted exchange by
23,385 across all six towns. These were selected failures. Test
the rule on additional starts before deciding.

[Checks](results/classic_pace_march_gap_checks.csv) ·
[Start](results/classic_pace_march_gap_events.csv) ·
[Release](results/classic_pace_march_gap_departures.csv) ·
[Groups](results/classic_pace_march_gap_units.csv) ·
[Gun IDs](results/classic_pace_march_gap_guns.csv) ·
[Recruitment](results/classic_pace_march_gap_requests.csv) ·
[All attacks](results/classic_pace_march_gap_waves.csv) ·
[First group by interval](results/classic_pace_march_gap_intervals.csv) ·
[Matched totals](results/classic_pace_march_gap_total.csv) ·
[Distributions](results/classic_pace_march_gap_measures.csv) ·
[Whole town](results/classic_pace_march_gap_outcomes.csv)

## Ten more starts on four later policies

Select by age, force and stock before looking at the new runs.
Through minute 130, look for a Dark Age departure with at least
two Catapults, an earlier request to save for Middle, no payment
yet and at least 65% of each of the three resource prices.
Replay the selected seats through minute 140 or defeat. Apply
just the revised rule to the current side of the existing pairs.

| Starting policy | Trial | Starts | Changed |
| --- | --- | ---: | ---: |
| Bronze tools | `bdfdc550e8` | 3 | 2 |
| Trebuchets | `fecd4a0698` | 2 | 2 |
| Pikemen | `c14cda0b22` | 1 | 1 |
| Factory wood | `26d27fa55b` | 4 | 1 |

The six changes delayed the first affected attack by a median
45 seconds. On 61107 the common end came less than eight minutes
after the later departure. Omit it from the ten-minute comparison.
For the longer comparison give both groups the same time from
their own departure, through the earlier cutoff or 40 minutes.

| First affected force | Ten minutes, five pairs | Longer, same five | Longer, all six |
| --- | ---: | ---: | ---: |
| Own deaths | 135 → 108 | 145 → 135 | 145 → 138 |
| Killed by towers | 22 → 27 | 24 → 28 | 24 → 29 |
| Damage by the guns | 22,176 → 32,903 | 23,001 → 55,395 | 41,680 → 72,581 |
| Buildings destroyed | 11 → 21 | 11 → 38 | 22 → 48 |
| Towers destroyed | 4 → 3 | 4 → 5 | 6 → 7 |
| Enemy citizens killed | 29 → 36 | 30 → 45 | 30 → 46 |
| Military exchange | −2,880 → +1,135 | −3,485 → +165 | −3,005 → +1,875 |

Of the 17 Catapults in the five complete pairs, eight converted
within ten minutes before the change and 13 after it. More
buildings fell in four pairs with no loss on the fifth. All five
improved raw exchange in those ten minutes. On 61103 the 26 extra
survivors all died in the next interval. The exchange advantage
there reversed from +620 to −890. On 61311 the longer comparison
included 16 extra buildings and two extra towers. Omitting that
map leaves 10 extra buildings, one fewer tower, seven more troops
lost and an exchange improvement of 2,545.

From the decision until the last common sample, the whole army
gained 7,505 raw and 10,567 adjusted across all six changes.
Median changes were +1,022 and +1,293. One town had a larger army
at the end. These starts support waiting at a safe rally with
a real price in sight. They do not establish better match results.
Keep counting tower losses and the time until another attack.

[Checks](results/classic_pace_march_other_checks.csv) ·
[Decisions](results/classic_pace_march_other_events.csv) ·
[Groups](results/classic_pace_march_other_units.csv) ·
[Gun IDs](results/classic_pace_march_other_guns.csv) ·
[Recruitment](results/classic_pace_march_other_requests.csv) ·
[All attacks](results/classic_pace_march_other_waves.csv) ·
[First group by interval](results/classic_pace_march_other_intervals.csv) ·
[Matched totals](results/classic_pace_march_other_total.csv) ·
[Distributions](results/classic_pace_march_other_measures.csv) ·
[Whole town](results/classic_pace_march_other_outcomes.csv)

## Decision

Use the revised departure at `a2c3e6b0c6`. Strategy checks the
price only when a formed land assault is ready to leave the
rally during Dark. Require a breach mission with at least two
fielded Catapults. Keep ordinary home cancellations and the
existing assembly deadline. Do not change scouting, raid
recruitment, age spending or which units qualify for upgrades.
The army passes the actual roster to strategy after checking
ownership and removing duplicate and missing units. In playtest
logs `column.upgrade` marks a hold and `column.depart` gives
the elapsed wait and release condition. A formation canceled
by strategy can instead end with `strategy.cancel`.

Move the decision from the experimental army loop to strategy.
Repeat two rally decisions on `3098eb7f38` and two on `42edf84a83`
with only the final departure change. The [four replays](results/classic_pace_march_verification.csv)
matched all 36,564 checks and 52,002 commands and samples, including
the release on contact. The combined release has a separate
[32-map comparison](CLASSIC_RELEASE_BATTERIES.md).
