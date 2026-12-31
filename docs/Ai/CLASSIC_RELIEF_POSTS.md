# When an order to defend a farm lasts one second

On the [tower replay](CLASSIC_PRESSURE_FINISH.md), a group of 20
received a defense order at (71, 41). After 1.026 seconds the game
restored its original rally point. An engagement was still in
progress, and four citizens died within twelve tiles of the post
in the two minutes after dispatch. This is an order history. It
does not show that the soldiers had time to get there or that
they could have saved all four workers.

## How often does the order change

Screen the 21 completed mirrors of the range study at the time of
selection, seeds 59101–59120 and 59122. Keep the [published safety
checks](CLASSIC_WORKER_RELIEF.md). Of 312 relief assignments, 289
used a formation still waiting for replacements. In 69 of those,
its original rally was restored in under ten seconds. The same
alarm continued at least 26 seconds past the return or was still
active at the end of the observation. The number of nearby civilian
deaths in the next two minutes was positive in 55 of the 69 windows.
A window can include another alarm. These counts measure exposure,
not avoidable losses.

The defender normally acts within twelve tiles of the post. The
dispatch check kept it there only if the latest alarm was within
**six**. Two farms in the same defended area can be farther apart.
A changed alarm can also indicate a more serious attack on the
core, a dangerous route or new tower fire.

## Diagnostic and comparison

Lock all 14 qualifying seats with a short assignment started by
minute 95. Check which condition ended the assignment. Require the
diagnostic run to reproduce all commands and population samples
through minute 105. Keep the original result for every seat, even
if a change moves the first return before the selected one.

Compare `0fb30ca3ee` with `973d991d80` on those seats, with
the same opponent, starts and PGO engine. The rule only keeps a
patrol for a second hit within its existing defense radius. It
does not enlarge that radius or move the post. Keep the checks
for home threats, armed ships, buildings, unsafe routes and the
alarm expiring. Compare the first differing defense decision,
then losses within twelve tiles, losses across the map and the
military cost on both sides over two and ten minutes. Include
the resources used and both measures of exchange at the common
cutoff. Also check whether defending the farm delayed a more
urgent response in the town.

[Screened orders](results/classic_pace_same_post_screen.csv)

## A shorter move before the first hit

For `3a91b2355d`, keep the Copper guard purchase and compare with
`63585860e8`. Freeze 59501–59524 with the same simulator, both
resource settings and a Prehistoric start. Play one reference
mirror and both candidate seats against the reference per map.
Observe through the earlier game end or 300 minutes. Average
paired differences within map before comparing maps. Count all
seats, including ones with no new order.

Use the first advance in each seat as the intervention. Require
the commands and samples before it to match. Compare citizen
deaths within twelve tiles of the original enemy contact, near
the new post, near town and across the map. Check losses and
military exchange at two and ten minutes. Require enough time
in both games to report a window. Include urgent orders that
replace advances and quick returns. Count large army departures
to check whether moving the reserve delays an attack. Also
compare army, income, spending, raw and spending-adjusted exchange
and outcomes at 150, 210 and 300 minutes.

## What made the patrol go back

The 14 diagnostic replays reproduced every command and sample.
Five alarms moved more than six tiles but stayed inside the
twelve-tile guard radius. Two moved farther. Three responses
ended when the route became unsafe and four when another threat
needed attention at home.

Letting a patrol keep its assignment for hits across the entire
guard radius changed six replays. In three the first difference
was at the selected return, in two it came earlier, in one later.
In the three direct comparisons, civilian deaths within twelve
tiles in two minutes rose from eight to ten. Both extra deaths
were in the core on 59102. The military exchange there improved
310, at a cost of leaving citizens exposed.

At the selected return times in all 14 games, ten-minute deaths
near the post rose from 92 to 108, deaths anywhere from 150 to
190, and military exchange fell from −4,985 to −6,570. At the
common endpoint, average spending was down 1,854, with raw exchange
down 60 and adjusted exchange down 405 per seat. Keep the original
six-tile condition.

### How early did the army need to move

On the tower replay with one extra draw, the next hit was at
(77, 42), just **6.08 tiles** from the post. Keeping the order
for 23.6 seconds helped the wider battle. It left the same four
deaths near the post in the next two minutes. A diagnostic replay
matched 7,653 original and 7,777 trial command and sample records
through minute 90. At least 55 seconds before dispatch, 33 visible
armed opponents were already in the area. Six workers each had
at least three of them within ten tiles. Even reaching within six
tiles of the new post took another 11.3 seconds after dispatch.

Of 1,588 land citizen combat deaths in the 21 reference mirrors,
519 of 520 up to a reported town distance of 16 occurred during
an alarm. At a distance of 26–40, **367 of 540** occurred with
no alarm, 304 without one in the preceding minute and 422 with
no nearby soldier. Among the 367 were 122 foragers, 71 iron
miners, 68 stone workers and 26 farmers. This is the alarm at the
time of death. It can turn on at the next player step.

