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
