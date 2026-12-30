# Another tower at a worked metal mine

## What changes

Keep the [first tower](CLASSIC_OUTPOST_TOWERS.md) at a settled, active
gold or iron deposit. Once an ordinary tower request has no location,
look for a mine covered by exactly one tower. The regular search still
gets the first chance to serve another mine, an assigned crew, a gate,
the town or a granary. A request can run out of search budget. A later
attempt might have found a site.

Use the Standard land economy with a Prehistoric start. Require Copper
or later and stone on hand for two towers. Pay for one from the
existing request. Keep the safety, travel and placement checks. Choose
a worked patch at least ten tiles from town with a nearby drop. Require
one of the following before doubling up.

* At least two citizen deaths in the army's current count for that
  nine by nine tile region. The count uses the last hit and resets
  after the army's response threshold.
* At least sixteen tiles from home and a squared distance to the
  nearest known rival town no more than three quarters of the squared
  distance between the two towns. A known town may itself be an outpost.

Try eight positions around the mine, starting toward the likely approach.
Allow the two towers closer together than the usual spacing. Count
foundations with range toward coverage, so there is no need to wait
for a second tower to fire before choosing another site.

## Test specified before 55501–55524

Compare `c5aa7b9c91` with `925fb8e73b` from Prehistoric. Run one
reference mirror and change each seat separately on each new map.
Inspect the first changed command against the first paid order with
`covered=1`. Check whether the new towers get to fire. At the first
reinforced mine in each changed seat, compare crew assignments and
worker deaths within eight tiles against the same place and time in the
reference. Report ten, twenty and forty minutes where observed and the
full remaining common interval. Check losses at other mines, changes of
crew, deliveries and stone use as well.

Count wins and unfinished games at minutes 150, 210 and 300. Compare
through each pair's common sample, including seats with no intervention.
Average seat changes within each map, then show both means and medians,
sensitivity to the best and worst map and the number of maps going each
way. Check surviving workers and army, losses by job, military exchange
at unit cost and adjusted for production less stored wood, food and metal
deliveries and deliveries less the change in stock. Positive local results
still matter if a subsequent engagement costs the town the match.

## Decision

Enable the fallback. The second tower reduced casualties at the mine
during the first forty minutes in both the selected games and the fresh
panel. This is a decision to defend forward ground. There is no measured
overall win gain. The whole-game cost warrants testing whether a town
can finish its other requested towers as well. The stone and priority
checks are in the [placement tests](../../tools/classic_ai/field_tower_tests.lua).

### Three approaches on the same eight seats

Select the most pressured seats from the [Copper games](CLASSIC_COLUMN_READINESS.md).
Rank the sum, over tower orders before minute 180, of nearby deaths
in ten minutes, one point per ten hits and two per alarm. Compare to
`67653402f0` against the same earlier opponent. These are deliberately
difficult assignments. Each comparison stops at its own common sample.

| Rule | Seats with 40 min | Nearby citizen deaths | Of those, miners | Wins / losses / open |
| --- | ---: | ---: | ---: | ---: |
| Reference | | | | 4 / 2 / 2 |
| Redirect a regular tower | 5 | 25 → 10 | 21 → 7 | 3 / 3 / 2 |
| Add a separate order when construction is idle | 2 | 17 → 41 | 7 → 16 | 5 / 2 / 1 |
| Use the existing order after other sites fail | 5 | 21 → 9 | 16 → 5 | 3 / 2 / 3 |

Redirection moved a useful tower on 55203 seat 1. The original
at (65,80) scored 47 hits. The replacement at (47,62) fell within
two minutes. The idle order only intervened three times, starting at
minutes 139, 174 and 239. The fallback kept the original order on
55203. Ten of its eleven fewer miner deaths in the forty-minute
windows came from a single site on 55213. That concentration is why
the second panel matters.

See the [pilot seats](results/classic_pace_second_tower_pilot.csv),
[placements](results/classic_pace_second_tower_pilot_sites.csv),
[nearby events](results/classic_pace_second_tower_pilot_local.csv),
[job losses](results/classic_pace_second_tower_pilot_losses.csv)
and [crew changes](results/classic_pace_second_tower_pilot_crews.csv).

### Fresh local results

All 72 games completed. In 23 of 48 changed-side trials, the first
different command paid for the additional tower. The time and foundation
ID matched in all 23. The other 25 never changed orders or added the
tower. The 23 changes span 18 maps. The median first order came at
minute 105.9. Of 32 additional orders through the paired cutoff, 15
scored a recorded hit and the original foundation IDs scored 383 hits.
This is a lower bound if an upgrade changes the ID.