## Move the waiting army first

In Copper or later, look for a group of at least twelve land
soldiers waiting for recruits at home. Keep existing relief,
operations abroad and emergency orders first. Check the closest
visible armed land opponent, between 16 and 32 tiles from town.
Require four opponents together and at least three active
gatherers among the first ten citizens within ten tiles.

Move one waiting group five to eight tiles toward contact. The
town stays inside the group's guard radius. Never route into
known tower or ship fire. Restore the rally if the approach
empties or a closer threat outside the new post's reach needs
help. If a real relief order takes over, retain the original
rally point for the return. The advance itself never declares a
town emergency or takes over purchases.

On the example above, 6,281 commands and samples matched before
the group moved to (68, 36), 124 seconds before its former
dispatch. Ten-minute citizen deaths across the map fell from
17 to five and exchange went from +2,645 to +2,550. **This was
the best of the four draws on that map.** In draw order 0, 1,
5 and 10 the changes in deaths were +3, −12, +5 and zero. Across
both building fights seven of eight replays changed. In those
seven, two-minute deaths rose 25 to 30, ten-minute deaths fell
58 to 47 and ten-minute exchange fell 8,665 to 6,650. These are
two starts with repeated random draws.

### The fourteen selected patrols

Apply the advance from the start of the game on the same 14
seats as the radius check. Use the original six-tile rule.
Eleven games changed. Orders moved before hits on the originally
selected outpost, so measure from the first advance, wherever
it occurs. The table counts only complete windows. One advance
came at minute 102.5.

| After the first advance | 2 minutes, 11 seats | 10 minutes, 10 seats |
| --- | ---: | ---: |
| Citizen deaths within 12 of the first contact | 17 → 17 | 50 → 31 |
| Within 12 of the new post | 3 → 2 | 13 → 5 |
| Town distance up to 12 | 1 → 0 | 2 → 0 |
| Whole map | 18 → 17 | 81 → 50 |
| Military exchange | +3,200 → +3,370 | +1,495 → +2,565 |
| Resources used | 15,311 → 15,676 | 58,169 → 58,135 |

The areas overlap. Across 56 advances the same group received a
relief order 16 times before a recorded return or the cutoff.
Seven of 51 recorded returns were within ten seconds. At the
common endpoint on all 14 seats, the mean change was −7.6
civilian combat deaths (median −2.5), +1.8 troops, −401 spent,
+93 raw exchange and −32 adjusted exchange. This sample was chosen
because of short patrols in the original games. The fresh maps
above test whether this transfers to ordinary play.

[Return reasons](results/classic_pace_patrol_restore.csv) ·
[Alarm coverage](results/classic_pace_patrol_alarm.csv) ·
[Radius timing](results/classic_pace_patrol_radius_pairs.csv) ·
[Radius windows](results/classic_pace_patrol_radius.csv) ·
[Radius replays](results/classic_pace_patrol_farm.csv) ·
[Advance replays](results/classic_pace_patrol_replay_pairs.csv) ·
[Replay windows](results/classic_pace_patrol_replay.csv) ·
[First advances](results/classic_pace_patrol_advance_pairs.csv) ·
[Orders](results/classic_pace_patrol_orders.csv) ·
[Advance windows](results/classic_pace_patrol_advance.csv) ·
[Common endpoints](results/classic_pace_patrol_ends.csv)

## The 24-map check of early staging

In 43 of 48 seats the army tried an advance. Orders and samples
matched through the point before the first advance. In 39 the
first different order or dispatch record came on that very step.
Four groups changed their plan before their first different command.
Measure from the decision in all 43. Both games in each pair ran
for at least another ten minutes.

| Total from the first advance | Two minutes, rally → advance | Ten minutes, rally → advance |
| --- | ---: | ---: |
| Citizen deaths within twelve tiles of first contact | 97 → 89 | 203 → 220 |
| Within twelve tiles of the proposed post | 15 → 14 | 94 → 123 |
| Near home | 3 → 1 | 22 → 35 |
| Anywhere on the map | 121 → 106 | 347 → 362 |
| Enemy citizen deaths | 39 → 32 | 287 → 249 |
| Military losses at base prices | 25,895 → 28,940 | 120,475 → 110,030 |
| Military exchange | −2,840 → −2,005 | −1,735 → −585 |
| Marches of at least twenty troops | 2 → 2 | 15 → 15 |

The three geographic counts overlap. Over two minutes the advantage
near contact persisted after dropping any single map. At ten minutes
the sign reversed there. The difference in total deaths at ten minutes
was sensitive to one map. The mean rose 0.31 per seat and the median
fell 0.25 after averaging within each map and giving unchanged seats
zero change. Dropping any one map put the mean between −0.37 and
+0.76. At 59502 P1 and 59508 P2 civilian losses rose by 32 and 18.

