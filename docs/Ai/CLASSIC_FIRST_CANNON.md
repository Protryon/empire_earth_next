# Paying for a cannon before the army marches

The [earlier battery allowance](CLASSIC_SECOND_BATTERY.md) lets an
attacking group use a small share of the age reserve to pay for
ranged siege through Middle. With the [new training forecast](CLASSIC_TRAINING_FORECAST.md)
the army often has enough soldiers to attack from Renaissance onward
while the factory waits for the next age.

## Which stage loses the gun?

Read each actual land attack from 54001–54024 with at least twelve
members at departure in Bronze through Industrial. Include short
observations in the count of departures. Across 195 attacks, 83
left without a ranged gun. Among 41 of these from Renaissance on,
37 showed a gun request in the formation trace and only two had any
paid ranged siege during assembly. A request for a mix can exceed
the number of remaining slots. A purchase could be for a different
army. Only the actual roster establishes membership.

## Proposed rule

From Renaissance through Industrial, offer the next payment to an
attack that meets all of the following conditions.

* At least 32 soldiers in the town's army and twelve distinct
  available members of this attacking army, none a ranged gun.
* An outstanding request for a specific weapon. Keep the [existing
  limit](../../data/ai/classic_lua/purchasing.lua) of fewer than
  four guns owned, no other gun being made, and at most two such
  payments in an age. Require the ordinary economy, an idle producer,
  room for three units and at least twelve workers.
* No home alarm or immediate threat. The only reason to refuse this
  single purchase must be saving for the next age. Keep other needs,
  including technology upgrades, ahead of the exception.

Apply the usual price. Update the request only after a successful
receipt. Give a paid gun up to one minute to join. Keep the existing
launch rule if the purchase fails. [Tests](../../tools/classic_ai/siege_purchase_tests.lua)
cover those cases and counting members after a conversion.

## How to check

For a targeted check, use the previous forecast comparison and
change only the seat with the gun request. Run six selected games at
`1fd30f7416`. The comparison for release uses `a6b0bbfc83` after
[naval patrols](CLASSIC_NAVAL_SURVIVORS.md). This also keeps looking
through waiting groups if the first has fewer than twelve soldiers.

Play 54401–54424 against `489539aa51` on the same PGO executable,
map and stop rules as the forecast comparison. Use a mirror and
one change per seat on each map. For each changed order look up
the attack that justified the first payment and find the same
group in the control. Report time to march, who actually goes,
gun damage, tower losses, citizens killed, buildings destroyed and
exchange over the next ten minutes **from each departure**.
Check the entire town on a common clock from the first payment.
Include stalled or cancelled groups. Separate armies with a lead
of at least two ages at the payment from the rest. The opponent's
age is for scoring only.

Keep results, citizen deaths, military exchange at face value and
relative to income, and production less growth in stock on the
whole panel. Report both means and medians across maps. A move in
one army's figures alone cannot establish how the game ended.

## Six selected attacks

The [request history](results/classic_pace_cannon_requests.csv)
includes all 195 groups. The gun request flag comes from `fort.mix`
or `fort.pair`. An unchanged plan can have no such trace. The
`pending` count covers unpaid siege jobs at half-minute reviews.
The `iron_reserve` count can include a refusal for **another**
purchase. Use the [paired orders](results/classic_pace_cannon_selected.csv)
to check causation. In all six games the first difference was an
accepted order for a Basilisk or Bombard.

The [departure records](results/classic_pace_cannon_selected_roster.csv)
show all 131 original soldiers kept the same unit IDs and classes.
Each of the five groups that marched also had one gun. The other
group, on 54004, never marched in either version. `overrides`
counts all qualifying payments in the game. One order is enough
to qualify an attack for this comparison.

| Map and seat | Age lead at payment | Change to launch in seconds | Own deaths | Killed by towers | Towers destroyed | Enemy citizens killed | Military exchange |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 54010 / 2 | 2 | +259 | 19 → 0 | 11 → 0 | 0 → 4 | 86 → 11 | 1,440 → 6,820 |
| 54017 / 1 | 3 | 0 | 10 → 1 | 10 → 0 | 2 → 4 | 48 → 28 | 120 → 1,105 |
| 54022 / 2 | 2 | 0 | 23 → 1 | 9 → 0 | 0 → 3 | 5 → 13 | 1,650 → 1,820 |
| 54019 / 1 | 1 | −31 | 17 → 4 | 12 → 2 | 0 → 0 | 33 → 2 | 2,460 → −200 |
| 54023 / 1 | 0 | 0 | 3 → 16 | 3 → 0 | 0 → 0 | 9 → 0 | −240 → 685 |

