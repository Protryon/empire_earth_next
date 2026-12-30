# How much army to keep when a full age ahead

The [town readiness experiment](CLASSIC_TOWN_READINESS.md) tried
starting the next age budget with half a guard if the economy could
cover every input. On a map where the player was already ahead, that
reserve cut a 44-member attack to twelve. A rich town can still
struggle to pay for both the next age and enough soldiers to end the
game.

## One change

At `be5b0357b3`, keep the income test, worker check and alarm check.
Require the whole standing guard, 36 land troops in Bronze and four
more per age up to one quarter of the population limit, when every
known opponent is at least a full age behind. No opponent data, an
unknown age for any opponent or one opponent in the current age keeps
the lower threshold. A town with the price in stock can still pay it
immediately. Do not wait for any number of minutes since arrival.

## Four cases from the two opening experiments

Of the first sixteen Income starts, four had an income decision
with less than a guard and the opponent in an earlier age at
the preceding sample. Replay these four to 120 minutes against
the very same opponent, keeping the income rule in the other half
of each pair. The [paired positions](results/classic_pace_lead_selected.csv)
and [age lead](results/classic_pace_lead_selected_lead.csv) show what
changed before the cutoff. Count changes per seat here because this
is a selected set of four seats on distinct maps.

| Change from Income | Mean | Median | Positive | Negative |
| --- | ---: | ---: | ---: | ---: |
| Land workers | +4.25 | +7 | 2 | 2 |
| Military units | −3.5 | +1 | 2 | 2 |
| Strength | +570,339 | +545,614 | 3 | 1 |
| Citizen deaths | −7 | −1 | 1 | 2 |
| Production after stock changes | +254 | −615 | 2 | 2 |
| Military exchange | −604 | −1,560 | 1 | 3 |
| Exchange adjusted for relative production after stock changes | +288 | −999 | 1 | 3 |
| Time ahead in age minutes | −8.3 | −0.9 | 2 | 2 |

On 54016 the next group released with 34 members instead of 12.
At minute 120 the town had reached Imperial instead of Industrial.
On 54011 the rule won at 119.8 minutes. Income needed 182.6 in
its full replay. Three other games were unfinished at the cutoff.
The army improved in some fights at a cost in age progress.
The selected results do not establish an overall advantage.

## Full comparison plan

Play 54801–54824 against Income, `11ba718e26`, using the
[release protocol](CLASSIC_ROLL_PROTOCOL.md). Freeze the guard
change at `f13a717c44` with the paid gun upgrades on both sides.
Use the same PGO simulator, Standard, Medium, Small Continental,
600 population, random civilizations, Prehistoric start and an even
split of High and Low. Use one control mirror and each change of seat.
Compare the map margin at 300 minutes, including open games. Also
show the results at 150 and 210, the mean and median of the paired
maps and how much the largest differences matter.

Treat the change in strength, time ahead and the attack that actually
marched as secondary evidence. Compare at the last common regular
sample, including maps where no order changed. Check the members,
guns, deaths, towers and military exchange for attacks of at least
twelve on land. Use a full ten minutes for combat and include
shorter observations only when counting departures. Check relative
exchange and production after stock changes beside the raw results.

## Results on 54801–54824

Keep the existing income rule. Requiring a full guard while ahead
changed 30 of 48 seats. None changed before Bronze. The changed
sides went 2–2 with 44 open at minute 150, 10–8 with 30 open at 210
and 16–16 with 16 open at 300. At the limit five map margins
improved, five worsened and fourteen tied. Dropping either extreme
moves the mean margin from zero to ±0.022. See the
[72 games](results/classic_pace_lead_games.csv) and
[map outcomes](results/classic_pace_lead_outcomes.csv).

The [age timing](results/classic_pace_lead_age_time.csv) sums time
spent at or beyond each threshold from Dark onward. The mean change
was −2.65 age-minutes per seat and the median was zero. At the last
common sample there were 4.1 more workers on average, 2.6 fewer
soldiers and 27% less reported strength. Median map strength also
fell. Mean military exchange gained 281 resources and adjusted
exchange after allowing for stored wood gained 1,200, with respective
median map changes of +638 and +1,001. Spending rose just 0.2%.
See the [seat measures](results/classic_pace_lead_effects.csv)
and [map estimates](results/classic_pace_lead_summary.csv).

Count [regular departures](results/classic_pace_lead_marches.csv)
of at least twelve soldiers. The existing rule sent 326 with 384
engines, while the full guard sent 325 with 355. Each side has
318 complete ten-minute windows. Soldier appearances were 6,340
versus 6,423, losses 4,130 versus 4,210, towers destroyed 135
versus 132, deaths to towers 687 versus 862, and military exchange
−89,495 versus −74,520. The [full set of requests](results/classic_pace_lead_orders.csv)
and [raids and pushes](results/classic_pace_lead_raids.csv) include
the rest. The larger reserve failed its main test of getting a more
effective army into the field while ahead.
