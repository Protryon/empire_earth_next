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
| Original | 21 | 13 | 11 | +610 | 102 |
| Direct | 15 | 10 | 13 | +1,010 | 108 |
| Hold | 1 | 0 | 1 | −170 | 121 |
| Relay | 2 | 0 | 1 | +540 | 120 |

The [party totals](results/classic_pace_handoff_party.csv) follow the
same 33 even through later assignments, unlike the historical count
above. Kills use the recorded final attacker. That party killed no
workers in the first two minutes. Compare the [route](results/classic_pace_handoff_route.csv),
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
