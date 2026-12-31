# Staffing a mine under a friendly tower

The warning that closes a mine to new workers can come from a
distant enemy in the same region. At home that can leave a mine
empty while its tower has no one to shoot. This is separate from
[bringing spare workers to a drop-off](CLASSIC_MINE_CREWS.md).

## Decision

From Copper through Industrial, allow a regional warning to yield
to a local check at an **active gold or iron mine**. Keep the
exception within 18 tiles of town in the regular land strategy
that hires for specific jobs. Require a completed armed tower
whose actual range covers the mine. Keep it closed after a
recent strike or a known hostile tower loss. Reject an armed
contact within ten tiles or within its estimated range plus two,
whichever is farther. Use the same contact reports as dispatch.

Apply the decision to resource demand, job openings and the target
search. Check the walk from the individual worker as before.
`metal.resume` logs the worker, patch and covering tower on an
accepted order. It does not claim the worker arrived. The
[dispatch tests](../../tools/classic_ai/dispatch_tests.lua) cover
the boundaries and a safe mine with a dangerous approach.

## Fresh comparison

Freeze `17fbd6a950` against `a171b22889` for 61501–61524. Start
both players in Prehistoric with ordinary Classic permissions.
Repeat Low, Low, High, High from the first seed. Play the
previous policy against itself and replace one seat at a time.
Stop at defeat or minute 300. Publish interrupted maps separately.
Use the last common sample per seat, then average the two seat
changes per map. Keep mean and median, signs, wins and unfinished
games. Count paid metal, wood left in stock, surviving workers,
army size, citizen deaths by job, raw and income-adjusted
military exchange. Follow the workers in the order log through
their first deliveries and deaths.

The main question is whether more metal reaches the bank in
ordinary games without a recurring loss of home workers.
Compare miner deaths separately even if total worker losses fall.

## Selecting twelve tests

Use the substitutions from the
[recall](CLASSIC_ALARM_RECALL.md),
[combined release](CLASSIC_RELEASE_COLUMNS.md) and
[mining tool](CLASSIC_BRONZE_TOOLS.md) comparisons available
when selecting cases. Inspect the mine reports between minutes
50 and 135. Require a gold or iron mine within 18 tiles of
town, zero workers, the enemy warning and a covering tower.
In the same half-minute require the opponent to report zero
workers and no tower coverage at that patch. The last check is
only for selecting logs. The player never receives it.

Take the four seat substitutions with the most qualifying reports
in each comparison. This selects long interruptions, including
towns already losing badly. Do not treat the three sets as a
random sample of starts.

| Starts | Reference | First test | With accepted order logging |
| --- | --- | --- | --- |
| 60901, 60908, 60909, 60912 | `844b774adb` | `825a1e2797` | `3ead602162` |
| 61002, 61007, 61016, 61020 | `3098eb7f38` | `825a1e2797` | `3ead602162` |
| 61102, 61104, 61107, 61111 | `c0416bb97a` | `397724083b` | `a75cb14616` |

The first two references have identical playing scripts, with
different opponents. Keep the opponent and player seat fixed
within each pair. The [logging replays](results/classic_pace_guarded_replays.csv)
matched all 109,720 state checks and 161,694 commands and samples
from the first tests. The extra logging separates asking about
capacity from actually assigning a worker.

[Eligible starts](results/classic_pace_guarded_selection.csv) ·
[First differences](results/classic_pace_guarded_checks.csv) ·
[Local checks](results/classic_pace_guarded_triggers.csv)

## Where the metal came from

From the sample before the first changed command or sample until
the last shared sample at or before minute 135, credited metal
increased by 44,459. The 57 mines considered for the exception
accounted for 36,680 of that increase. Using only loads after
the first of an uninterrupted mining assignment gives a similar
increase. The first load can include material already carried. These are
receipts by all crews at those sites, including workers already
there when the test started.

