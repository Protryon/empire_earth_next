# Staying with a winning fight

[Yellow's final push in game eight](CLASSIC_GAME_8.md) turned home
with almost five times the visible local strength of its opponents.
The thought behind the retreat is sound. An army hurt on the approach
may still need to break a fresh defense when it arrives. An army that
already broke through can face a very different choice at the same
level of damage.

## Decision for the next 24 maps

Compare `e8c99b4595` to `d47b0fff12` on **58701–58724**. Use the
same PGO runner and game data as the
[frontier tower study](CLASSIC_FRONTIER_TOWERS.md). Both policies
use the current worker response, gun screen and guard assignment.
Keep the experimental mine, recruitment and army composition rules
off. Use 24 reference mirrors and both trial seats against a reference
opponent, from the standard Prehistoric opening to minute 300.
Keep the mirror paired with the same seat on its own map. Cluster
the two seat differences by seed.

For a land push in Bronze through Industrial on a standard map,
allow the group to continue below 60% of its departure strength
while **all** of these hold.

* The home alert is clear and the town reports zero threat.
* At least 12 soldiers and half the original roster remain, with
  at least 40% of departure power.
* The group has more than twice the visible local opposition's
  strength. With zero opposition it can still see a unit of its
  target player within the 12-tile assessment radius.

Check these conditions again on the next judgment. Keep the normal
time limit, peace, attrition and superior enemy withdrawals. No
extra time allowance is granted. Purchases, raids, siege groups and
the choice to launch are unchanged.

Identify the first decision before reading the outcomes. Match the
retreat order with the trial's continuation on the same game tick.
Measure damage and losses with the original roster for two minutes,
following upgrades, including hits after release. Also measure the
entire side for two and ten minutes, including any cost at home.
Keep games that end too soon for a full window visible. Use the
common end for those instead of padding missing time.

For strategy, report all outcomes and paired time to finish capped
at 300, including maps without a changed order. Distinguish ending
a win sooner from losing sooner. Give worker deaths, remaining army,
military exchange, exchange adjusted for income, metal, use and the
distribution across maps. Compare mean and median and check for
single maps driving a result. Previous
[assault trials](CLASSIC_ASSAULT_GUNS.md) won time while taking
extra fire. Look for the same trade here.

## Why run this again

On seven seats from 57901–57924 the original AI retreated under
conditions close to those above. The new rule turned the one open
game into a win at 211 minutes and ended all six wins earlier.
These seats were **selected for an opportunity** to keep pressing.
We do not expect that rate of changes on fresh maps.

## What happened on the fresh maps

Only **3 of 48** seats issued a different order. In all three
the original party did more damage in two minutes. It killed four
opposing units in total against one with the standard retreat.
This was expensive. Its own deaths rose from 10 to 17 at a
replacement cost of 1,310 against 600. Six of those 17 losses were
to tower fire, against seven on retreat.

| Minutes after the order | Metric over those three seats | Retreat | Stay | Median change per seat |
| --- | --- | ---: | ---: | ---: |
| 2 | Original party damage | 607 | 10,563 | +4,324 |
| 2 | Side military exchange | −300 | −1,660 | −560 |
| 2 | Enemy civilian deaths | 4 | 12 | +3 |
| 10 | Side military exchange | +1,830 | +2,615 | −130 |
| 10 | Friendly civilian deaths | 3 | 17 | +1 |
| 10 | Enemy civilian deaths | 80 | 93 | −5 |
| 10 | Army remaining | 248 | 213 | −20 |

The ten-minute totals tell a different story from the typical fight.
On 58724 P2, enemy civilian deaths went from 44 to 69. The other two
seats killed fewer civilians. On 58714 P1 the army turned back just
24 seconds later. That side lost 16 citizens in ten minutes instead of
two, then won 36.6 minutes earlier. On 58715 P1 the party dealt 4,600
damage and lost two units against 276 damage and seven losses on
retreat. The match still went from open to a loss at 269.3 minutes,
with 189 additional citizen deaths by the paired end. Only one extra
citizen died in the first ten minutes.

At 150, 210 and 300 minutes, wins, losses and open games were 7/7/34,
12/11/25 and 15/16/17. The last two differ by one earlier win, then
one extra loss respectively. The two existing wins changed by −36.6
and +3.6 minutes. Counting the new loss as a faster finish would
reward the wrong outcome. Across all maps the paired end means moved
by +0.25 army, −0.98 workers, +3.85 civilian deaths, −138 metal, −284
spent, −16 military exchange and −120 exchange adjusted for income
excluding additions to stores. All these medians were zero.

Keep retreat as the default pending the contact check below.
The opening against a depleted enemy is real. We still need to
distinguish a valuable breakthrough from an expensive chase.

[Orders and endings](results/classic_pace_push_finish_ends.csv) ·
[Party damage](results/classic_pace_push_finish_members.csv) ·
[Both armies](results/classic_pace_push_finish_armies.csv) ·
[Outcomes](results/classic_pace_push_finish_outcomes.csv) ·
[Games](results/classic_pace_push_finish_games.csv) ·
[Map differences](results/classic_pace_push_finish_effects.csv) ·
[Summary](results/classic_pace_push_finish_summary.csv)

## A sensitivity check after first contact

Apply the [continuation rule](../../tools/classic_ai/pilots/recovery/press-opportunity.patch)
on `d47b0fff12` with `git apply -p0` before generating either variant.

On the independent maps three orders changed. Test those same
three starts, 58714 P1, 58715 P1 and 58724 P2, again through minute
105. Keep the opponent and all earlier decisions fixed. At the first
eligible decision, after judging the same local fight, have each
policy consume 0, 1, 5 or 10 random draws. Compare the
[paired scripts](../../tools/classic_ai/pilots/recovery/press_draw.py)
with and without the retreat. Verify the zero-draw run against
the original. Require the same timestamp, party and final draw in
each pair. Keep the two-minute damage and cost of the original
party and ten-minute military exchange and civilian deaths for each
side. Average within each start first. These repeats test sensitivity
to later draws. The number of independent maps stays at three.