Of 328 advances, 69 led to an explicit relief order for the same
group before the next restoration of the original rally. There were
103 returns within 15 seconds. Two included a relief order. Twenty-two
advances left the destination at least as far from contact as the
soldiers already were. Across the full shared intervals, departures
of twenty or more troops fell from 148 to 144, with 4,768 troops
sent before and 4,487 after.

| At the common endpoint | Mean change | Median change |
| --- | ---: | ---: |
| Land citizen combat deaths | +23.0 | +11.5 |
| Army | +7.3 | +2.8 |
| Metal | −401 | −164 |
| Spending | −287 | −7 |
| Military exchange | −1,506 | −779 |
| Exchange relative to production less stock growth | −970 | −73 |

The candidate recorded 7 wins, 9 losses and 32 open games by 150
minutes. By 210 it was 15, 14 and 19. By 300 it was **21, 20 and
7**, with three positive maps, nineteen ties and two negative maps.
The early response is useful. Keep the existing default while
checking why the protection faded. At the common endpoint the mean
increase in civilian losses and both exchange declines persisted
after removing any single map.

### Keep the post outside pursuit range

On three starts the proposed post was within twelve tiles of the
first enemy. In those three, citizen deaths rose 38 in ten minutes.
In the other forty they fell 23. This split was found after examining
losses. The distance itself has a reason in the game. A guard can
pursue an enemy already within its radius.

Try `866e2e46f1` on those three starts, the two where the proposed
point was farther from the contact, and 59508 P2 as a check on
the other large loss. Use the first 186 minutes of 59502 P1,
59506 P1, 59511 P2, 59513 P2, 59523 P1 and 59508 P2. Require
the new rally to be closer to the enemy than the actual group
center and outside pursuit range of all the visible armed land
opponents. Existing guard and emergency orders still apply.

[Matched records](results/classic_pace_advance_guard_matches.csv) ·
[Advances](results/classic_pace_advance_guard_alarms.csv) ·
[Responses](results/classic_pace_advance_guard_response.csv) ·
[Full windows](results/classic_pace_advance_guard_paired.csv) ·
[Departures](results/classic_pace_advance_guard_marches.csv) ·
[Paired summaries](results/classic_pace_advance_guard_stats.csv) ·
[All games](results/classic_pace_advance_guard_games.csv) ·
[Common endpoints](results/classic_pace_advance_guard_effects.csv) ·
[Map comparisons](results/classic_pace_advance_guard_summary.csv) ·
[Outcomes](results/classic_pace_advance_guard_outcomes.csv)

### Shorter move on six difficult starts

The buffer (`866e2e46f1`) protected some workers in the first two
minutes. It still left the economy exposed. Use the original forward
order time and contact in all three histories, including starts
where the buffer rule declined the move. All six have the full ten
minutes. Sum the counts over the six seats.

| Rule | Civilian losses, 2 min | Within 12 of the contact | Civilian losses, 10 min | Within 12 of the contact | Army after 10 min | Military exchange, 10 min |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Original defense | 22 | 19 | 68 | 55 | 343 | −8,330 |
| Forward | 19 | 16 | 120 | 71 | 344 | −13,505 |
| Buffer | 14 | 11 | 105 | 63 | 295 | −14,460 |

Follow the actual group numbers.

* **59502 P1** moved the first post from (36,48) to (34,48).
  In the original defense the same twelve guards received a relief
  order at 2 seconds and returned to rally at 19. With the buffer,
  group 25 did not get that first relief order. Its next rally was
  at 69 seconds. Civilian losses were 45, 77 and 63 in table order.
* **59508 P2** retained the same forward post in both experiments.
  Group 21 moved toward (53,33) and received relief at (43,42)
  at 28 seconds. At 49 seconds the rally changed to (61,25).
  The next move was toward (62,33) at 80 seconds and a different
  contact at (65,47) at 89 seconds. The original defense sent that
  group to (47,43) at 58 seconds and again to the same front at
  (44,42) at 208 seconds. Civilian losses were 9, 27 and 27.

In these two starts alone the buffer lost 36 extra citizens. Keep
the existing defense. Check the handoff from preparing the reserve
to responding to a real threat. A waiting order can occupy the
group that would otherwise take the next relief order. The order
history shows destinations, without proving arrival.

[Proposed and actual posts](results/classic_pace_buffer_posts.csv) ·
[Orders to the original group](results/classic_pace_buffer_route.csv) ·
[Windows](results/classic_pace_buffer_windows.csv)

The `near_guard` column uses the original forward post for all three
runs. `nearby` uses the contact. Both use twelve tiles. The groups
and starting points come from the original forward trial.
