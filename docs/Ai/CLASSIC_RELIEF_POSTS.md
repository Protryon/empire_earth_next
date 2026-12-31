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
