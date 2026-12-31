# Where the soldiers went after retreating

A raid can end while its troops are still fighting. The old field
`army.raid done ... back` counts survivors in the group at the handoff.
They can be a full march from town. The commander can leave a move
toward the next waypoint in place, and another group can recruit those
soldiers immediately.

## Yellow in game eight

At **84:13.007**, Yellow released 26 of the 27 members of party 25.
The retreat had lasted 10.260 seconds. Red killed six of those 26
within 42 seconds, three with towers and three with bowmen. All six
had an attack goal. Eighteen moved on to another raid within two
minutes. The deaths were expensive even in a game Yellow won.

Across the [two computer players](results/classic_pace_handoff_game8.csv),
Yellow released 244 survivors in 14 groups. Seven died to enemies in
the next two minutes before joining another raid. Red released 103
in seven groups and lost none under that definition. Most of Yellow's
observed losses after release belonged to one engagement. These totals
count assignments, so a survivor can appear multiple times.

## How common was this?

Take the [release comparison](CLASSIC_RELEASE_CLAIMS.md), maps
59601–59632. Follow the seat running `2b8e411853` in each of the 64
games against `5303cb261f`. Keep all games. For each handoff after
an escape order, reconstruct the party from the units sent, ID changes
on upgrades and deaths. Follow surviving IDs through the next 120
seconds. A new raid ends the observation of that soldier. Track other
observed assignments separately. Measure deaths due to opponents,
including the first minute, tower kills and the soldier's current goal.

| Retreat before release | Groups | Tracked | Killed in 60 s | Killed in 120 s | By towers | Joined another raid |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Under one minute | 766 | 14,438 | 211 | 505 | 69 | 7,879 |
| At least one minute, Stone or Copper | 104 | 912 | 196 | 218 | 1 | 430 |
| At least one minute, Bronze or later | 80 | 1,542 | 71 | 97 | 1 | 769 |
| Total | 950 | 16,892 | 478 | 820 | 71 | 9,078 |

All 950 [observations](results/classic_pace_handoff_releases.csv)
had two minutes of follow-up. Deaths came from 224 groups. Of the
820 deaths, 780 soldiers were attacking and 42 had another visible
assignment outside a raid. Combat goals alone cannot tell us if the
soldier was pursuing an exposed worker, defending the town or caught
in the open. Treat the 820 as a count of events to inspect. A sensible
withdrawal may have to sacrifice troops or give up kills.

The controller reported 16,870 units. The historical rosters disagree
with its counts in 24 groups. Excluding them leaves 793 deaths out
of 16,476 tracked. The last sampled group position was available in
680 groups. Of those, 638 were over 14 tiles from their retreat target
at that sample. The last sample can precede the actual handoff.

## Checking future playtests

With `59c78956c2`, the [commander](../../data/ai/classic_lua/army.lua)
records the IDs still assigned, its group center and the retreat target
immediately before disbanding. The [reader](../../tools/classic_ai/pilots/recovery/released_raids.py)
uses the recorded roster when present. It checks the count and chunk
boundaries and keeps the inferred count for comparison. Older logs
still work. Distances use the commander's most recent center and can
hide a dispersed group. A blank distance means no position was logged.

```sh
python3 tools/classic_ai/pilots/recovery/released_raids.py ~/game-8.log 3
```

Replay seat one of 60410 to its natural end (98:33.581) and seat two
of 60401 through minute 105 against the same opponent. The reference
is the mirror of `caeb469a24` with the same gameplay scripts as
`4172774100`. All 14,320 simulation checksums and 19,049 commands and
samples [matched](results/classic_pace_handoff_replays.csv).
All 19 [recorded rosters](results/classic_pace_handoff_recorded.csv)
agreed with the inferred counts and subsequent casualties. They
covered 311 handoffs. The new center can differ from the last sample.

## Which orders should survive a handoff?

Use the [early Pikeman trial](CLASSIC_BOW_LINES.md) on 59632, seat
one. This is a deliberately selected failure. Follow party 25, which
sent 38 soldiers without a gun at 111:50.498. At 114:58.748, the last
move covered the next leg to (70,34). Home was (69,79). At 115:00.308
the commander disbanded the 33 survivors after 61.56 seconds in
retreat. The median soldier was still 50 tiles from home. Just over
ten seconds later, 18 were attacking.

