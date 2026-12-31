# Price the next attack against the limiting resource

On [56913 seat 1](CLASSIC_GAME_7_CHECK.md) a 56-slot land attack
was commissioned just after Bronze. Classic had 5,751 food, 1,241 iron
and 52 gold. The army wanted Chariot Archers, among other units.
Twelve Chariot Archer orders in the next ten minutes cost 540 gold
at list price. The barracks could not make Phalanxes until its upgrade
finished. Quoting the column only at creation missed the opportunity.

## Proposed spending rule

At Bronze through the Middle Ages the [purchasing planner](../../data/ai/classic_lua/purchasing.lua)
can revisit a waiting attack once the line infantry is available.
Ask how long current production would take to fund both the next age
and four soldiers of a given type. Compare each ordinary gold recruit
with four of the current line infantry. Require at least a minute of
savings for the batch, money for at least four replacements and
12 or more outstanding slots. When rates are zero an uncovered cost
has no finite funding time. A reserve covering the cost still counts.

Keep the first four ordinary requests per class or the full paid
production count, whichever is higher. Keep all counter picks, siege
weapons and assigned units. Substitute at most eight positions and
at most a third of the outstanding jobs. Reconcile the unpaid requests
through the usual spending plan. Exclude home defense, naval and air
groups, landings, Wonder missions and advances already paid for. A
printed quote is the difference in the requested list prices. It
cannot tell us what subsequently got trained.

## Selected pilot

Compare `7862ec94c9` at launch and `45fda8dd38` while assembling
against `3e3e92b977` with the same `5303cb261f` opponent on five
starts from the earlier 56901–56924 comparison through 130 minutes.
These were selected for gold pressure. Score each pair to its earlier
finish. The second version changed four games, with 112 slots repriced
across 15 requests. It left 56912 seat 1 on the same trajectory.

* On 56913 seat 1 it repriced eight slots at 83.59 minutes. In the
  following 20 minutes military spending used 885 less gold and
  540 more iron. The army was 56 larger. Dark Age came at 106.97
  instead of 116.81. Changing the quote at launch alone first changed
  a command at 105.51.
* On 56907 seat 2 an earlier loss became unfinished at 130. At the
  matched end it had 73 more workers and 110 fewer citizen deaths.
* On 56920 seat 2 the next age came at the same time. At the last
  common sample the army was 28 smaller, military exchange was 11,675
  worse and the trial was an age behind. It also lost 30 fewer
  citizens. Inspect military composition even when the workers survive.

Across all five, mean and median changes in the last common sample
were +20.8 and +12 land workers, −38.6 and −30 civilian deaths, +1.4
and +7 army, −2,046 and −1,343 deposits less stores, and +1,761 and
+5,725 raw exchange. Twenty minutes after the first quote the army was
15.8 larger on average and 14 at the median. Soldiers used 147 less
gold on average with a median change of zero. Keep the actual receipts
alongside the larger changes in requests.

## Registered comparison

Play 57501–57524 on Small Continental, Prehistoric, Standard, Medium,
random civilizations and balanced personality, alternating pairs of
Low and High. Hold the PGO executable, data and traces fixed. Compare
`e0297b3a57` with `ecf917c84c`, which includes the newer wall and
builder policies. The candidate also skips an advance already under
research and reports net iron in the list-price comparison. Use a
reference mirror and both single-seat replacements. Include all
unchanged seats. End at victory or minute 300.

1. For each first quote compare the same seat from its last shared
   sample before that quote. At 2, 5, 10, 20 and 30 minutes and at
   the common finish count actual soldiers ordered, their gold and
   iron payments, army size, strength and progress to the next age.
   Keep incomplete windows separate. Primary local measure is the
   20-minute change in military gold spending alongside army size.
2. Check earlier or missed ages, workers, enemy kills of citizens,
   metal, deposits less stores, raw and adjusted exchange and armies
   at common time. Report both typical and extreme games. Inspect
   cases of badly skewed military composition or repeated shortages.
3. Report 150-, 210- and 300-minute outcomes, means and medians
   across maps, paired uncertainty and leave-one-map sensitivity.
   Keep the playtest and the pilot out of this estimate.

## Result on 57501–57524

**Keep the existing purchase rule.** The planner proposed saving
34,190 gold across all 72 quotes, in return for 13,980 more iron.
At the first 20-minute check, the 30 affected seats together had
spent just **74 less gold** on military units. They had 197 fewer
soldiers in the field by the army count. The new plan shifted spending
between units. It rarely left more gold for advancing.

Of 48 replacement seats, 30 on 20 maps received a quote. The other
18 kept the same orders. A quote changed 466 requested slots in total.
Seven first quotes coincided with a changed order. At the median the
order changed 1.54 seconds later. In one case it took almost 17 minutes.
All 30 had complete 30-minute follow-up.

### Orders, payments and units in the field

These are totals across those 30 seats, reference followed by the
new plan. Line orders count the infantry class proposed at the first
quote in both runs. An age counts once if the player reached the next
one by that sample.

