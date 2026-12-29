# From coastal fish to a funded farm economy

## Test plan

Compare the changed scripts at `4287653c03` with `d2b068eebd`.
Use seeds 52101–52124 for 24 Standard Prehistoric starts on Small
Continental with random civilizations, Medium difficulty, and equal
numbers of Low and High starts. For each map run the previous scripts
against themselves, then change one seat at a time. Use the
[same build and tracing](CLASSIC_WORKED_MINES.md#results-on-fresh-maps)
for all 72 games, no RNG offsets and no early stopping. Check
settings, opening and simulation agreement up to the changed order.
Report script errors and broken pairs explicitly.

The hypothesis is that the town can fund extra workers and replace a
standing army if it secures the first farms before the initial food
runs out. Search for accessible mines close to home before risking
citizens on uncovered distant jobs. Use the same personal playtest
for diagnosis only. Do not pool it with these games.

The primary measure of strength is margin at victory or minute 300.
Score wins +1, losses −1 and open games zero. Average both seats for
each map. Show mean, median, positive/tied/negative maps, the weakest
quarter, a two-sided sign test, a 95% bootstrap interval by map and
the range dropping one map. Also show 150 and 210 minutes. Keep
outliers and show whether a single omission changes the conclusion.

Compare the same seat at the same time against the mirror. At 60,
75 and 90 minutes track staffed farms, paying boats, deposited food
and iron, metal bonus, land workers, citizen combat deaths, Bronze
and army. Separate deliveries from increases in wood stock. At the
common endpoint retain both military exchange measures and net income
after stock changes. A durable improvement to farm staffing and food
can justify adoption with inconclusive game outcomes if military
readiness, other resources and safety hold up. Investigate losses of
working mines, delayed ages and any weaker tail before deciding.

## Candidate

* The opening dog looks for unknown land within 40 tiles of town
  through Stone. Skip the last eight attempted destinations so a
  blocked target cannot keep the dog at one mine for the whole age.
  Fall back to ordinary exploration when no suitable target is found.
* A crew of five or more working iron within that radius can ask for
  adjacent storage even beyond the town building claim. Standard
  spacing, buildability and danger checks still apply where required.
* Through Bronze, beyond 40 tiles, once a full crew is assigned to
  that metal require an active tower in range or two healthy troops
  within ten tiles for further assignments. Use this rule for mining
  capacity, hiring and dispatch. The first crew can still seek metal.
  Existing threat and travel checks apply to every crew.
* Stone can request up to twelve early fishing boats with sufficient
  known fish, at most four per nearby shoal and three per order.
  Ordinary fishing demand can grow past twelve.
* From Copper reserve wood for one manual farm or granary at a time
  until there are 32 finished plots. Give the funded order a first
  attempt and let a blocked reservation expire after 90 seconds.
  Preserve the University and age payments. Further farms still
  respond to demand. The target is a production baseline, with no
  compulsory empty plots and no ceiling on expansion.

The new opening rules use the existing land strategy. Expansionism
can build Town Centers directly. Ordinary settlements still use their
own garrison rules. The trial changes no grants.