Vary only that handoff. The [traced original](results/classic_pace_handoff_proof.csv)
matched 9,281 checksums and 15,470 commands and samples. All three
variations shared the first 8,088 checksums and 10,870 records with
it and first changed a command at release.

* **Original** leaves the last move in place.
* **Direct** issues one forced move to the town, then releases the group.
* **Hold** keeps command of the retreat until the center is within
  14 tiles of home or has no armed contact within 12 tiles. End the
  hold after three minutes of retreat at most.
* **Relay** does the same while allowing a fresh raid to launch.
  A new party of 23 left in 5.13 seconds. None of the original
  party joined it. Hold delayed the next raid until 76.95 seconds.

| Order | Party lost in 2 min | By towers | Kills by party | Whole army exchange | Surviving troops |
| --- | ---: | ---: | ---: | ---: | ---: |
| Original | 21 | 13 | 15 | +610 | 102 |
| Direct | 15 | 10 | 15 | +1,010 | 108 |
| Hold | 1 | 0 | 1 | −170 | 121 |
| Relay | 2 | 0 | 1 | +540 | 120 |

The [party totals](results/classic_pace_handoff_party.csv) follow the
same 33 even through later assignments, unlike the historical count
above. The first version missed worker kills because worker death
records lack the last attacker ID. For those records match the exact
victim to the last hit on the same simulation tick, require an enemy
kill and exclude workers removed off the map. For combat units use
the recorded final attacker. Of the first 15 kills, four were workers
under Original and two under Direct. Neither Hold nor Relay killed a
worker in those two minutes. Compare the [route](results/classic_pace_handoff_route.csv),
[member observations](results/classic_pace_handoff_members.csv)
and [orders](results/classic_pace_handoff_orders.csv) to see when
control changed.

| After ten minutes | Workers lost / killed | Friendly / enemy income | Military exchange | Income edge plus exchange | Troops |
| --- | ---: | ---: | ---: | ---: | ---: |
| Original | 1 / 19 | 18,388 / 11,414 | +1,645 | +8,619 | 126 |
| Direct | 0 / 25 | 18,546 / 10,992 | +1,930 | +9,484 | 126 |
| Hold | 2 / 4 | 18,252 / 11,957 | +485 | +6,780 | 116 |
| Relay | 0 / 10 | 18,186 / 12,104 | −680 | +5,402 | 146 |

The [whole-army table](results/classic_pace_handoff_armies.csv)
uses common samples for deposits, including stored wood. Exchange
is the list price of military casualties inflicted less the price
of those suffered. The table keeps both the raw and production-adjusted
values. A difference in gross production plus exchange omits spending,
civilian replacement and buildings. The row marked 300 is the last
common observation, here about 17 minutes after release.

In this case keeping the veterans together saved more of them at
first. A single move also preserved pressure. The relay fielded the
largest army after ten minutes but inflicted less damage. Test these
goals independently on other maps before choosing a default.

## When a party reaches its last target

The first report followed only parties with an escape order. A land
raid can also reach the last known position and fail to find another
target. The group reports `arrived`, then `army.raid done` reports
`why=nowhere task=raid`. This handoff stops the survivors where they
are. They can acquire nearby targets or take orders from another
commander. Reaching this state says nothing about proximity to home.

### Four examples from game eight

| Player and party | Age | Released | Lost | Killed by towers | Sent on another raid |
| --- | --- | ---: | ---: | ---: | ---: |
| Yellow 11 | Copper | 15 | 4 | 4 | 10 |
| Yellow 18 | Bronze | 13 | 1 | 0 | 12 |
| Red 17 | Copper | 22 | 1 | 1 | 21 |
| Red 33 | Dark | 14 | 4 | 3 | 0 |

All four deaths in Yellow’s party 11 came in the first minute after
the handoff at 51:54.367. In [all 26 handoffs](results/classic_pace_objectives_game8.csv)
the earlier 21 withdrawals are unchanged. The other five include
the four parties above and a Red party that fell below a third of
departure strength. Each loss is an enemy kill within two minutes
and before a new raid assignment. A different assignment such as a
push is flagged separately. An individual can survive several parties.

