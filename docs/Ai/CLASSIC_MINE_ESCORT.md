# Can a small guard open the next metal mine?

A Bronze town short on iron can have six slots at a known mine and
enough workers to fill them, yet no safe way to start. Check whether
three spare soldiers can provide that protection. The purpose is more
usable metal without repeated losses or an exposed home.

## Decision under test

At `09aaeeb74c` the [strategy](../../data/ai/classic_lua/strategy.lua)
can borrow three soldiers for an empty iron or gold mine from Bronze
through Industrial. Use the ordinary land economy, at least 24 military
units, at least 18 woodcutters, 500 wood, less than 300 of that metal
and a reserve big enough to leave five available soldiers. Keep
the existing route and danger exclusions. Look just beyond the usual
40-tile home radius, through 56 tiles. Send one guard group at a time.
The [worker dispatcher](../../data/ai/classic_lua/dispatch.lua)
still checks the actual cover before assigning more miners.

Near shore, two guards must stay on station for one minute. A known
hostile warship within 30 tiles disqualifies a coastal post. Recall
the guard for a home alarm, a depleted or unused site, a tower taking
over, too few guards, an approaching fleet, five visible attackers,
or after ten minutes. Allow at least three minutes between posts.
[Tests](../../tools/classic_ai/mine_post_tests.lua) exercise the
arrival and recall rules. A post places no order for a worker, unit
or building.

## Comparison

Play 54201–54224 against `59b4a411ac`. On each map use a mirror
and replace each seat separately. Keep the [previous training
comparison](CLASSIC_TRAINING_FORECAST.md)'s PGO build, Standard,
Medium, Small Continental, 600 population, random civilizations,
Prehistoric start, even split of High and Low resources, and
300-minute cap. Keep selected replays separate. Check the first
12 maps before the second half for script errors and worker losses.

Count changed orders and guard decisions separately. Track deposits by
workers last assigned to that mine, with bonuses, through the next
20 minutes. Include any continued work after a recall and cut the
window at the next post at that site. Record on-map combat deaths of
assigned miners and guards within ten tiles. Compare total metal
delivered to the town, employment, production after changes in stock,
military strength, exchange, citizen losses and results on the same
clock. Show the effect of the first deployment separately. Keep
untouched maps in the overall numbers.

## What happened to the metal

In [the 72 games](results/classic_pace_escort_games.csv), the original
guard changed seven of 48 replaced seats on six maps. The
[results](results/classic_pace_escort_outcomes.csv) were 16 wins,
16 losses and 16 unfinished games, identical to their mirrors. The
[19 posts](results/classic_pace_escort_mines.csv) had seven windows
with a credited delivery. Those workers delivered 4,090 including
775 in bonuses, against 633 including 108 on the same clocks at
the same mines. One assigned miner died near the patch. All six
observed guard deaths happened on the way to mine 270 in the second
seat on 54207, in two separate trips. Guard deaths are counted up to
recall or ten minutes, whichever comes first. Upgrades that change a
unit ID can hide later losses in the original logs.

The [81 workers given orders](results/classic_pace_escort_workers.csv)
included 47 with a recent wood job, four on gold and one on food.
The rest had no recent recorded delivery. The shift to the new mine
did not simply take production away from other mines. In the
[combined site windows](results/classic_pace_escort_other.csv) the
other mines added 3,006 more metal, for a town-wide gain of 6,463
including the posted mines. Outside those windows the same towns
lost 8,833. The other 41 seats were unchanged.

[Twenty minutes after the first split](results/classic_pace_escort_town.csv),
the seven active seats had gained a mean 142 metal, median 129.
Production after changes in stock rose by 1,105, median 1,222.
Army count fell by five, median six. Raw military exchange fell
by 1,136, median 720. Over the [whole comparison](results/classic_pace_escort_effects.csv)
the mean effect per seat was +112 iron, −162 gold, −915 production
after stock, +54 raw exchange and −94 exchange relative to production
after stored resources. The [paired map medians](results/classic_pace_escort_summary.csv)
were zero for all five.

On 54210 the second seat gained 2,183 metal during the windows and
lost 18,104 outside. This seat alone accounted for 41,618 of the
43,924 decline in production after stock. Leaving it out would turn
the combined metal change from −2,370 to +13,551. Keep it in.
At the cap this seat had lost all its land workers and still had
19,620 wood. Its 124 fewer citizen deaths at the common cutoff
accompanied a collapse in employment.

## Separate checks on the route

The [selected comparisons](results/classic_pace_escort_selected.csv)
use different controls and overlap. Do not pool them. Compare
[the individual mine orders](results/classic_pace_escort_selected_mines.csv)
and the [first deployment](results/classic_pace_escort_selected_town.csv)
to see what the extra checks change.

