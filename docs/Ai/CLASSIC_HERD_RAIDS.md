# Bringing hunters back from an outpost raid

Classic can keep sending citizens to an animal after a raiding party
reaches the herd. On 3622 with the experimental spearman opening,
six hunters died at 34–35 minutes. Six more arrived and died at
37–39 minutes. At 44–45 minutes another 12 died within 26 seconds.
Those 12 had received fresh orders at 43–44 minutes. A guard tower
could already make Classic abandon that hunt. A soldier could kill
each successive crew without closing the site.

## Decision in play

The outpost rule at `c16818385b` uses the dispatcher's 16-tile core.
For the regular land economy, remember a visible enemy soldier
damaging a citizen who is targeting an animal outside that core.
If the hunter dies with a recorded killer within five seconds,
give up hunting within 12 tiles of the hit for ten minutes. Check
this both when choosing a new target and for people already chasing
game. The engine can continue a hunt onto the next animal on its own.

Leave the defended core open. Spare its workers even when the circle
around the hit overlaps the town. Farm workers, miners, people inside
buildings and crews beyond the danger area keep their jobs. Conversions
and swaps clear old hits. The original tower response keeps priority.
It still works inside town and from saves without the new flag.
Purchases and military missions are unchanged.

## Who survived the same attack?

The [first returns](results/classic_hunt_outposts.csv) cover 15
comparisons on 13 maps. Nine use the normal opening and six use
[earlier scouting with iron](CLASSIC_OPENING_SURVEY.md#an-earlier-iron-worker).
Two had no qualifying death. One had less than ten minutes left.
The following figures total the 12 complete ten-minute windows.

| Observation | Original | Outpost rule |
| --- | ---: | ---: |
| Deaths among the same 44 workers | 43 | 25 |
| Members making any delivery | 11 | 21 |
| Resources those workers delivered | 210 | 732 |
| Civilian combat deaths while hunting | 99 | 10 |
| All civilian combat deaths | 187 | 158 |
| Food delivered | 28,065 | 28,039 |
| Deliveries excluding all wood | 49,445 | 50,798 |
| Raw military exchange | −1,475 | −280 |
| Lead excluding all wood | −16,265 | −13,064 |

Changing jobs also changes the job recorded on death. Follow the IDs
from the first successful move in each trial in **both** games. The
drop of 89 deaths classified as hunting includes people who stopped
hunting. The same crew lost 18 fewer people. A worker counts as
delivering after a switch to any job.

**The openings differ.** In seven windows with the normal opening
the same 21 workers lost 20 people originally and 12 with the rule.
Town losses fell from 76 to 54 after five minutes, then rose from
90 to 93 at ten and from 120 to 133 at twenty. At ten minutes food
increased 100, deliveries without wood increased 541 and military
exchange improved 2,285. In five complete windows with the alternate
opening, deaths among 23 workers fell from 23 to 13 and town losses
from 97 to 65. The extra survival across the whole town comes from
that second group. These tests selected maps for past losses.

## Why limit the order to outposts?

The first five attacks came from 3617 and 3622 with each opening and
3618 with the alternate one. Compare the ten minutes after the first
qualifying death. Each policy counts the people actually selected
for its first move. For a pause alone track the full recall's IDs.

| Trial | Crew lost before / after | Town lost before / after | Food before / after |
| --- | ---: | ---: | ---: |
| [Pause only](results/classic_hunt_pause.csv) | 22 / 22 | 101 / 83 | 9,946 / 9,579 |
| [Recall and pause](results/classic_hunt_recall.csv) | 22 / 15 | 101 / 63 | 9,946 / 10,132 |
| [Protect the inner 12 tiles](results/classic_hunt_edge.csv) | 18 / 10 | 101 / 59 | 9,946 / 9,628 |
| [Keep active hunters in the core](results/classic_hunt_core.csv) | 16 / 8 | 101 / 76 | 9,946 / 9,937 |
| [Only the first five seconds and six tiles](results/classic_hunt_crew.csv) | 12 / 5 | 101 / 74 | 9,946 / 9,902 |

On the regular 3622 opening a hunter was hit at (71, 45), just over
12 tiles from (70, 33). The 12-tile policy ended with 101 extra
civilian deaths at minute 80. Checking only the current worker's
distance still ordered a return about 15 seconds later, when someone
walked across the boundary. Checking the **source** of danger and
the worker or target against the full core left that game unchanged.

[Follow-up windows](results/classic_hunt_followup.csv) compare the
short move and the longer closure. On the four longer maps, moving
only people within six tiles and five seconds of an outpost loss
saved six of ten crew in the first ten minutes. The longer rule
kept the site clear when other hunters approached. In the
[matched game scores](results/classic_hunt_outcomes.csv) both made
3604 a win. The longer rule won around minute 112, the shorter
one around minute 178.

## Longer effects

Compare the last common sample against the fixed opponent on each
map. Each cell is the mean and median change. Separate the six
alternate openings from the five normal ones in the short tests.
The four long tests all used the current opening. Scores are changes
in the lead, never awards for unused wood.

| Measure | Normal to 80 min | Alternate to 80 min | Normal to 180 min |
| --- | ---: | ---: | ---: |
| Land workers | −3 / −3 | +8.8 / +5 | +21.8 / +22.5 |
| Troops | −0.8 / 0 | −4.3 / −3.5 | +11.5 / +6 |
| Civilian deaths | +5.6 / +3 | −19 / −9.5 | −4.2 / −7.5 |
| Raw military exchange | −202 / 0 | −268 / −320 | −3,204 / −2,962 |
| Income-adjusted exchange excluding stored wood | −62 / 0 | −237 / −253 | −111 / −198 |
| Lead excluding growth in stored wood | −596 / 0 | +1,768 / +809 | +20,081 / +20,682 |
| Lead without any wood | −1,387 / 0 | +1,978 / +1,064 | +18,805 / +21,741 |

The long record changed from one win and one loss to two wins and
one loss. One game still timed out. On 3594 the town lost 93 more
citizens by the common cutoff and collapsed earlier. On 3606 it
lost 95 fewer. The extra win on 3604 cost an additional 9,820 in
raw military exchange. That town could afford the losses and
ended the game with a 31,899 improvement excluding all wood.

## Sixteen further starts

[Whole games](results/classic_hunt_fresh_end.csv) and
[the same workers](results/classic_hunt_fresh_windows.csv) cover
3648–3663. Each pair used the regular opening, the same stock
level and the same opponent. We alternated high and low stocks
and stopped after three game hours. All 16 paired medians are
zero. Only 3654 changed, from a loss at 151 minutes to a timeout.
The aggregate record went from 4 wins, 2 losses and 10 timeouts
to 4 wins, 1 loss and 11 timeouts.

On 3654 the hunting job count was misleading. Deaths on the hunt fell from four
to one, but one of the original nine workers died in control and
four died under recall in the first ten minutes. All nine made a
delivery on both sides, worth 450 and 345. Town deaths rose from
8 to 11, food fell by 1,410 and the lead excluding wood fell by
3,295. By the common cutoff, 59 fewer civilians had died, raw
military exchange had improved by 6,715 and the lead excluding
wood by 10,920. Those later outcomes include all downstream changes.

The means across all 16 were −3.7 civilian deaths, +420 raw and
+402 income-adjusted exchange, +861 lead excluding growth in stored
wood and +683 excluding **all** wood. One game explains the entire
difference. These extra starts establish that this is a rare order.
The decision to keep it rests on the same-worker evidence above,
with a real failure on that additional raid.

## Replay

Use the [opening test setup](CLASSIC_OPENING_SURVEY.md#reproduce-the-opening-tests)
and the frozen PGO simulator at `07865b919c`. Both sides use the
same simulator for this comparison. The separate fix to provide
death tiles to Lua is absent in both. The tested side is seat one
on even seeds, seat two on odd seeds. Use High starts on 3604
and 3631, Low on the others. For 3594, 3598, 3604 and 3606 play
10,800 game seconds. Use 4,800 for the rest.

Start from the Lua at `025a419b87` for `guardbronze`, or the
`twinspear` opening from the iron test. Apply the following
[patches](../../tools/classic_ai/pilots/campaign) in order.
Stop at the named trial. The second label uses the same changes
on the alternate opening.

| Apply | Normal | Alternate |
| --- | --- | --- |
| `hlabel` | `hlabel` | `herdrecall` |
| Add `outerhunt` to `hlabel` only | `outerhunt` | `farhunt` |
| Add `hblock` to `hlabel` only | `hblock` | `huntrest` |
| Add `corehunt` to `hblock` | `corehunt` | `corewild` |
| Add `crewhunt` | `crewhunt` | `crewwild` |
| Add `safeherd` | `safeherd` | `safewild` |
| Add `sentryhunt` | `sentryhunt` | `sentrywild` |

Run [herd_returns.py](../../tools/classic_ai/pilots/recovery/herd_returns.py)
with the runs directory, output file and paired dispatch scores.
For the pause-only comparison supply `--cohorts` with the full
recall results. A matching death and identical previous ticks are
required. The first return within five seconds must have a matching
accepted move, unit count, first member, roster fingerprint and
destination. The windows start at the first herd loss and cover
five, ten and twenty minutes. A blank means the pair ended before
that observation. No move gives an empty crew.

## Death positions in home defense

A separate fix restores a missing input to centralized dispatch.
The home strike check already looked at the dead worker's position.
The Lua event never had coordinates. A mapped death now carries
the owner's last known tile. Missing coordinates remain absent on
older queued events and off-map units. A visible, hostile killer
is still required. This does not reveal hidden enemies. See
[the Lua event contract](AI_LUA_UNITS.md).

For [four paired games](results/classic_dispatch_loss_alerts.csv)
we used the same new profile-guided binary on both sides. The
[control](../../tools/classic_ai/pilots/campaign/tilecontrol.patch)
prevents death events from activating that check, as before.
The [diagnostic](../../tools/classic_ai/pilots/campaign/alarmtrace.patch)
prints the worker and tile when a death is the first qualifying
strike in an update. Apply each separately to 68c59accaf. The
profile data was unchanged and the build used 16 code generation
units for `ee_sim`. There is no build speed comparison here.

* Seeds 3622, 3617, 3638 and 3610 recorded 41, 31, 75 and seven
  such updates. All 154 IDs and tiles matched a previous enemy kill
  of that worker on that seat. The maximum gap was 967 game ms.
  Most refreshed an existing alert.
* On 3622, spearmen killed gold miner 16777221 at (53, 51) at
  1,857,649 ms. At 1,858,048 the dispatcher raised a new hit alert
  and logged a hold for a push. The control had no such alert at
  that instant. The simulation tick hashes still matched through
  the end of the game. A hold does not guarantee a different order.
* Only 3617 changed the scores. Raw military exchange improved 740,
  income-adjusted exchange excluding added wood stock improved 754
  and lead excluding all wood improved 250, with three more civilian
  deaths. Both sides of the comparison had one loss and three
  timeouts. This validates the event plumbing. It cannot establish
  an advantage in win rate.