### Same 64 games

| Task and reported reason | Parties | Survivors tracked | Lost | To towers | Lost within a minute |
| --- | ---: | ---: | ---: | ---: | ---: |
| Retreat, fled | 950 | 16,892 | 820 | 71 | 478 |
| Raid, nowhere | 109 | 2,427 | 465 | 181 | 367 |
| Raid, spent | 43 | 205 | 155 | 3 | 137 |
| Raid, time | 29 | 517 | 46 | 14 | 22 |
| Defend, fled | 182 | 3,381 | 421 | 15 | 224 |
| Defend, defended | 31 | 648 | 130 | 6 | 101 |

Check both task and reason. Arriving back at a rally can change
the task from retreat to defend before the group is released. The
word `fled` alone would mix those groups together.

Count only complete two-minute windows with roster size equal to the
reported survivor count and the last-target subset still loses
440 of 2,167, including 166 to towers. The corresponding retreat
subset loses 793 of 16,476. The encounters differ in distance,
composition and opposition. This comparison helps choose what to
replay. It cannot tell us how many deaths a new order would prevent.

`b61335e8de` adds `--all-handoffs` to the reader. The ordinary report
still returns the original 950 rows, checked field by field. Combine
those rows with the [other handoffs](results/classic_pace_objectives_remaining.csv).
The [totals](results/classic_pace_objectives_totals.csv) include both samples.
With `17645446e8`, live parties report surviving IDs at every handoff
and the rally used for the distance calculation. Old logs without
the recorded roster use the departure list, upgrades and deaths.

### First test

On each seat in the earlier sample take the first Copper or later
last-target handoff. Include every such first event before minute 80
regardless of losses. This gives eight games on 59601, 59603, 59606,
59609, 59613, 59619, 59622 and 59628. Replay to minute 90. In
`55b0a1081f`, a surviving party more than a movement leg from its
home rally starts a normal retreat. Check the next two and ten
minutes for casualties, tower kills, incoming production, replacement
costs and follow-up attacks. Keep the earlier experiment with
persistent enemy contact separate.

## Breaking contact on other maps

Take 12 selected games from the same 64. Use `2b8e411853` against
`5303cb261f`, changing the former in its original seat. Stop eight
early probes at minute 65 and the four later probes at minute 120.
The [trigger table](results/classic_pace_break_contact_triggers.csv)
includes all 12 for each policy. Two games in each set have no change
by the limit. At the first intervention in the other ten the parties
match in both games of each pair. There is no earlier change in the
command or population record.

* **Hold** (`51f48ecad4`) takes effect when the usual minute of
  retreat has elapsed, the party is more than 14 tiles from its rally
  and an armed enemy is within 12 tiles of its center. Order the
  rally directly. Keep the group until contact breaks, it comes
  within a leg of home or the total retreat takes three minutes.
  The next raid cooldown still starts on the first retreat order.
* **Direct** (`bf35ca3f4e`) gives one final move to the members
  available to take orders, then releases the group. The trigger
  records the number ordered. Follow everyone still assigned.
  On 59619 P2 Direct first acts later than Hold. Hence the two
  different control totals. Dropping that game leaves Hold ahead
  by 2,085 and Direct by 2,960 in ten-minute military exchange.

### What happened to the original party?

| Ten first interventions | Members | Dead at 2 min | Dead at 10 min | Reused by 10 min | Dead after reuse | Kills by 10 min |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Hold control | 89 | 49 | 52 | 35 | 3 | 40 |
| Hold | 89 | 24 | 60 | 56 | 32 | 62 |
| Direct control | 91 | 51 | 54 | 35 | 3 | 39 |
| Direct | 91 | 44 | 68 | 40 | 21 | 42 |

The [member results](results/classic_pace_break_contact_members.csv)
continue through later raids, unlike the original handoff report.
[Reassignment](results/classic_pace_break_contact_reuse.csv) explains
the change in direction. With Hold, 28 soldiers died before assignment
to another raid, down from 49. Fourteen died while their commander
was still trying to get them home. Sixteen of the 17 tower deaths
occurred after another raid assignment. On 59608 alone, eleven veterans
died to towers after party 22 ran out of targets. See [each loss and
the most recent party](results/classic_pace_break_contact_losses.csv).

