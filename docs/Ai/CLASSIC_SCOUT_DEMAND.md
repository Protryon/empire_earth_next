# Scouting from open jobs

## Decision

In a [Prehistoric land opening](../../data/ai/classic_lua/spears.lua),
should a town send its next idle worker to look for another food
patch or for iron? The released rule uses the first 2½ minutes, the
eighth and the fifteenth minute, a three-minute wait after a stall
and a gap between orders. An iron job can appear on either side of
those boundaries.

The trial at `fce24ca395` looks for two patches first. A town with an
unfilled iron job, no iron worker and no usable local mine can look
for one. If both food crews are full and cannot grow, check for a
hunt before trying up to two wider searches. Wait for the previous
worker to finish moving, skip the last destination and avoid known
danger. The existing domain, distance and recruitment rules still
apply. A scout order tells us which problem prompted it. It does
not show that the scout found a resource.

## Short comparison

[Sixteen paired openings](results/classic_pace_scouts_selected.csv)
compare the trial with `8597944240` against the same Classic opponent
at `9bd3b9ebf7`. Use the first seat on odd maps and the second on even
ones. The common cutoff is 58 minutes. Inspect the
[orders and deliveries](results/classic_pace_scouts_selected_orders.csv)
alongside the end state. Blank age times mean the event was unobserved
by the cutoff. The reference did not label reasons for scouting.

| Change at the cutoff, mean / median | 54501–08 | 54509–16 | All |
| --- | ---: | ---: | ---: |
| Army | +12.25 / +8.5 | +1.62 / +1 | +6.94 / +6 |
| Workers | +10.88 / +3 | −14.25 / −20.5 | −1.69 / −5.5 |
| Military exchange | +545 / +300 | +306 / +225 | +426 / +275 |

The first eight reached Copper 1.95 minutes sooner on average. On
the second eight, only six pairs both reached Copper and those took
1.18 minutes longer on average. Across all 16, 15 trial towns and
14 references reached Copper. Military exchange improved on 12,
fell on three and tied on one. Seven of the second eight lost ground
on workers. Only two new scouting orders explicitly sought iron.
Most were for forage. The experiment cannot establish a mining gain.

## Fresh comparison specified before starting

Use 54901–54924. Replay `8597944240` against itself and change one
seat at a time, keeping the map and civilizations. Use the same PGO
simulation and 300-minute stop as [town readiness](CLASSIC_TOWN_READINESS.md).
Keep all maps, report both seats and summarize by map. Check the
number of scouts, first iron and gold deliveries, Copper and Bronze
arrival and the fraction reaching each age. Check workers, field
strength and casualties alongside raw exchange and exchange adjusted
for production. Compare food and metal deliveries and resource use
net of stock accumulation. Prefer a repeatable opening improvement
that sustains workers and a field army. Review weaker seats even if
victories improve. A shift in match outcomes alone cannot establish
the value of an individual scouting order.

## Results on the 24 new maps

Keep this trial separate from the default opening. The first iron
deposit came 28 seconds later on average with a median difference
of zero. Only five of 48 towns ordered a search explicitly for iron.
Of 328 scouting orders, 305 sought forage, 14 sought iron and nine
looked for work for a crew. The reference made 332 orders and did
not log a reason. A missing reason is not evidence of a different
intent.

| Through minute 90 or the paired cutoff | Reference | Trial | Mean change on pairs with both observations | Median change |
| --- | ---: | ---: | ---: | ---: |
| First iron | 48 | 48 | +0.47 min | 0 |
| First gold | 48 | 48 | +0.33 min | −0.04 min |
| Stone | 48 | 48 | +0.30 min | +0.11 min |
| Copper | 48 | 47 | −0.38 min | 0 |
| Bronze | 45 | 44 | −0.84 min | −0.82 min |

Iron delivered through minute 20 fell by 6.85 on average and was even
at the median. By minute 40 iron was up 58.58 on average. Forty-two
pairs reached Bronze on both sides in this window. At the later
shared endpoint 46 references and 45 trials had reached Bronze.
For Dark it was 42 and 45. See the [opening receipts](results/classic_pace_scouts_opening.csv)
and [age transitions](results/classic_pace_scouts_ages.csv).

Across the [72 games](results/classic_pace_scouts_games.csv) the changed
seat won 17 times, lost 18 times and was still playing in 13 at
minute 300. There were [five maps ahead, 14 tied and five behind](results/classic_pace_scouts_outcomes.csv).
The [paired observations](results/classic_pace_scouts_effects.csv)
include the three seats where orders stayed the same. Average
the two seat differences on each map before taking the following
[means and medians](results/classic_pace_scouts_summary.csv).

| Change | Mean | Median | Maps higher / lower |
| --- | ---: | ---: | ---: |
| Gold and iron | −156 | +2,298 | 15 / 9 |
| Deliveries less all stock | +693 | +2,843 | 15 / 9 |
| Workers | −2.67 | +14.5 | 13 / 11 |
| Soldiers | +1.15 | +0.25 | 12 / 12 |
| Citizen combat deaths | +11.75 | +26.25 | 14 / 10 |
| Military exchange | +101 | −924 | 10 / 14 |
| Exchange adjusted for production | +251 | +385 | 13 / 11 |

The late metal gains on most maps make the idea worth revisiting.
The opening mechanism was weak. Test an actual shortage of reachable
iron jobs separately from sending a worker for food. A wider search
takes a worker out of production and needs to earn the trip.
