# Can the town fund the army and its next age together?

## A lost source of gold

On [53814 in the first seat](CLASSIC_JOB_HANDOFF.md), a town with
a strong army lost two gold crews. It requested Dark at minute
79.6 and then paid another 3,795 gold for soldiers without funding
the advance. Holding back more gold is risky in a losing fight.
Try buying ordinary infantry with a different metal first.

## Decision and limits

At `ec5db3effe`, [purchasing](../../data/ai/classic_lua/purchasing.lua)
compares the cost of the next advance plus four ordinary recruits
with the same bill using four phalanxes in Bronze or Dark, or four
pikemen in Middle. For each resource, divide the missing amount by
credits in the last minute and round the time up to a whole second.
The last resource to arrive sets the estimate. Treat a shortfall
without income as an indefinite wait.

Check every ten seconds for the Standard land plan, only with a
gold recruit and a paid next age available in the rules. Require
a finished producer, a current class and four recruits' food and
iron already in stock. Change the ordinary preference if the second
bill comes due at least fifteen seconds sooner. Keep paid units,
existing specialist requests, siege slots and the gun infantry
transition. The rule neither reserves funds nor orders four soldiers.
A change can affect more than four later purchases. Log the decision
as `army.substitute`. The [recruit tests](../../tools/classic_ai/land_recruit_tests.lua)
include exhausted mines, a shared food constraint, a missing producer,
the age limit and the fifteen-second boundary.

## Fresh comparison

Use the [release protocol](CLASSIC_ROLL_PROTOCOL.md) against
`110c871f15` on 54001–54024. Start in Prehistoric on Small
Continental, Medium, Standard, random civilizations, 600 population
per player, twelve Low and twelve High starts. Use the same PGO
simulator for the control mirror and each replacement. End on a
result or at 300 game minutes. Keep open games unresolved.

Check the first substitution on each affected seat. At five and
twenty minutes compare actual gold and iron paid for soldiers,
troop numbers, military strength and age. The main question is
whether the change frees gold for development while keeping enough
soldiers in the field. Check Dark and Middle arrival, including
towns that do not reach them. Check the danger of trading a diverse
force for troops the enemy can counter. Compare losses, worker
survival, raw military exchange, exchange relative to production
after growth in stores and matched results by map. Record both the
mean and median, sensitivity to one map, the weak end of the
distribution and the cost in unused resources. Keep development
games separate from these results.

## Development games