### Whole force

| Ten minutes after contact | Own / enemy worker deaths | Military exchange | Economic adjustment applied | Troops |
| --- | ---: | ---: | ---: | ---: |
| Hold control | 47 / 26 | −1,230 | −438 | 313 |
| Hold | 48 / 37 | +1,095 | +2,131 | 308 |
| Direct control | 42 / 26 | −1,460 | −558 | 312 |
| Direct | 62 / 20 | +1,440 | +2,437 | 284 |

The [whole force results](results/classic_pace_break_contact_armies.csv)
include other groups, income, metal, wood stock growth, spending and
the economic adjustment using each side's production over the same
interval. Hold improved raw and adjusted exchange in eight of ten
pairs. Mean / median changes were +233 / +270 raw and +257 / +402
adjusted. Direct improved six raw exchanges and five adjusted ones.
It cost twenty additional workers in ten minutes. For both policies,
row 300 denotes the last common observation, 23 to 53 minutes after
the first intervention.

At the common end Hold improved military exchange in seven games,
but killed 149 fewer workers in total. On 59608 the enemy lost 210
workers in the original and 46 with Hold. Holding party 20 delayed
the next raid by 30.645 seconds. The much longer pause came after
party 22. The pool reported 13 available against a requirement of
16 even with 61 total military. A separate attack request was
accumulating a force of its own.

The [unrestricted Direct rerun](results/classic_pace_break_contact_unrestricted.csv)
on 59632 (`7009bfee9f` against the original Pikeman trial) first
changed an earlier raid at 98:04.568. Through minute 132 it improved
exchange by 2,245 but fielded 34 fewer troops and killed 14 fewer
workers. The single-handoff improvement did not generalize cleanly.

### Independent test

Take Hold forward as `33198034a5` against `a464b0efb3` on Low seeds
60601–60624. Keep a previous-policy mirror, both seats, natural ends
or minute 300 and the same [PGO setup](CLASSIC_RELEASE_CLAIMS.md).
Count untouched seats in the overall comparison. At the first trigger
verify the common roster, compare losses before the next assignment
and total losses at two and ten minutes, then check worker losses,
both exchange measures and the delay to the next attack. Keep the
last-target experiment out of this comparison.

## Verifying the additional rosters

Replay the trainer trial with `e3abb09719` and the added logging
(`463515b740`) through minute 96. Use 60501 in seat one and 60502 and
60513 in seat two. All 20,265 checks, 22,683 commands and 1,158
population samples [agree](results/classic_pace_objectives_replays.csv).
The report matches all 41 groups and release times. The eleven
[additional handoffs](results/classic_pace_objectives_observed.csv)
include a case where the old reconstruction missed a survivor. Party
34 on 60501 released 25 soldiers, one more than inferred. All eleven
casualty totals agree in these three replays. Use the explicit lists
when available and keep the source column for older logs.

### Resource settings in the independent comparison

The plan above specifies **Low** for every seed. The first run
used the usual mixed preset. Seeds with remainder 0 or 3 modulo
four started on High in all three games. Preserve those records.
Treat that 12 Low / 12 High comparison as supplementary. Any
interrupted maps and their repairs remain separate, including
[60603 on High](CLASSIC_TURN_BUDGET.md#replaying-the-four-interrupted-maps).
This discrepancy was identified after results from 18 maps,
including one interrupted map, were available.

Complete the stated Low comparison with the original 12 Low
maps and all 12 missing Low maps. Run the missing 36 games on
60603–04, 60607–08, 60611–12, 60615–16, 60619–20 and 60623–24.
Change only starting resources. Keep the same scripts,
seat order, engine and end conditions. These two comparisons
share 12 maps exactly and use the same seeds on the rest.
Never pool them as independent trials.

For a single preset, pass `--resources low` or `--resources high`
to the [panel reader](../../tools/classic_ai/release_panel.py)
when scoring the games. The reader verifies the starting bank
and checks the declared preset against the saved settings. With
no option it still requires the mixed schedule. On the first
run, requesting Low accepted all three games on 60601 and
rejected 60607. This check uses the games themselves, before
writing a score table.
