# Recovering a paid age after losing the town

Classic paid for Bronze at 69:38.910 in seat two on map 59631.
The enemy destroyed the researching Town Center 35.102 seconds later.
Another town survived. The research queue had already released its
reservation, but the strategy still believed that the player was
advancing. The remaining towns never tried again. Classic spent
121 more minutes in Copper and lost to a player with gunpowder.

## Decision

`99013d455f` keeps the single unpaid request and checks the live
technology flag for a paid order. A producer loss can reopen the
flag. [A later correction](#when-permission-reopens-during-research)
checks all surviving town queues before requesting a replacement.
Losing the last producer still releases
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

## When permission reopens during research

On map 60503 the age permission reopened while a town still had the
paid order. There was no second payment. The same order completed.
An unpaid replacement remained at the front of the research queue,
so the AI kept losing track of which age it was saving for.

| Seat one, high resources | Game time |
| --- | ---: |
| Paid for the first Atomic Age at 16777594 | 240:04.472 |
| Issued garrison orders to that town for five and then two citizens | 240:04.472 and 240:06.524 |
| Reported an interruption and ordered that age again | 240:07.550 |
| Reached the first Atomic Age | 241:27.122 |
| Requested the World War II age | 243:28.646 |
| Mistook that request for another interruption | 243:29.672 |

The [timeline](results/classic_pace_advance_retry_steps.csv) puts
the garrison orders in the same window. It does not establish what
reopened the flag. Each new age request added its cost to the AI's
demand calculation. The original game logged **3,028 requests and
one payment** for World War II and then 133 requests without a
payment for Modern. See [requests, payments and arrivals](results/classic_pace_advance_retry_progress.csv).

At 286:54.068 the [diagnostic run](results/classic_pace_advance_retry_cost.csv)
saw 2,547 entries in the age-ten list. From the first entry to the
end of research the count rose from 802,771 to 1,976,871 instructions
out of two million. The budget expired later in the turn. The
instrumented run matches commands and samples until 291:36.308.
Ignore its later outcome.

### Correction in d06be52c8a

On a reopened permission check both the current production and
waiting queue of every Town Center and Capitol. If any still holds
the paid advance, leave it alone. If the original town is lost and
no other queue has the order, retry normally. A second request
for the same pending age cannot add another bill.

If a save contains obsolete or duplicate age requests, remove the
unpaid copies from the front of the corresponding lists and reverse
only their recorded needs. Keep one copy of a future advance and
preserve the order of the other technologies. No stockpile refund
or change to a paid queue. Look for `epoch.retired` in the log.
[Regression cases](../../tools/classic_ai/epoch_request_tests.lua)
cover permission reopening with active or queued research, a real
producer loss, and 2,547 copies ahead of ordinary technologies.

### Isolated replay

Run 60503 in seat one on the same PGO simulator and data as the
[training site trial](CLASSIC_TRAINER_APPROACH.md). The original
`yards1455` and the port correction `ports1547` agreed on all
21,096 checks. The latter used `a464b0efb3` against `8ea4fa8605`.
Add the production check and retirement of completed requests to
seat one (`28b276bebd`, `quickage1621`). The release also handles a
duplicate pending age when there is no older request. That case was
tested separately. The [paired checks](results/classic_pace_advance_retry_replay.csv)
match 16,869 state checks and 27,195 commands and samples before
the first change at 240:08.576.

| Through minute 300 | Previous | Corrected |
| --- | ---: | ---: |
| Paid first Atomic Age | 240:04.472 | 240:04.472 |
| Reached World War II | 296:29.580 | 258:36.599 |
| Reached Modern | — | 276:40.511 |
| Reached Digital | — | 299:21.780 |
| Turns cut short | 13 | 0 |
| Land workers | 104 | 93 |
| Army | 64 | 9 |

Both games hit the time limit. [Five-minute samples for both seats](results/classic_pace_advance_retry_town.csv)
show the later military cost. Restoring one bill per age and
keeping turns within budget are the reasons for the correction.
This pair cannot show that earlier advancement alone makes the AI
stronger. Keep the affected block separate from the original score.
