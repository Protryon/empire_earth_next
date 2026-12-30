# What the smaller armies accomplished

The [training forecast](CLASSIC_TRAINING_FORECAST.md) made more
soldiers available. Can the town turn them into larger attacks, keep
hiring while a battle delays departure, or improve which soldiers it
buys? These are experiments. None of the six alternatives below
changes the default.

## What actually marched

Check the first attack order for each recorded land group. Count the
soldiers that actually set out, follow changes of unit ID and keep
only full ten-minute windows from Bronze through Industrial. The
[478 departures](results/classic_pace_followup_march.csv) are from
the [worker comparison](CLASSIC_JOB_HANDOFF.md) on 53801–53824
and the forecast comparison on 54001–54024. Each uses the changed
seat against its previous version. One game can contribute several
groups. A group that never leaves has no row.

The military column is enemy military cost destroyed by the group
less the military cost of its own losses. Citizen and building counts
are separate. The two armies are the latest sampled player totals
before departure. They include forces elsewhere on the map.

| Set | Soldiers departing | Groups | Our army / theirs, mean | Military, mean / median | Citizens killed per group | Buildings destroyed per group |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| 538 | 1–7 | 21 | 37 / 48 | −283 / −300 | 0.48 | 0.90 |
| 538 | 8–11 | 24 | 48 / 49 | −139 / −122.5 | 3.83 | 2.08 |
| 538 | 12–19 | 104 | 53 / 49 | −177 / −325 | 4.96 | 2.47 |
| 538 | 20+ | 89 | 84 / 48 | +422 / +440 | 12.17 | 6.90 |
| 540 | 1–7 | 22 | 55 / 68 | −243 / −220 | 1.00 | 1.36 |
| 540 | 8–11 | 19 | 60 / 50 | −167 / −400 | 4.26 | 2.53 |
| 540 | 12–19 | 108 | 58 / 53 | −223 / −212.5 | 4.44 | 1.32 |
| 540 | 20+ | 91 | 98 / 50 | −113 / −220 | 11.66 | 3.89 |

Large groups destroyed more of the enemy economy in both sets.
They often belonged to the player with a larger army already.
Their military exchange changed sign between sets. There are also
useful small attacks. On 54024 in seat one, four units, including
three siege engines, killed eight citizens and destroyed seven
buildings. The military exchange was −530. Keeping a group like
that home could save military resources while costing a town kill.

## Try changing the decision

Use the same [development games](results/classic_pace_followup_dev.csv)
as the worker study. Start in Prehistoric with the fixed first
granary opponent (`e1133327cd`). Change seat two on odd seeds and
seat one on even seeds. Use 53101–53116, through the last shared
sample up to 120 minutes. Late uses the first eight. Compare each
policy to the same worker and hiring trace code (`df89a1c712`).
Check simulation ticks through the common command prefix and keep
identical games in the denominator. The [short windows](results/classic_pace_followup_short.csv)
start at the last sample before the first different order. Each
requires a shared sample at or after the stated interval.

* **Hold** (`775fe44655`) keeps an incomplete group of 12–19
  soldiers assembling up to minute six instead of letting it go
  after three minutes. The original ten-minute deadline stays.
* **Join** (`9af0e11e02`) borrows idle, healthy troops near home
  to bring a departing group of at least six up to twenty. Require
  eight eligible soldiers left over and no immediate threat.
* **Late** (`541c74a435`) reopens worker requests during a home
  alarm if the normal attack time has passed and the town has
  enough food to enable production.
* **Single** (`ad9039d03d`) permits one worker request during
  an alarm from Bronze with a real vacancy, 1,000 food, twelve
  troops, an idle training center and no armed enemy visible
  within eight tiles of that center.
* **Rate** is the shipped forecast (`e654584445` in this test).
  **Reserve** (`d59c96228f`) adds the condition that iron exceed
  gold by at least the iron price of four recruits.
* **Batch** (`559eccf0f2`) also requires that surplus and changes
  up to four unpaid orders once a minute. It retains the regular
  land preference.

Workers, soldiers, confirmed citizen combat deaths and production
after stock growth are percentage changes in totals. Raw military
exchange values the actual losses. Adjusted exchange also considers
the relative production the towns used. A zero median can include
many games with identical orders.

| Trial | Changed orders | Workers | Troops | Deaths | Production used | Raw mean / median | Adjusted mean / median |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Hold | 11/16 | +5.1% | −3.2% | −4.3% | −0.8% | −573 / 0 | −587 / 0 |
| Join | 2/16 | −0.1% | −2.6% | +0.1% | −0.3% | −115 / 0 | −9 / 0 |
| Late | 6/8 | +4.7% | −13.3% | +3.1% | +0.3% | −576 / 0 | −1,041 / −258 |
| Single | 3/16 | +1.9% | −2.3% | +1.8% | +0.8% | −343 / 0 | −363 / 0 |
| Rate | 15/16 | +3.8% | +3.5% | −10.1% | −1.1% | +723 / +40 | +935 / −272 |
| Reserve | 14/16 | +2.0% | +7.0% | −10.1% | −1.6% | −51 / −120 | +78 / 0 |
| Batch | 13/16 | +3.1% | +0.1% | −7.9% | +0.7% | −592 / −312.5 | −329 / 0 |

### Did the extra time buy a stronger attack?

Follow the [first affected formation](results/classic_pace_followup_rally.csv)
from the first delay or transfer. In nine complete 15-minute Hold
windows, eight departures became seven, with 111 troops becoming
116. These groups killed 54 citizens instead of 37 and destroyed
27 buildings instead of 19. Military exchange fell from −1,510 to
−3,705. Join had just one complete comparison. That group took
15 troops instead of twelve, killed the same two citizens, and
destroyed three buildings instead of four.

The economic damage warrants a closer look at the attack target and
its escort. The extra wait bought five troops across nine groups.
Try giving the smallest groups back to the reserve when their
assembly time runs out. Check for a lost opportunity when those few
soldiers already have artillery.

### Did the workers help?

Ten minutes after Late first changed an order, five complete pairs
averaged 19 extra land workers but only 81 extra nonwood deposits.
The medians were 26 workers and 37 deposits. Single had only two
complete ten-minute windows. Both options need a check on which
jobs actually received a worker and which purchases lost a turn.

### Did the surplus rule rescue its worst games?

[Compare directly with Rate](results/classic_pace_followup_vs_rate.csv)
on the same development maps. Reserve changed five of sixteen
games. It added 3.4% more soldiers, lost 1.7% of the workers and
left total citizen deaths unchanged. Raw exchange moved −774 on
average and zero at the median. Adjusted exchange moved −857 and
zero. Batch raised production after stock growth by 1.8% but had
lower raw exchange in ten of sixteen games, with a median change
of −2,182.5.

Then [replay three selected games](results/classic_pace_followup_selected.csv)
against the original opponent from 54001–54024. These runs preserve
the forecast comparison's original game data and switch only the
tested seat from Rate to Reserve. An earlier attempt with a different
overlay was excluded and rerun. On 54001 in seat one, the original
forecast switched away from spear cavalry with 412 gold, 211 iron
and 188 food. Reserve skipped that change. At the common sample
there were 71 more troops and 117 fewer citizen combat deaths.
The loss became a win at minute 167.10. On 54004 in seat two, raw
exchange improved 13,740 but both games reached the cap. On 54013
in seat one every order stayed the same. These cases were chosen
after seeing outcomes. They establish a useful alternative for
investigation, with no evidence yet for a general surplus rule.