Use [the previous opponent and seat schedule](CLASSIC_JOB_HANDOFF.md#farm-and-hiring-alternatives).
The control includes the crew count correction and the hiring trace.
The first two trials use 53101–53116. The others use 53101–53108.
Run from Prehistoric for up to 120 minutes. The
[paired endpoints](results/classic_pace_forecast_dev.csv) use the
last common sample. For age times count a missed advance at the
common cutoff.

* **Rate** uses projected income as described above.
* **Price** requires a surplus of iron over gold sufficient to pay
  the iron cost of four soldiers, along with their food. Ignore
  rates of collection.
* **Mix** keeps the original favorite but reduces support slots
  in the standing force when paying for an advance in scarce gold.
* **Earlier** lets an established town ask for the next age sooner
  when it has 96 land workers, at least 32 troops on Medium, the
  strength to cover visible threats and at most twelve minutes to
  fund the advance at current income.

| Trial | Workers | Troops | Citizen deaths | Dark time | Military exchange, mean / median | Adjusted exchange, mean / median |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rate | +3.8% | +3.5% | −10.1% | −1.6 min | +723 / +40 | +935 / −272 |
| Price | +1.6% | +10.9% | −9.6% | −1.4 min | −41 / −120 | +80 / 0 |
| Mix | +4.7% | −12.3% | +5.7% | +0.2 min | −855 / 0 | −1,051 / −381 |
| Earlier | +0.4% | −21.7% | +2.8% | −2.4 min | −593 / −78 | −1,335 / −163 |

Adjusted exchange accounts for the two economies after setting
aside production left in stock. The mean advance time for Rate
hides a split. Dark came earlier on eight maps and later on four,
with a median change of less than a minute. Total production less
stock growth fell 1.1%. The estimated value of the army was nearly
flat, down 0.2% despite the extra soldiers.

### What the barracks bought

The [ordinary command comparison](results/classic_pace_forecast_short.csv)
starts at the first changed order. For the
[payment comparison](results/classic_pace_forecast_recruits.csv)
start at the first change of recruit instead, which may happen
before the first changed command. Use the last matching census
by five or twenty minutes, and sum spending reports between the
decision and that census. These reports cover successive payment
intervals. A payment near the boundary can fall on either side.
`stock2`, `stock5`, `stock6` are food, gold and iron.

Fifteen towns produced both observations. After five minutes
they spent 71 less gold, 171 more iron and 196 more food on
soldiers on average. Seven spent less gold and one spent more.
The median change was zero. Troop count improved by 3.9 on
average and two at the median. At twenty minutes the army
averaged 11.1 more troops and 131,669 more strength. Strength
rose in twelve of fifteen towns and fell in one. Only one
additional town had advanced. Paying with iron sometimes let
a town train more soldiers without saving gold.

### Replaying the lost mine and the player's opening

In [the original failure](results/classic_pace_forecast_cases.csv)
both Rate and Price switched from javelins to phalanxes at minute
68.35. Both reached Dark at 87.26 and won. Rate switched again
in Dark, reached Middle at 109.31 and won at 199.62. The control,
Mix and Earlier lost while still in Bronze. This is a selected
case. It does not estimate the change in win rate.

On [the restricted Game 6 opening](results/classic_pace_forecast_pressure.csv)
both substitutions produced the same observations. At minute
120 the changed town reached Renaissance against Middle and had
177 troops against 149. At 150 both reached Industrial. The new
town had 229 troops against 302, with 8.93 million strength
against 6.59 million. It lost nine more citizens and 37 more
troops. This three-player game is a separate check.

## Decision on the fresh maps

**Use the forecast for the ordinary land recruit.** It put a stronger
army in the field during the next twenty minutes, raised production
after removing growth in stores, and left the typical military
exchange ahead. It did not consistently bring forward the next
advance. Several towns suffered large late reversals. Do not read the
one extra win as proof of a higher win rate.

All [72 games](results/classic_pace_forecast_games.csv) at
`e654584445` finished without a simulation error or a settings
mismatch. At [150, 210 and 300 minutes](results/classic_pace_forecast_outcomes.csv)
the two changed seats together recorded 8–10 with 30 open, 14–15
with 19 open and 18–17 with 13 open. The final margin per map averaged
+2.1 percentage points. Three maps favored the candidate and two
favored control, with a zero median. Omit any one map and the mean
ranges from −2.2 to +6.5 points. The weakest six averaged −25 points.

### More troops soon after the decision

[First substitution](results/classic_pace_forecast_orders.csv)
uses the same timing and payment conventions as the development
games. Forty towns had five minutes of follow-up and 39 had twenty.

| Time | Troops, mean / median change | Strength, mean / median change | Higher / lower strength | Gold paid for troops | Iron paid for troops |
| --- | ---: | ---: | ---: | ---: | ---: |
| 5 min | +2.5 / +1.5 | +12,917 / +1,778 | 22 / 3 | −28 | +170 |
| 20 min | +10.9 / +7 | +107,559 / +70,913 | 27 / 10 | −20 | +277 |

After twenty minutes the towns averaged 30 more gold in stock
and 376 less iron. Both groups had the same number of towns in
a later age. The typical effect was to put idle iron to work.
[From the first changed order](results/classic_pace_forecast_windows.csv),
mean troop count rose by 3.4 at five minutes and 11.6 at twenty.

[Measured from game start](results/classic_pace_forecast_towns.csv),
the army grew by 5.4 at minute 90 across 46 seats, and by 12.1 at
minute 120 across 37 seats. The median difference at both times
was zero. At 120, 16 had larger armies and 16 smaller ones. Land
workers rose by 1.6 on average and deaths rose by 1.5.

### Funding progress and military exposure

Count [arrival at each age](results/classic_pace_forecast_advances.csv)
at its first census through the common endpoint. The final column
compares the mean elapsed minutes across all 48 pairs, counting each
missing age at the pair's cutoff. Negative values mean earlier.
A town can lose before either policy gets there.

| Age | Control reached | Forecast reached | Time change |
| --- | ---: | ---: | ---: |
| Bronze | 44 | 44 | 0.00 |
| Dark | 37 | 35 | +1.28 |
| Middle | 31 | 32 | −1.64 |
| Renaissance | 24 | 26 | −1.70 |
| Imperial | 19 | 23 | −3.08 |
| Industrial | 14 | 17 | −3.00 |

Both missed Dark advances occurred in seats that lost under both
policies. The 35 towns that reached Dark both ways averaged less
than five seconds' difference. Individual reversals matter.
On 54001 seat one the forecast replaced spear cavalry with phalanxes
for an estimated 22 seconds' saving. Dark arrived two minutes earlier.
Renaissance arrived 19.5 minutes later and the win became a loss.
On 54009 seat two the first substitution also came while gold
exceeded iron. A control win became an open game. These are reasons
to test a separate iron surplus requirement.

[Across fresh maps](results/classic_pace_forecast_summary.csv),
food deposits rose 3.4%, gold 4.0% and iron 1.6%, while wood fell
0.3%. Production less growth in stores rose 4.0%, up on 17 maps,
flat on one and down on six. The mean gain was 4,797 and the median
1,586. Omitting one map gave means from 3,748 to 5,572 and the
weakest quarter averaged −4,396. [Actual payments](results/classic_pace_forecast_payments.csv)
rose 3.8% across all items, 4.4% for soldiers, 5.7% for technology,
7.1% for improvements and 6.8% for advances.

[At the last common census](results/classic_pace_forecast_effects.csv)
land workers rose 4.7% and citizen deaths fell 2.0%. The army
was down 7.2% on average, with a median map difference of half
a soldier lost. Strength fell 6.3% on average but rose on 15
maps, with a median gain of 122,454. The mean change ranged from
−367,773 to +66,496 after removing one map. On 54014 seat two the
army fell from 15.01 million to 0.59 million strength at the cap.
On 54009 seat two it fell from 363 troops to 36 at minute 245.

The extra spending bought [more attacks](results/classic_pace_forecast_forces.csv).
Departures rose from 288 to 305 and the troops sent from 4,652
to 5,497, including soldiers who marched multiple times. The count
of groups under twenty barely changed, 204 to 203. Military deaths
rose from 16,109 to 17,680. Own losses at list prices rose 6.2%
and enemy losses rose 8.0%. Raw exchange improved 639 on average
and 748 at the median. Exchange relative to production after stock
growth improved 313 on average and 835 at the median. Both mean
gains can disappear when removing one map.

[Worker order counts](results/classic_pace_forecast_stops.csv)
use the same definitions as the [cutter study](CLASSIC_CUTTER_TRANSFERS.md).
There were no open games at the cap where a player had neither
workers nor buildings. In a completed game on 54002, seat two needed
at least 102 minutes to finish an opponent in that state. Investigate
how the winning force searches for survivors.

### Other starts

Use the same frozen scripts on Small Continental with Standard High
resources, Medium difficulty and the candidate in seat one with
visibility and garrison privileges disabled. For seeds 61421–61424
start in Bronze, Middle, Renaissance and Nano respectively. All four
games ran for sixty minutes without controller errors, with both
players advancing by one age in each. These runs check compatibility.