Follow the first additional tower in each trial. Compare from its order
time in both games. Count deaths within eight tiles of the **mine**.
Average the reported crew over time for each site and then over sites.
Each fixed window needs full observation in both arms. The last row
uses all available time to the paired cutoff.

| Minutes | Sites | Nearby citizen deaths | Of those, miners | Mean assigned crew |
| --- | ---: | ---: | ---: | ---: |
| 10 | 21 | 58 → 63 | 22 → 15 | 5.07 → 4.92 |
| 20 | 21 | 113 → 91 | 32 → 28 | 5.06 → 5.00 |
| 40 | 19 | 126 → 90 | 39 → 21 | 4.98 → 5.15 |
| Remaining | 23 | 315 → 296 | 80 → 78 | 4.76 → 4.71 |

At forty minutes, seven sites lost fewer miners and three lost more.
The largest reduction was eight. Eight sites lost fewer citizens, five
lost more and six tied. During the same windows, miner deaths elsewhere
were 151 → 153. Deaths of all workers elsewhere were 802 → 1,004.
At twenty minutes they had been 553 → 475. The protection observed
near the first mine fades over the remaining game, and there is no
lasting crew increase.

Over the forty-minute windows, orders for other towers fell from 62
to 48 even though total orders rose to 72. Of six ordinary sites more
than eight tiles from the mine ordered in the next five minutes in the
reference, four received an ordinary tower within five tiles by forty
minutes in the new games. Stone stocks averaged 224 less. The number
of age advances was 37 in each arm.

[Check the first orders](results/classic_pace_second_tower_placements.csv),
[follow the sites](results/classic_pace_second_tower_local.csv)
or [compare the rest of town](results/classic_pace_second_tower_other.csv).
In the local table use `n=1` for the first investment. Later sites can
overlap. In the other table `stood` is sampled army size and
`empty_stone` is the fraction of samples below 100 stone.

### Match outcomes and costs

| Minute | Wins / losses / open | Better / tied / worse maps |
| --- | ---: | ---: |
| 150 | 6 / 4 / 38 | 2 / 22 / 0 |
| 210 | 12 / 13 / 23 | 1 / 21 / 2 |
| 300 | 16 / 19 / 13 | 1 / 19 / 4 |

The final map sign test gives p = 0.375. The only win conversion
was 55507 seat 2. On 55501 seat 2 and 55503 seat 1 an open game
became a loss. On 55504 seat 2 and 55519 seat 1 a win became an open
game. Military exchange worsened on all four. None of those four
had fewer age advances or a sampled stone stock below 100 with the
new rule in the first forty minutes. In those windows, nearby deaths
fell on 55501 (12 → 6), rose on 55503 (45 → 56) and stayed at zero on
the other two. The four games do not isolate a single cause.

| Map change, both seats averaged | Mean | Median | Without lowest / highest map |
| --- | ---: | ---: | ---: |
| Workers | −4.3 | 0 | −6.2 / −1.8 |
| Army | −5.4 | −0.5 | −6.1 / −3.9 |
| Citizen deaths | +6.9 | 0 | +0.6 / +13.1 |
| Iron and gold delivered | −437 | −181 | −918 / −26 |
| Food delivered | +581 | 0 | +44 / +1,097 |
| Resources used | −580 | 0 | −1,512 / −13 |
| Military exchange | −1,564 | 0 | −1,907 / −1,135 |
| Income-adjusted exchange | −1,476 | −3.5 | −2,109 / −921 |

Across all paired samples, deaths of miners went from 1,425 to 1,413
and deaths of all citizens from 10,916 to 11,249. Sustained transfers
of a mine crew in our favor fell from 52 to 45 and transfers to the
opponent rose from 52 to 59. A second tower alone does not secure
control of the frontier. Keep testing military support for miners and
the response to hostile towers. Recheck the placement rule when
surplus forest assignments change, since deaths elsewhere include
heavy losses in the woods.

[Games](results/classic_pace_second_tower_games.csv),
[outcomes](results/classic_pace_second_tower_outcomes.csv),
[paired seats](results/classic_pace_second_tower_effects.csv),
[map summaries](results/classic_pace_second_tower_summary.csv),
[deaths by job](results/classic_pace_second_tower_losses.csv),
[marches](results/classic_pace_second_tower_marches.csv),
[claims](results/classic_pace_second_tower_claims.csv)
and [changes of crew](results/classic_pace_second_tower_crews.csv)
give the complete comparison. The release also includes the independent
[port fix](CLASSIC_PORT_CREWS.md), which came after the panel was frozen.
