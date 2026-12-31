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
