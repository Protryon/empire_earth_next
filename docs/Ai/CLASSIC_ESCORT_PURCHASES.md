# Buy siege while the escort forms

A four-gun departure requirement [delayed all five attacks it
changed](CLASSIC_RESERVE_COLUMNS.md#should-strategy-wait-for-four-siege-weapons).
The alternative is to buy requested weapons during assembly and
leave the existing departure rule in place. On 59617, seat one asked
for five Catapults. It normally marched with two. With the new
spending rule it marched with four, 32 seconds earlier.

## What changed

In `e2f38e1c85` the second pair of siege purchases allowed to draw
on the age reserve can go to the **same** waiting land attack from
Bronze through Middle. Previously those purchases required a group
without a single siege weapon. Keep that condition from Renaissance
onward. Other production and the two-gun minimum for supplementing
an army from the reserve are unchanged.

The extra claim requires at least eight distinct, living escorts
outside buildings, 32 troops overall, a real request for the class,
and no home alarm. Count only owned units and resolve upgrades before
counting them. The existing limits still apply. Have fewer than four
live ranged siege weapons, none in production, a suitable factory,
room in the population and all required resources. Spend no food.
At most four purchases per age may use this allowance. Ordinary
training with surplus resources is separate. A failed order leaves
the request and allowance intact.

Read the successful train command, `fort.next` and `fort.prepaid`
together. The extra `in_group` field counts siege already in that
column. The [Lua tests](../../tools/classic_ai/siege_purchase_tests.lua)
include a full battery, an active alarm, refusal, actual payment,
a busy factory, too few escorts and the later-age restriction.

## Pilots through minute 136

Use the six [reserve pilots](CLASSIC_RESERVE_COLUMNS.md) in which
spare troops moved. Keep their `5303cb261f` opponent. Compare
`b3a2d43961` with `85418cf120` under the same conditions, up to
the earlier finish. The latter logged an extra `fort.extra` line.
The final rule puts that count on `fort.next` so the two purchase
receipts stay next to the training command. Replaying the latter
form as `a924de6e69` on 59617 and 59631 reproduced all 19,124
[checks and 29,883 commands and samples](results/classic_pace_armed_column_replays.csv).

[One seat](results/classic_pace_armed_column_checks.csv) already
had five guns for its first transfer and played identically.
The other five first differed on the extra purchase itself. The
[22 verified receipts](results/classic_pace_armed_column_proof.csv)
were for 15 Catapults and seven Trebuchets. All 12
[requesting groups](results/classic_pace_armed_column_depart.csv)
marched. Three had two guns, four had three and five had four.
Two purchases were less than seven seconds before departure.
A payment does not prove that particular weapon reached its escort.
Use [the actual roster](results/classic_pace_armed_column_march.csv)
to count departures and [the spending log](results/classic_pace_armed_column_orders.csv)
to count orders.

| Five changed games | Previous | Fund while forming |
| --- | ---: | ---: |
| Town attack departures | 21 | 22 |
| Troops at departure | 585 | 600 |
| Siege at departure | 44 | 63 |
| Full ten-minute observations | 20 | 18 |
| Deaths in those windows | 359 / 555 | 207 / 488 |
| Siege landing a hit | 39 / 41 | 46 / 47 |
| Siege lost | 24 | 22 |
| Buildings destroyed | 98 | 128 |
| Towers destroyed | 30 | 37 |
| Workers killed by the groups | 201 | 168 |

[Contact windows](results/classic_pace_armed_column_contact.csv)
include every eligible departure, including attacks before the
first payment. They follow units through reassignment and can
overlap. The new armies killed fewer workers directly inside ten
minutes. The next table covers both players' entire forces and
keeps the comparison at the same game times.

## Town results

From the first extra purchase, pair deaths by event time and
income and forces by the nearest common samples before the
start and end. The five games reached minute 136 without a
winner. The unchanged seat won both times. These are selected
examples of stalled recruitment.

| Five affected seats | Previous | Fund while forming | Mean change | Median change |
| --- | ---: | ---: | ---: | ---: |
| Own worker deaths | 75 | 37 | −7.6 | −5 |
| Enemy worker deaths | 486 | 625 | +27.8 | +30 |
| Workers alive | 770 | 820 | +10 | +11 |
| Troops alive | 371 | 434 | +12.6 | +15 |
| Deposits | 503,760 | 522,840 | +3,816 | +4,723 |
| Growth in stored wood | 89,345 | 92,032 | +537 | +426 |
| Metal delivered | 110,424 | 109,621 | −161 | +64 |
| Military exchange | +10,865 | +16,210 | +1,069 | +640 |
| Production-adjusted exchange | +32,847 | +55,182 | +4,467 | +3,142 |

At 30 minutes the five seats had lost 15 workers against 35
and the opponents 253 against 187. Own worker deaths by the
end improved in three games, with one accounting for 36 fewer.
Enemy worker deaths increased in all five and adjusted exchange
improved in four. See the [paired outcomes](results/classic_pace_armed_column_values.csv)
and [distributions](results/classic_pace_armed_column_summary.csv).
A 300 in the minutes column identifies the last common time.

[Age arrivals](results/classic_pace_armed_column_ages.csv) show
the cost. Dark was later by a mean 73 seconds and median 81,
Middle by 118 and 106, Renaissance by 58 and 18. All five still
reached Renaissance and three reached Imperial, up from two.
These results favor spending on the requested battery while
monitoring the age delay and the smaller early worker toll.

## Where the weapons went

On 59607 and 59631, each extra order had exactly one new weapon
of the right kind within three tiles of the factory in the sample
when the factory finished training. Join [these units](results/classic_pace_armed_column_paid_units.csv)
to the departure rosters. Also follow the [two upgrades](results/classic_pace_armed_column_upgrades.csv)
that replaced Catapult IDs before departure. The
[factory traces](results/classic_pace_armed_column_unit_checks.csv)
and the [traces with upgrade IDs](results/classic_pace_armed_column_upgrade_checks.csv)
reproduced the original checks and commands through minute 136.

All [12 weapons](results/classic_pace_armed_column_joined.csv) marched.
Eight finished before their group left and all eight went with it.
The other four finished too late and went with later groups. The
Trebuchet that replaced 33557987 went with group 32 as requested.
The one that replaced 16780180 went with group 20 after group 18
left. Together they did 4,896 damage and destroyed six buildings.
Ten of the 12 landed a hit before the cutoff. This accounts for
two of the five changed games.

## Game eight map

Repeat the [three-player experiment](CLASSIC_GAME_8.md) with
Classic in all seats, including Blue. Compare `marchnow` with
`fullbattery`. At [the first difference](results/classic_pace_armed_column_map_proof.csv)
at 80:12, Red paid for another Catapult while group 23 had 35
escorts and two siege weapons. [It left](results/classic_pace_armed_column_map_moves.csv)
eight seconds later with 37 units. That purchase could only help
a later attack.

At minute 112½, near the human concession time, Red had 212 land
workers and 52 troops against 155 and 21 in the control. Yellow
had advanced to Imperial with 100 troops against Renaissance
with 111. Blue had 118 workers and 28 troops against 109 and 25.
At minute 135 Yellow had 160 troops against 109. The three
players all changed policy together. Only the initial decision
has a matched history. See the [towns](results/classic_pace_armed_column_map_trio.csv),
[accounts](results/classic_pace_armed_column_map_accounts.csv)
and [losses](results/classic_pace_armed_column_map_deaths.csv).

## Independent comparison

On 31 December 2026, freeze `e2f38e1c85` against `dec522ef8a`
for 60801–60824 before the first match. This isolates the spending
change from the separate age-queue correction. Use the paid PGO
simulator and normal Classic permissions with Prehistoric starts,
random civilizations and 12 Low and 12 High maps. Run a prior
mirror and both substitutions through minute 300. Retain unfinished
games, group both seats by map and separate any invalid blocks.
Measure the purchases, weapons at departure, assaults with four or
more, tower kills, age timing, worker losses, exchange and overall
results. Keep the untouched games in the map comparison.
