# Keeping Classic orders moving

Follow-up to [Game 6](CLASSIC_GAME_6.md). The next change brings
[Classic purchasing](CLASSIC_PURCHASING.md) under one player strategy.
The [per-seat records](results/classic_strategy_dispatch.csv)
include both sides of each comparison, at the same sample within a pair.
The recorded outcomes use the actual final ticks.

The later [raid response study](CLASSIC_RAID_RESPONSE.md) shows
when a recalled party can intercept an attack at the alarm and
how guards avoid pursuit under hostile towers.

## The first 16 maps

The Game 6 defaults (`global`, b0f0bf97ee) played against the earlier
Classic policy (a45d2e32fc) on seeds 2932–2947. The control had that
same opponent. Panels `original1` and `original2` use the same control under
the runner labels `base` and `ref`. Even seeds use seat one, odd seeds use
seat two. Games started in Prehistoric. Eight used High and eight used Low
resources, with a three-hour game clock limit.

| Measure | Control mean | Game 6 mean | Mean change | Median paired change |
|---|---:|---:|---:|---:|
| Own citizen combat deaths | 65.2 | 61.9 | −3.25 | −5.5 |
| Enemy citizen combat deaths | 156.7 | 178.8 | +22.06 | +10.5 |
| Military exchange at list price | 1,042 | 2,842 | +1,800 | +2,470 |
| Resources delivered | 134,716 | 122,294 | −12,422 | −9,793 |
| Net economic advantage | 32,737 | 26,467 | −6,270 | −4,903 |
| Workers | 153.3 | 136.3 | −16.94 | −26 |
| Army | 116.5 | 134.1 | +17.63 | +33 |
| Buildings lost | 38.7 | 32.6 | −6.06 | −5.5 |

Wins, losses and games still running went from 4/2/10 to 5/2/9. Food
and wood account for 10,737 of the 12,422 drop in deliveries. A higher
survival rate on average can coincide with fewer workers. Investigate
available jobs, field completion, unpaid hiring requests, actual hiring
and population occupied by the military separately.

## Failures found by reading orders

* A stalled objective had a three-minute exclusion radius of six tiles.
  Groups could still enter through a different enemy or by looking for
  another target after arrival. Seed 2933 returned after 83 seconds.
  The same filter now covers both paths. It stays outside the save.
* Two overlapping arrival circles let troops finish the next march from
  where they stood. Group 53 on 2933 switched goals 64 times. Group 7 on
  2945 cycled among three sites. Require a destination outside the current
  arrival radius or finish the raid.
* After a fight some patrols remained in a fighting state. Others reset
  a valid guard post every 15 seconds. Resume movement when contact ends
  and leave a valid post in place.
* Siege orders clear the ordinary target list. Progress now includes
  actual health lost by the battery target and a newly opened breach.
  Retargeting or issuing a fresh shot cannot reset the clock on its own.

The audit counts rapid A–B–A returns within 2.5 seconds, guard orders
at the same post less than 20 seconds apart, orders near a retired goal,
and stalled recalls less than 15 seconds after a reported gun hit.
These are symptoms. The log records one gun per volley and the final
goal may have shifted within the progress radius. A new wave can justify
returning to the same guard post.

## Screens against Game 6 defaults

Each numeric pair is a mean and a median of within-map changes. Repeated
maps across rows are intentional. These are diagnostic samples picked for
particular failures. A positive exchange means more enemy military value
lost relative to ours.

| Panel | Maps | Own citizen deaths | Enemy citizen deaths | Military exchange | Deliveries |
|---|---:|---:|---:|---:|---:|
| garrison | 4 | +21.75 / +20.5 | +4.25 / +5 | +1,884 / +2,880 | −2,387 / −1,533 |
| release | 4 | +55.25 / +59 | −58 / −51.5 | −606 / +1,600 | −17,524 / −20,256 |
| filter | 4 | −1.75 / −3 | +0.5 / −6 | −2,071 / −1,023 | −567 / +356 |
| forward | 4 | −44 / −28.5 | +63.25 / +50.5 | +1,169 / −345 | +12,106 / +9,280 |
| resume | 6 | +18 / −2 | −5.33 / +7.5 | +1,518 / −2,160 | −1,236 / +8,597 |
| guns | 2 | −13 / −13 | +76.5 / +76.5 | +1,680 / +1,680 | +910 / +910 |
| all | 4 | −19.5 / −11.5 | −13.25 / −14 | −88 / −4,693 | +23,582 / +23,939 |

The two experiments left out of the default were a two-minute fixed
garrison after a major attack (`rearm`) and giving unfinished attack
groups to defense after thirty seconds of pressure (`pivot`). Both
reduced the workforce, increased losses of buildings and citizens, and
left less pressure on the enemy in at least one measure. A replacement
plan should consider which recruits can actually reach the threatened
location and what purchasing them displaces.

The filter reduced observed orders near retired targets from 7 to 0.
On the forward panel rapid returns fell from 241 to 0. On the resume
panel repeated guard orders fell from 145 to 29. The isolated gun fix
cut recent-fire stalls from 5 to 0. The combined version on 2932, 2943,
2935 and 2939 had 0, 0, 7 and 0 respectively, down from 4, 17, 96 and
7. There were no recorded new launches under a home alert. The combined
games all reached the time limit. Own army size fell by 37 on average
and 20.5 at the median. The positive deposit changes on all four maps
warrant a wider test before drawing conclusions about army size.

## Full panel after the order fixes

On the same sixteen maps the combined policy against global reduced
rapid returns 288 → 0, orders near retired targets 7 → 0, recent-fire
recalls 11 → 0 and guard repeats 151 → 38. Total stalled releases fell
from 40 to 30. Both versions launched zero new attacks under an alert.
2947 went from a win to the time limit. The other 15 outcomes held.

| Measure | Mean change | Median change |
|---|---:|---:|
| Own citizen combat deaths | +1.38 | −7 |
| Enemy citizen combat deaths | −17.44 | −1.5 |
| Military exchange | +722 | −42.5 |
| Deposits | +7,059 | +8,597 |
| Net advantage | −912 | +12,619.5 |
| Workers | +3.44 | +10.5 |
| Army | −21.69 | −20.5 |
| Epoch | −0.38 | 0 |

The full panel includes the four combined screening maps. A different
pair can have a different shared cutoff on the same map. The weaker
attack pressure and smaller armies remain open problems. Preserve the
order fixes while testing their interaction with purchasing and reserves.

## Reproduce

Use the [Game 6 runner](CLASSIC_GAME_6.md#reproduction) at 464bd73940,
the same simulator and fresh disk-backed output directories. Include
b0f0bf97ee, b245c5ecc8, f38af4efd4, e155348a12 and 581756ec14 in the
overlay export for global, filter, forward, resume and siegecredit.
Use a45d2e32fc as common opponent. To isolate guns apply the dispatch
change from 581756ec14 to global. For rearm and pivot apply the
corresponding `dispatch_*.patch` to a copy of global. Each row in the
CSV records the panel, policy, seat and seed. Use High for 2932–2935
and even seeds of 2940–2947. Use Low for the rest. Pass global via
`--control` for all screens against Game 6 defaults. Reuse the same
control records and score at the last shared sample for each pair.

The combined version also ran seed 2932 with both seats on current
Classic. Loading the saves at 2,400.592 and 4,100.539 seconds matched
all 3,284 and 1,287 remaining tick samples through 5,200.511 seconds.