The three clear age leaders all won both games, finishing 5.0, 11.4
and 39.9 minutes earlier respectively with a cannon. They destroyed
more towers even as the soldiers killed fewer workers. None of the
three closer games finished before the cap, and neither of the two
departures there took down a tower in ten minutes.

[At town level](results/classic_pace_cannon_selected_town.csv),
twenty minutes after paying, four of the five towns still comparable
had greater military strength. Raw military exchange improved 2,883
on average and 4,180 at the median. The cost showed up later.
At the last shared sample the six towns averaged 35 more citizen
combat deaths, median 15.5 more, including 151 more on 54019.
Mean production after changes in stock fell 2.9%. Exchange still
improved in five games at face value and four after adjusting for
income. These maps were selected for a known shortage.

## Independent comparison

In the [72 games](results/classic_pace_cannon_games.csv), 16 of 48
seats changed commands. All 16 first changes coincided with the
accepted payment, one gun in each case. The rule made 26 purchases
in these games including later attacks. All 16 original groups and
their counterparts marched. The [launch records](results/classic_pace_cannon_roster.csv)
share 402 unit IDs, 400 with identical classes. Twelve launches
kept the same time. One left a second earlier. The mean delay was
25.8 seconds and the median was zero, with a maximum of 352.9.

| In the ten minutes after each departure | Original | First cannon |
| --- | ---: | ---: |
| Members at departure | 435 | 434 |
| Ranged siege at departure | 3 | 17 |
| Damage dealt by siege | 5,301 | 100,317 |
| Group members killed | 247 | 215 |
| Of those, killed by towers | 103 | 38 |
| Buildings destroyed | 19 | 85 |
| Of those, towers | 6 | 19 |
| Enemy citizens killed | 180 | 138 |
| Military exchange | −3,095 | +12,965 |

Fourteen groups added a gun. The number of buildings destroyed
rose in ten attacks and fell in none. The number of towers destroyed
rose in six and fell in none. Group military exchange improved
by 1,004 on average and 515 at the median, ten better and five
worse. The comparison includes every group for ten full minutes.
A unit appearing in different kinds of counts still has only one
entry in the departure roster.

Three armies led by at least two ages at payment. Towers taken
rose from two to nine and deaths to towers fell from thirteen to
zero. In the other thirteen fights, towers taken rose from four
to ten and deaths to towers fell from 90 to 38. In these closer
fights, the soldiers killed 114 enemy citizens instead of 167.
They improved military exchange by 10,880 across the thirteen.

### Where the gain went

Use [the same clock for both towns](results/classic_pace_cannon_town.csv)
starting at the first payment in the changed game. Each cell reports
the mean change and median change across the seats still observable
in both games. At forty minutes four comparisons have ended.

| Minutes | Seats | Soldiers | Citizen deaths | Military exchange | Production after stock changes |
| --- | ---: | ---: | ---: | ---: | ---: |
| 10 | 16 | +1.6 / −0.5 | −4.4 / 0 | +1,083 / +1,040 | −124 / −1.5 |
| 20 | 16 | +4.3 / +9 | −5.2 / 0 | +1,664 / +995 | +893 / −28.5 |
| 40 | 12 | −3.6 / +10 | −12 / −3 | −1,160 / −1,863 | +337 / −2,295 |

The [results](results/classic_pace_cannon_outcomes.csv) matched the
control at 150, 210 and 300 minutes. At the cap there were 18 wins,
18 losses and twelve open games. Of the sixteen changed seats,
eight won in both versions. Five won sooner, with a mean change
of −0.86 minutes and median −1.45 across all eight. The other eight
were still open at minute 300. No changed seat was a loss.

On the [whole panel](results/classic_pace_cannon_summary.csv), the
mean change was +764 production after stock changes, +0.7 citizen
deaths, −2.1 military units, −892 military exchange and −1,195
exchange adjusted for relative production after stock changes.
The 24 map medians were zero for those five measures. There is
a real cost in the [long games](results/classic_pace_cannon_effects.csv).
In the eight changed seats that stayed open, the mean raw exchange
fell 7,408, the median fell 5,825 and six did worse. In the eight
changed wins it improved 2,058 on average. This split describes
where the aggregate moved. It cannot predict which town should
buy a gun before the battle.

**Decision.** Use the first cannon allowance by default. It gets a
gun into an existing attack, destroys more towers and keeps more of
the formation alive. Do not expand the allowance on this evidence.
Track the attacks that follow in long games, including their losses
and whether there is an escort left to protect the cannon.