| Minutes after quote | Line orders | Military gold paid | Army | Next age |
| --- | ---: | ---: | ---: | ---: |
| 5 | 155 → 176 | 11,849 → 11,714 | 1,627 → 1,668 | 2 → 2 |
| 10 | 267 → 322 | 20,610 → 19,910 | 1,639 → 1,679 | 8 → 8 |
| 20 | 792 → 800 | 34,973 → 34,899 | 1,866 → 1,669 | 24 → 22 |
| 30 | 1,187 → 1,253 | 51,774 → 50,849 | 1,911 → 1,668 | 29 → 26 |

At twenty minutes the mean change in paid gold was −2.47 per seat,
median +3.5. The army change was −6.57, median −6. Strength fell
30,722 on average, median −9,283. Paid military iron fell 5,270 in
total. Two seats missed the 20-minute age cutoff, 57520 P2 and
57523 P1. Both reached that age in the reference game.

| Orders accepted by minute 20 | Number of units | Standard gold price of those orders |
| --- | ---: | ---: |
| Infantry, archers and cavalry | 1,705 → 1,567 | 24,395 → 22,425 |
| Catapults and other siege | 69 → 81 | 10,350 → 12,150 |
| Ships excluding fishing boats | 101 → 86 | 0 → 250 |
| Stone Thrower | 1 → 0 | 160 → 0 |
| Total | 1,876 → 1,735 | 34,905 → 34,825 |

Count each accepted training receipt by the actual number admitted.
Use the technology table's standard price for this breakdown. The
spending reports above capture actual charges in the intervals ending
inside the window. A report can cover a purchase just before the quote
or miss one at the end. The common economy sample is the closest one
to each horizon, within 15 seconds. The last spending report can be
another 31 seconds earlier. Keep the quoted price, order value,
actual spending and deployable force separate.

### A failed defense

57516 P2 went from a win to a loss. It reached Dark 46 seconds
earlier. At the 20-minute sample its army fell from 54 to 13 and
its land workforce from 181 to 154. The replacement trained almost
one class exclusively. Its 72 infantry, archer and cavalry orders
included 70 Phalanxes. The reference issued 134 orders in those three
categories, 52 of them Phalanxes. Each version sent all its Phalanx
orders to **one Barracks**, building 33554453. Paid units in its queue
could take time to reach the field.

The replacement lost four unfinished Barracks in this window, each
with one or two hit points remaining, 26 to 34 tiles from home.
The reference lost one unfinished Barracks. At minute 97½, the
replacement still had 11,083 food and 5,196 iron but just ten soldiers.
Test whether locating additional production buildings closer to town
lets the builders finish and the army replace casualties. This case
cannot identify how much of the loss came from the purchase rule,
the sites or the timing of attacks.

### All 24 maps

| Minute | Reference wins / losses / open | New plan wins / losses / open | Maps better / tied / worse |
| --- | ---: | ---: | ---: |
| 150 | 5 / 5 / 38 | 6 / 5 / 37 | 1 / 23 / 0 |
| 210 | 15 / 15 / 18 | 14 / 12 / 22 | 4 / 18 / 2 |
| 300 | 20 / 20 / 8 | 20 / 19 / 9 | 3 / 18 / 3 |

At the limit, score change averaged +0.021 with median zero. A
paired 95% bootstrap interval spans −0.146 to +0.188. Removing
one extreme map puts the mean between −0.022 and +0.065. The
two reversals from loss to win were 57504 P2 and 57523 P1.

Pair both seats through the earlier finish and give each map equal
weight. These longer comparisons show a mixed result. The gains in
workers and military exchange held up when the best map was removed,
while army size stayed lower without the worst one.

| Change per seat | Map mean | Map median | Range of means omitting one map |
| --- | ---: | ---: | ---: |
| Land workers | +8.25 | +6.25 | +5.67 to +12.15 |
| Army | −7.48 | 0 | −10.09 to −3.74 |
| Citizens killed in combat | −27.46 | −14.50 | −35.35 to −19.30 |
| Gold and iron delivered | +856 | +503 | +349 to +1,391 |
| Deposits less stores | −490 | 0 | −1,419 to +689 |
| Military exchange at cost | +1,021 | 0 | +216 to +1,531 |
| Exchange adjusted for usable income | +1,151 | 0 | +107 to +1,816 |

The [first differences](results/classic_pace_column_budget_changes.csv)
and [quotes](results/classic_pace_column_budget_quotes.csv) identify
the seats and time origins. Join [orders](results/classic_pace_column_budget_orders.csv)
to [windows](results/classic_pace_column_budget_windows.csv) by
seed, seat, policy and minutes. The value 300 denotes the last common
sample. See the [20-minute unit breakdown](results/classic_pace_column_budget_units20.csv),
[games](results/classic_pace_column_budget_games.csv),
[paired samples](results/classic_pace_column_budget_effects.csv),
[citizen losses](results/classic_pace_column_budget_jobs.csv),
[map statistics](results/classic_pace_column_budget_summary.csv)
and [outcomes](results/classic_pace_column_budget_outcomes.csv).