* On the six coastal replays, 2,920 credits replaced 946. A guard
  recalled for a fleet left four miners dead on 53820. A ten-minute
  pause on a contested site stopped that return. On four replays
  against the coastal rule only this one changed. It lost 3,344 metal
  by the common cutoff.
* On 54207, checking visible and remembered threats along the straight
  approach still lost six guards. The actual walk curved into combat.
  At `a8143b0cb7`, also check the moving guard for contact while the
  mine has no crew. Recall on danger and apply the pause. This saved
  the three members of the first lost group through its ten-minute
  window and left zero recorded guard deaths on duty. There were
  1,442 credits at the sites against 1,200 without the extra checks.
  Both versions won. The town spent 5,240 less by the common cutoff.
* Applying those checks to three earlier games recalled the guards
  twice for the road and once for contact. These walks cost no
  guards and earned no metal. One unfinished game became a win and
  another a loss. Any gain has to come from posts that can hold the
  ground long enough to put miners to work.

## Recheck every active seat

The [direct route comparison](results/classic_pace_escort_routes.csv)
covers all seven seats that changed in the 24-map panel. Five kept the
same commands. On 54214 the win came 12 seconds sooner with one fewer
worker at the common sample. On 54207 in seat two the win came 14.2
minutes sooner. The worker and combat figures use the earlier finish.

Compare the corrected guard directly with the [original mirror](results/classic_pace_escort_checked.csv).
The [18 posts](results/classic_pace_escort_checked_mines.csv) include
one fewer trip on 54214. They brought in 4,677 credits including 867
bonus, against 633 including 108 on those clocks. One miner died.
No guard death was recorded during a shift. See also the
[town at ten, twenty and forty minutes](results/classic_pace_escort_checked_town.csv).
Each launch opens a new window at that mine. Check the window times
before comparing the credit with another route.

| Change at the last shared sample | Mean of seven | Median of seven | Positive | Negative |
| --- | ---: | ---: | ---: | ---: |
| Iron | +739 | +2,371 | 5 | 2 |
| Gold | −785 | +179 | 4 | 3 |
| Production after stock changes | −6,077 | +776 | 4 | 3 |
| Military exchange | +1,178 | +170 | 4 | 3 |
| Exchange adjusted for relative production after stock changes | +682 | +436 | 4 | 3 |
| Citizen deaths | −25 | −10 | 1 | 5 |

Results at the cap were unchanged on all seven. One loss, four wins
and two games still open. The 54210 collapse accounts for 41,618 of
the combined 42,540 drop in production. It also accounts for 35,295
of the net 8,245 improvement in military exchange. Both totals are
sensitive to the same game. A follow-up should judge whether the
workers actually supply the new metal and what it costs to get there.

## Independent comparison

Freeze the corrected guard on top of `9bd3b9ebf7` and play
54601–54624 with the same protocol. The 48 changed seats get the
same gun upgrades as the control. Compare the per-map margin at
300 minutes, the costs at first contact, the posted mines, the rest
of town and the last common sample. Include unused posts. A miner
dying at a site or a guard lost on the way costs real production.
Check the first new command and keep the seven replays separate.

## Confirmation on 54601–54624

Only six seats on six maps changed. Of eleven
[posts](results/classic_pace_escort_confirm_posts.csv), four ended
on contact, three because of the route and one after a reassignment.
No assigned guard died on duty. Ten post windows produced no metal
under the guard policy. On the same patches in the same windows the
reference delivered on five occasions. Deliveries fell from 2,068 to
745 and the number of dispatched workers who delivered fell from
12 to seven.

Other mines in these towns delivered 66,947 versus 66,488 over the
combined post windows. The change cost metal on the actual sites
and brought no compensating gain elsewhere. See the
[workers](results/classic_pace_escort_confirm_crew.csv),
[town windows](results/classic_pace_escort_confirm_town.csv)
and [accounting across all mines](results/classic_pace_escort_confirm_other.csv).
There are only three comparable towns at 20 minutes after the
first change and two at 40, so use the matched full-game figures
for longer comparisons.

Across the [72 games](results/classic_pace_escort_confirm_games.csv)
the changed side went 7–7 with 34 open at minute 150, 13–14 with
21 open at 210 and 17–17 with 14 open at 300. Every map finished
with the same [margin](results/classic_pace_escort_confirm_outcomes.csv).
At the last common sample the mean changes were −445 metals, −751
spent, +209 military exchange, −101 adjusted exchange after allowing
for retained wood, and 1.23 more citizen deaths. All five median
map changes were zero. See the
[seats](results/classic_pace_escort_confirm_effects.csv) and
[map estimates](results/classic_pace_escort_confirm_summary.csv).

Leave the empty-mine escort off. Guarding a staffed settlement is
a separate decision. In this trial keeping the escorts alive was
easy, but the crews rarely got a productive shift out of the trip.