| Measure | Total before | Total with exception | Median change | Higher / lower |
| --- | ---: | ---: | ---: | ---: |
| Metal at the 57 sites | 142,031 | 178,711 | +2,304.5 | 10 / 2 |
| All metal | 182,664 | 227,123 | +3,643 | 10 / 2 |
| Income across all resources | 804,375 | 929,676 | +6,140 | 8 / 4 |
| Wood stock growth | 77,046 | 94,005 | −183 | 5 / 7 |
| Spending including existing stock | 591,208 | 672,603 | +4,850.5 | 9 / 3 |
| Own military losses at list price | 230,545 | 252,590 | +3,562.5 | 7 / 5 |
| Raw military exchange | −77,200 | −88,005 | +22.5 | 6 / 6 |
| Exchange adjusted for income | −194,792 | −181,799 | +1,708 | 7 / 5 |

Use the [exchange calculation](../../tools/classic_ai/exchange.py)
for both players over the same interval. Here spending is deposits
minus the change in stock, which includes consuming earlier
savings. The primary result is the change in actual metal
delivered. Much of the aggregate income increase came from
60908 and 60909. Even after dropping both, ten games gained
23,487 metal in total and eight gained individually.

[Receipts by mine](results/classic_pace_guarded_mine.csv) ·
[Matched games](results/classic_pace_guarded_jobs.csv) ·
[All distributions](results/classic_pace_guarded_measures.csv) ·
[First 30 minutes](results/classic_pace_guarded_windows.csv) ·
[Both economies and forces](results/classic_pace_guarded_effects.csv)

## Who died

Count enemy kills of land workers between the first difference
and the common cutoff. Exclude garrison transfers and deliberate
deletions. Count the reported job at the hit. Track actual
positions separately, since a worker can change jobs or come
under attack on the road.

| Workers lost | Before | With exception |
| --- | ---: | ---: |
| Gold and iron | 200 | 258 |
| Wood | 726 | 507 |
| Farm | 434 | 398 |
| All jobs | 2,125 | 1,681 |
| Within five tiles of any of the 57 sites | 745 | 471 |
| Within five tiles of a site they were ordered to work after the change | 187 | 159 |
| Within a minute of their first assignment at one of these sites | 12 | 18 |

The last three rows overlap. The drop of 444 deaths includes a
reduction of 368 on 60908 and 60909 alone. Eight games improved.
The increase in metal worker deaths is real even as overall
worker losses fell.

* On 61102, deaths rose by 85. Farm losses rose by 43, wood by
  15 and mining by 24. Of the workers ordered to one of the four
  sites after the first difference, two died close to that site
  in each version. Both first assignments under the exception
  with five minutes of follow-up delivered metal and survived
  those five minutes.
* On 61104, deaths rose by 31. Thirteen of 17 new workers
  delivered and all survived at least five minutes. The affected
  mines earned 25 less, against a loss of 2,235 metal overall.
* On 61107 the local danger was immediate. Eight of 16 new
  workers died within five minutes. Six died close to the mine.
  At 104:35 the AI sent ten workers to two sites in one review.
  The defense log showed an active home alarm. The nearest sample
  showed a single soldier, 14 fishing boats and only 22 food. The towers were still armed.

### First accepted orders

Count each worker once at the first order explicitly logged under
the exception. Of 161 workers, 152 had five minutes of follow-up.
Of these 152, 77 delivered at that mine, 24 made deliveries after a first load
and 30 died. Twenty-eight died without delivering at that mine.
Thirteen died within five tiles of it. Sending an order is a poor
proxy for a productive job. On 61016 all seven were told to stop
within 31 seconds and none delivered there during those five minutes.

[Positions and jobs](results/classic_pace_guarded_hits.csv) ·
[Individual assignments](results/classic_pace_guarded_delivery.csv) ·
[Worker outcomes](results/classic_pace_guarded_workers.csv)

The `300` rows in the pilot tables denote the available end,
which was at most 135 minutes. The worker follow-up uses the trial's
own log. Its five-minute cases all end by the paired cutoff.
