# Recovering a paid age after losing the town

Classic paid for Bronze at 69:38.910 in seat two on map 59631.
The enemy destroyed the researching Town Center 35.102 seconds later.
Another town survived. The research queue had already released its
reservation, but the strategy still believed that the player was
advancing. The remaining towns never tried again. Classic spent
121 more minutes in Copper and lost to a player with gunpowder.

## Decision

`99013d455f` keeps the single unpaid request and checks the live
technology flag for a paid order. The engine disables the age on
payment, including time spent waiting behind another item. When a
town is destroyed the engine releases that order. If the flag opens
again before the age changes, Classic clears the stale state and can
request the advance again. Losing the last producer still releases
the stale state even before another town is ready. The normal purchase
rules apply. No new data has to be present in a save.

In a log, `epoch.advance` marks a request. A successful
`next.cmd research` with the age ID and `first` building ID marks
payment. A matching `cp building.lost` before `epoch to` identifies
a lost producer. `epoch.interrupted` is Classic noticing the
interruption. A new request can succeed only if the player can pay.

## How often it happened

Check both players on 59301–59324, 59401–59424 and 59501–59524
(three games apiece), plus the [release comparison](CLASSIC_RELEASE_CLAIMS.md)
on 59601–59632 (five games apiece). These 376 games contain 5,889
accepted age orders. Of these, 5,854 completed, three lost the
researching building and 32 were still pending at the cutoff. The
longest remaining observation after payment among those 32 was
75.183 seconds. Multiple games replay shared openings, so these
counts describe the sample and include repeated orders.

Replay **all three** losses from Prehistoric with only the retry rule
in the affected seat. Use the same paid PGO simulator, data and
settings as the release comparison. Both 595xx controls used
`63585860e8` against itself. Seat two on 59631 used `2b8e411853`
against `5303cb261f`. The trials applied the fix to the original
policies as `1c6b980988` and `794830e54c`, respectively.

| Seed | Age | Lost at | Noticed after | First changed command at | Result |
| --- | --- | --- | --- | --- | --- |
| 59631 | Bronze | 70:14 | 0.741 s | 70:33 | Paid again at 77:44, arrived at 78:51.743 |
| 59507 | Dark | 107:18 | 0.456 s | 107:25 | Requested again, short of gold |
| 59508 | Industrial | 186:21 | 0.627 s | 186:35 | Requested again, short of both metals |

The first 4,968, 7,555 and 13,111 simulator checksums matched
respectively. Each match extended past the destruction. Checked the
command and sample stream for both players too.

* On 59631 the Bronze order cost 2,640 food, 1,320 gold and 1,320
  iron. At minute 190½ the original controlled zero land workers
  and two troops. The retry reached Industrial with 155 land workers,
  five fishing boats and 76 troops. The original lost at 190:54.
  The retry was still playing at the 196-minute test limit.
* On 59507 the highest half-minute gold reading after losing the
  town was 1,143 against a price of 1,650. The retry lost at
  147:56 and the original at 162:40.
* On 59508 the first sample after the loss had 20,706 food,
  43 gold and 17 iron. Industrial cost 2,376 of each metal.
  The respective peaks after the loss were 103 and 39. The
  retry lost at 202:03 and the original at 206:43.

Keep the correction. Two defeats came earlier and one match was
still open. These outcomes say little about win rate. The direct
test is whether Classic recovers the ability to research an age.
A separate question is whether to choose a more sheltered town in
the first place.

## Reproduction

Run [the Lua checks](../../tools/classic_ai/epoch_request_tests.lua)
for an unpaid request, a mixed queue, a surviving Capitol and complete
loss of production. The [advance report](../../tools/classic_ai/advance_orders.py)
accepts `--payments` with the usual run tree, panel and output path.
It uses standard age IDs 1–14. A blank completion time is censored
unless the log identifies a loss. Each successful retry has its own
row. See the [reader tests](../../tools/classic_ai/advance_orders_tests.py).

[All maps](results/classic_pace_advance_audit.csv) ·
[Losses and command comparisons](results/classic_pace_advance_cases.csv) ·
[Individual orders](results/classic_pace_advance_orders.csv) ·
[Five-minute samples and last common sample](results/classic_pace_advance_samples.csv).
Times in the tables are simulator milliseconds. The result number
is the winning seat. Stock order is food, wood, stone, gold and iron.

## Avoiding the second bill

The original producer was already damaged and under enemy influence
in all three interruptions. In each case an intact idle core town was
available. `85107c3cb5` checks these conditions at payment. Keep the
normal producer when it has full health or no nearby threat. Otherwise
look through completed Town Centers and Capitols for an intact idle
site inside the core without enemy influence. If there is none, issue
the original order immediately. Use the existing enemy reports or fog
memory for the player's settings. The retry remains useful if danger
arrives later.

| Map | Age | Old location and health | New location | Paid | Reached | Old town fell this long before completion |
| --- | --- | --- | --- | --- | --- | ---: |
| 59631 | Bronze | (48,46) 1,955/4,000 | (32,55) | 69:38.910 | 70:46.445 | 32.433 s |
| 59507 | Dark | (58,41) 3,840/6,000 | (27,53) | 106:22.691 | 107:32.801 | 14.136 s |
| 59508 | Industrial | (54,31) 7,432/10,000 | (71,28) | 185:04.343 | 186:24.428 | 2.736 s |

First change only the order for the affected age. Then replay with
the rule enabled throughout, using the earlier policies and retry
above. In both passes, 4,940, 7,564 and 13,098 simulation checksums
agreed respectively. The first difference in the command and sample
log was the selected producer. Time, research ID, acceptance and
balances all matched. All three advances finished on the original
payment. On 59631 this saved 485.298 seconds relative to the retry.

In the full replays 59631 remained open at minute 196. The other two
players still lost, at 152:03 and 201:30, earlier than the original
162:40 and 206:43. These are three selected orders. The evidence is
that the change protected those investments. A broader preference for
the core changed two games as early as Copper, before any of the
failures. We left that version out.

See [the three comparisons](results/classic_pace_advance_choice.csv)
and [the towns available at payment](results/classic_pace_advance_sites.csv).
The `isolate` rows switch the site only for the affected age, `full`
uses the default rule and `broad` includes the two exploratory games.
The loss timestamps in the comparison refer to the original games.
