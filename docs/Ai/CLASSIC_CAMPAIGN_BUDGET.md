# Paying for defense and choosing battles

Use [relative military exchange](CLASSIC_EXCHANGE.md) to assess the
strategy across a full game. A defender can still make a bad tactical
choice while fighting for a wealthy player. Price that local fight
using raw exchange and follow the actual objective. Only the analyst
can see both players' deposits. The player can observe its own income,
producers and units, enemy sightings and remembered defenses.

## Which battles to take

For a large push from Bronze through Industrial in the standard
land economy, price the units about to depart. Keep the home guard
and anyone over the 48-unit limit out of both the bill and the
strength calculation. Count every proposed unit, even if damaged
or obsolete. For each resource, divide the cost at current prices
by deposits over the last 60 AI steps. The largest ratio is the
time to replace the resources, in income windows of about a minute.
The measure excludes stock and the time spent in training queues.
Count each completed producer once across eligible classes.

| Income and production | Required power against the army and towers |
|---|---:|
| At most four windows, three or more producers and at least 75% of the force still trainable | 125% |
| Other cases up to six windows with at least two producers | 150% |
| Slower, missing income for a needed resource, or fewer producers | 200% |

Power adds current hit points times attack for each soldier. The
known enemy army and nearby towers retain the previous valuation.
The home alert, target, population, epoch and cooldown tests still
apply. A small raid can still strike an exposed mine. Other ages,
Deathmatch, islands, planets and personalities outside the split
economy retain the previous launch rule.

Read `army.push look` with `army.push sent`. The review names
the candidate pool `n`, proposed count `send`, strength of that
column `power`, required percentage `margin`, estimated replacement
seconds `pay`, limiting resource `slow`, distinct producers `sites`
and replaceable headcount `trainable`. Missing income gives
`pay=-1`. Outside the pricing rule `slow=off` and the strength
test still uses the eligible pool. A review can pass while another
operation is out. Count departures from the second message only.

### Matched games

[Sixteen maps](results/classic_afford.csv) compare 770d1320b5
(`field`) with b2f17f2e7b (`afford`). Use the
[standard starts and seats](CLASSIC_PURCHASING.md#reproduction).
Both finished with four wins, two losses and ten time limits. Both
reached Bronze by the shared cutoff on the same 14 maps with the
same timing. Seven maps improved both measures of military trade,
two regressed and seven had unchanged trade.

| Change per map | Mean | Median |
|---|---:|---:|
| Relative military exchange | +1,221 | 0 |
| Relative trade in the last ten minutes | −456 | 0 |
| Raw military exchange | +1,047 | 0 |
| Deposits | −583 | 0 |
| Net advantage after losses | +3,248 | 0 |
| Civilian combat deaths | −0.94 | 0 |
| Enemy civilian combat deaths | +15.5 | 0 |
| Workers | +3.62 | 0 |
| Soldiers | +18.38 | 0 |

[Departure records](results/classic_afford_departures.csv) count
42 → 34 pushes, 292 → 301 raids and zero new sorties during alerts.
The previous rule included the guard and surplus units when deciding
whether to send. Eight departing columns had less than 125% of the
estimated resistance. The new rule sent none that weak. Of the 31
priced departures, eight used the 125% margin, 14 used 150% and nine
used 200%. All had exactly the proposed strength and headcount.
Eleven would have missed a fixed 200% test on the departing troops.

Completed enemy buildings lost to the candidate rose from 975 to
1,165, including 80 → 111 guard towers and 45 → 51 walls and gates.
This counts all losses credited to our seat by the common sample.
Any friendly unit could have made the final hit. Trade regressed on
2940 and 2943, and on 2939 we lost 18 more civilians despite stronger
trade. The late trade and unused troops warrant further tests.

### How the rules were chosen

The [small screens](results/classic_pressure_assaults.csv)
start with 2935, 2947, 2932 and 2941. The second set uses 2942,
2939, 2944 and 2943. These eight maps appear in the sixteen above.
Compare each trial with `field`. Each pair of numbers shows the
mean and median change in relative military exchange.

| Rule | First four | Second four |
|---|---:|---:|
| Ease the mobile strength requirement for fast replacement only | 0 / 0 | |
| Veto expensive pushes and some town raids | −3,639 / 0 | |
| Apply 200% to actual troops leaving | +4,282 / +1,913 | −386 / −721 |
| Set the margin by replacement time | +4,053 / +2,422 | +1,365 / +1,916 |

The first two trials used the previous pool test as a starting
point. The first left the tower requirement alone. The second
added a strength veto in poor circumstances for a push or a raid
heading to the known town. It cost 15,888 relative exchange on
2935. The last two use only the departing force. The production
implementation of the last trial matched the pilot's ticks and
economy tables on all eight maps.

### Siege requests

When the enemy has towers, a column that can replace its resource
cost in six windows and beat the known mobile force by 25% can
request two to four ranged siege weapons. In the broad `battery`
pilot, strategy also moves eligible guns forward in the roster
and permits an armed attack at a lower threshold. The
`purchaseonly` pilot removes both changes to launch decisions.
The `assemble` pilot allows up to 150 seconds to gather the guns
and sets a higher inventory ceiling. These three tests used the
previous launch rule as their base.

| First four | Relative trade | Raw trade | Deposits | Civilian losses | Army |
|---|---:|---:|---:|---:|---:|
| Broad pilot | +10,038 / +9,956 | +7,081 / +7,185 | +5,129 / +2,244 | −3 / −4.5 | +20 / +23 |
| Purchase only | +12,265 / +14,411 | +8,941 / +10,905 | +5,863 / +2,730 | −8.25 / −6 | +17.25 / +28.5 |
| Wait to assemble | +8,645 / +6,815 | +7,700 / +9,345 | +5,537 / +189 | −9.75 / +4.5 | −40.75 / −36 |

The [instrumented runs](results/classic_battery_departures.csv)
matched the corresponding game ticks and economy tables exactly.
In the target eras Classic owned a siege weapon at 11 of 14 push
departures. Only one departure had an unassigned weapon. Two of
13 attacks against known towers left with a gun. None had a pair.
The broad pilot sent guns with six of 12 fortified attacks and
three left with at least two. Enemy towers lost rose from 23 to 55,
walls and gates from 14 to 37. These counts stop at the last shared
sample, including on 2932 where both the broad and purchase-only
variants won and the original timed out.

On [four additional starts](results/classic_battery_repeat.csv),
run the broad pilot and the baseline with the same militia search
fix described below (`batterycache` and `fieldcache`). Both won on
2944, where the trial won 21 minutes 40 seconds earlier. The other
three games timed out. Deposits rose on all four. Relative military
exchange improved on two, with a mean of +4,072 and a median of
+4,416. Raw trade changed by +2,530 on average and −408 at the
median. [Enemy losses to this player](results/classic_battery_repeat_departures.csv)
rose from 226 to 305 buildings, including 24 → 35 towers. The four
maps include both +18,944 in relative trade on 2939 and −11,489
on 2942. The aggregate gain does not guarantee success against
every defense.

### Ordering artillery before the town attack

On 2932 the first observed request came as a column of 33 departed
without its guns. Ordering siege when enough troops are ready can
miss the attack it is meant to support. We repeated the experiment
with the actual departing power in the decision and the normal tower
penalty. These are pilots.

[Paired results](results/classic_campaign_siege.csv) and
[departures](results/classic_campaign_siege_orders.csv) track the
first four maps (2935, 2947, 2932 and 2941) and four further cases
(2942, 2939, 2944 and 2943). A pair means at least two guns on the
same large assault. Raids and the other scheduled armies are separate.

| Pilot | Change | Large assaults | With guns | With a pair | Guns on assaults | Guns on raids |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| combine | Request when the assault has the mobile advantage | 10 | 0 | 0 | 0 | 38 |
| escort | Choose eligible guns before pricing the column | 11 | 6 | 1 | 7 | 36 |
| gunsave | Also withhold guns from small raids while a request is active | 11 | 2 | 0 | 2 | 29 |
| provision | Request as soon as a defended town is known | 11 | 6 | 2 | 10 | 31 |
| provision, additional four | Same rule on further maps | 9 | 2 | 1 | 3 | 27 |

Delayed requests alone raised mean relative exchange by 1,487 and
median by 3,421 over the income-based release. They left 39.75
fewer soldiers on average and armed none of the large attacks.
Compared with that trial, holding guns back from raids cost 13
additional civilian deaths on average, 13.5 at the median. It
also reduced deposits on all four maps.

For `provision`, check the target every 30 seconds from Bronze
through Industrial. At 20 or more soldiers, request one gun per ten
troops up to four when a wall, gate or tower is known near the
objective. The whole target must fit within three recent income
windows for every resource it needs. Credit owned weapons and paid
training. Cancel the request on a home alert or a retired objective.
Use the same roster selection as `escort`.

Over eight comparisons with the income-based release, civilian deaths
fell on all eight. Deposits and the net lead after losses improved on
seven. Bronze timing stayed fixed. One win came 19 minutes 6 seconds
earlier on 2944. The other seven games on both sides hit the time
limit. All four cases with a lower final epoch reached the time limit.
Both policies took out roughly the same number of guard towers
(64 and 60) and buildings (592 and 592).

| Change across eight maps | Mean | Median |
| --- | ---: | ---: |
| Raw exchange | −1,094 | −968 |
| Relative exchange | +921 | +183 |
| Deposits | +8,072 | +6,206 |
| Net deposit advantage after losses | +10,446 | +10,237 |
| Civilian combat deaths | −18.25 | −13 |
| Enemy civilian combat deaths | +3.13 | +8.5 |
| Workers | +10.38 | +8.5 |
| Soldiers | +5.38 | −2.5 |
| Buildings lost | −12 | −4 |

### Checking the other eight maps

In the [full provision trial](results/classic_provision_full.csv)
one win on 2937 became a time limit. The other 15 outcomes stayed
the same. At the common sample on 2937, the baseline had already
eliminated the enemy's land workers while the trial still faced
129. At the trial's own time limit, Classic had 224 land workers
and 275 troops. Its opponent was down to three boats, no land
workers and one soldier. This was a much slower finish. The game
still counts as a timeout.

Both policies reached Bronze at identical times on the same 14
maps. The other eight maps changed the estimate. Their mean
net advantage after losses fell by 7,177 with a median of −6,748.
Including the first eight, the full changes were as follows.

| Difference from the income-based release | Mean | Median |
| --- | ---: | ---: |
| Raw exchange | −1,329 | −513 |
| Relative exchange | −740 | −536 |
| Deposits | +2,972 | 0 |
| Net advantage after losses | +1,635 | +1,529 |
| Civilian combat deaths | −8.38 | −6 |
| Enemy civilian combat deaths | −18.25 | 0 |
| Workers | +5.25 | 0 |
| Soldiers | −1.44 | 0 |

[Across those 16](results/classic_provision_departures.csv),
guard tower kills fell from 99 to 88, walls and gates rose from 51
to 69 and buildings fell from 1,119 to 1,030. Seven of 34 large
assaults carried at least two guns. Of the 33 that faced tower
resistance, only 17 carried even one. Small raids carried a total
of 103. The pilot changes the balance of attacks and remains off.

On the first four maps, [a separate audit](results/classic_provision_audit.csv)
matched every tick and economy sample of the pilot. At nine eligible
large departures the player had 19 guns in all, counting a survivor
again at each departure. All were classified as soldiers. Ten went
with the push. Six belonged to other offensive groups, including one
group waiting to form. Two were held outside the listed groups. One
was free but over 40 tiles from town. There were no paid guns in
training at the nine checks. Waiting for a nearly completed gun would
have changed none of them.

### Scheduled land armies

[Individual departures](results/classic_provision_marches.csv) include
the other land armies ordered by strategy. They can take guns before
a push is proposed. Across 16 maps the baseline sent 86 such armies
with 74 guns, the trial 82 with 86 guns. The median column grew
from 16.5 troops to 18. Count only columns with a full three minutes
of observation for the table below. Follow the original members
through upgrades and reassignment. Guns are ranged artillery.
Military exchange is the raw list cost of opposing military kills
less the cost of members lost. Civilian and building kills are separate.

| Policy | Guns per departure | Armies | Members | Killed by towers | Towers destroyed | Civilian kills | Raw exchange |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Baseline | 0 | 40 | 1,029 | 90 | 0 | 108 | −485 |
| Baseline | 1 | 15 | 390 | 9 | 1 | 11 | +2,075 |
| Baseline | 2+ | 26 | 434 | 3 | 0 | 4 | +645 |
| Provision | 0 | 38 | 946 | 65 | 0 | 61 | +675 |
| Provision | 1 | 19 | 331 | 8 | 1 | 20 | +550 |
| Provision | 2+ | 22 | 575 | 11 | 8 | 8 | +5,010 |

The eight towers fell on five different maps. The groups have
different sizes, targets and conditions. A unit can leave more than
once, so these costs must stay separate from player totals. Test the
choice of companions directly. Backing the whole purchasing rule
on the strength of these individual outcomes would miss what
happened elsewhere.

### Crowded defense and replay checks

The first broad pilot on 2939 exceeded the Lua instruction limit
four times during a late defense. At 9,834,383 ms Classic chose
94 of 186 available soldiers against 92 visible attackers. It
repeated a distance scan for each soldier. Indexing raiders by
column and remembering the answer for each occupied tile kept
the original tie order. That replay reached a second defense at
9,851,426 ms with 238 soldiers available and 61 selected. Computing
each distance to the attacked site once before the sort resolved
the remaining overrun. The 300,000 instruction limit is unchanged.

Exclude both failed games. The complete run first differs from
each failed run on the first sampled tick after that run's first
error. The other three pilot games and all four controls retained
identical ticks and economy tables. To replay, take `militia.lua`
from 9b67131c26 on both sides of this four-map comparison. The
[firing line tests](../../tools/classic_ai/militia_line_tests.lua)
check the defending roster, nearest targets and original tie order
against direct searches. They cover both formation sizes.

A separate 2932 save check using the indexed search before the sort
change resumed at 3,984,769 ms and 4,490,006 ms. It matched all
2,943 and 2,351 remaining ticks respectively through 6,500,111 ms.

## The staffing gap

Strategy preserves the due time of an attack postponed during a home
alert. Purchasing normally enables worker production only when the
next attack is sufficiently far away. On 2936 and 2946 that timer was
overdue even though dispatch had suspended departures. We found 15
and 17 half-minute observations respectively with unfilled jobs,
population room, food for a hire, no paid or pending hire and the
worker rule disabled during an alert. On 2936 at 98.5 minutes the gap
was 48 with 6,261 food and two completed producers. These observations
can cover a single long delay.

[The paired records](results/classic_pressure_defense.csv) include the
two losses above and controls on 2935 and 2943. For each metric the
first number is the mean paired change, the second the median.
Positive civilian losses mean more citizens died in combat.

| Trial | Relative trade | Raw trade | Deposits | Civilian losses | Workers |
|---|---:|---:|---:|---:|---:|
| Allow the usual hire batch during defense | +3,050 / +3,473 | +1,739 / +1,605 | +1,292 / −111 | +18.75 / +17 | −4.25 / −2 |
| One per covered idle center | +1,008 / +2,508 | −340 / +1,868 | +2,781 / +602 | +22.75 / +19.5 | −7.5 / −6 |
| Ignore the attack timer for worker eligibility | −2,340 / +2,330 | −2,528 / +268 | −4,495 / −417 | +44.25 / +22.5 | −16.75 / −4.5 |
| Also ignore the timer for advancing | −3,522 / +2,628 | −3,315 / +773 | −4,762 / −417 | +54.75 / +27.5 | −17.25 / −9 |

The usual batch on 2936 raised hires during the collapse from 59
to 94. Combat deaths increased from 84 to 118. A covered training
site still leaves the next walk and the workplace to defend.
The two eligibility changes hurt 2935 particularly badly, costing
179 and 211 additional civilian lives. Changing permission to
recruit affects other choices in the personality budget. Continue
investigating worker safety independently of the need for replacements.

## Defenders during an advance

On 2936 Classic stopped training soldiers for roughly ten minutes
while it was saving for Bronze. At minute 80 it had one soldier, 101
workers and over 4,000 food. Both iron and gold still fell short of
the 1,320 reserve. The emergency rule could lend a limited amount
to an existing request. It did not look for an affordable alternative
when that line was blocked.

The trials check every five game seconds from Copper during a home
alert with fewer than eight soldiers, estimated threats stronger than
our army and no military training in progress. Apply the usual orders
first. An alternative must use a free producer, be trainable and
affordable now, and leave at least two citizen food costs. Each
accepted soldier is accounted for once.

* **alternate** requires the full advance reserve on each resource
  the candidate costs. The first free choice on 2936 came at
  86:40.226. Classic trained a maceman. It held out another nine
  minutes before losing and still had no workers at the shared cutoff.
* **payback** projects the longest remaining wait by resource from the
  last 60 AI steps, capped at ten minutes. For each resource the
  soldier would take below reserve, require at least twice that price
  in recent income. The remaining deficit must be recoverable one
  minute before the projected deadline. The first order was a bowman
  at 79:40.592, followed by a maceman. At minute 110 Classic had 94
  workers, seven troops and Bronze. The original still had 50 workers,
  three troops and Copper. At the common cutoff it had 49 more
  workers, 88 fewer civilian combat deaths, 16 fewer buildings lost,
  12,232 more deposits, +6,880 raw and +9,069 relative exchange.
  It still lost, 15 minutes 11 seconds later.
* **bunker** also admits an existing request and permits a dip into
  the reserve with fewer than four soldiers even if the resource
  cannot be replenished in time. On 2936 it failed to reach Bronze
  at the common cutoff and saved fewer citizens than the forecast.
  On 2902 the six extra orders used scarce gold and the town fell
  almost eight minutes earlier. It had 22 fewer workers at the
  matched cutoff despite recording 21 fewer civilian deaths.

Only 2936 changed in the first four forecast games. Another four
Low starts on 2902, 2903, 2909 and 2913 matched the original. The
checks fired on 2902 and 2909 but found no eligible purchase.
These maps come from earlier experiments with collapsed towns and
use today's policies. The median effect of each trial was zero.
The evidence for the forecast so far is the recovery on 2936.

### Copper offsets

[Matched draws](results/classic_defense_offsets.csv) vary the stream
at Copper by 0, 1, 5 and 10 draws. The forecasts on 2902 still placed
no alternative orders. On 2936 the corresponding changes in relative
exchange were +9,069, +2,918, +2,132 and −8,928. The last one turned
a loss into a time limit and preserved 107 more workers. Offset five
cost 46 workers despite the better trade. Across those four versions
of 2936 the mean and median net advantage after losses improved by
10,521 and 10,382, respectively. Civilian deaths fell by 37.25 and
46. This is still one responsive map.

### Emergency defender default

The forecast is now the default in 879e72878d (`solvent`).
It runs after the normal requests and existing relief pass, with
room in the population. An outstanding request or a paid soldier
cannot be counted a second time. The [first screen](results/classic_defender_screen.csv)
used `backstop`. Only 2936 changed. The release repeated the same
ticks and economy on 2936, including one bowman and 22 macemen.
Nine of these used no reserve, 13 used iron and one used gold.

In the [16-map release replay](results/classic_defender_forecast.csv)
against 2dd991aa7b, 15 maps matched every tick and economy sample.
The extra defense raised the number reaching Bronze at the common
cutoff from 14 to 15. Timing on the other 14 was unchanged. Both
sets finished with four wins, two losses and ten time limits.
The average changes were +567 relative exchange, +430 raw, +765
deposits, +1,659 net advantage after losses and 5.5 fewer
civilian deaths. All medians were zero. The recovery on 2936
accounts for the whole difference.

All 16 controls also matched the earlier `afford` ticks and economy
after both militia changes. These panels use the
[standard 16 starts](CLASSIC_PURCHASING.md#reproduction).

## How much longer should a winning column stay?

Fourteen of the 34 large assaults in the income-based release turned
back below 60% of their initial power. In 13 of those cases they
still had more than twice the nearby opposition's power. One had no
visible opposition. Ten of the 13 had a 125% or 150% departure rule.

The `presson` trial lets these two kinds of column keep fighting
down to 40% or 48% respectively. Require an actual enemy below half
our strength, half of the original soldiers alive, an army count at
least 12 larger than the starting column and no home alert. The
`anchor` variant also required 12 other armed soldiers at half health
or above within 20 tiles of home. It matched every tick and economy
sample of `presson` on these four maps.

The [first changed column](results/classic_pressure_columns.csv)
in each pair left home with the same roster and made the same moves
until the normal order to withdraw. The log prefixes match through
41,590 to 79,403 lines. Deltas include the trip back home. Enemy
workers and buildings count kills attributed to that column.

| Map | Sent | Alive at decision | Extra seconds before retreat | Extra enemy workers | Extra buildings | Change in troops back | Raw trade change |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 2942 | 22 | 18 | 4.1 | 0 | 0 | 0 | 0 |
| 2941 | 48 | 39 | 20.5 | 24 | 2 | −8 | −620 |
| 2940 | 31 | 17 | 4.1 | 0 | 0 | 0 | 0 |
| 2947 | 33 | 19 | 41.0 | 3 | 1 | −1 | −10 |

Over the [whole games](results/classic_pressure_continue.csv),
mean and median relative exchange changed by −1,028 and −1,546.
Raw exchange changed by −1,845 and −2,728. Net deposit advantage
after losses improved by 1,758 and 4,433. Enemy civilian losses rose
by 37.25 and 51. Own civilian losses fell by 2.25 and 2.5.
[Credited tower kills](results/classic_pressure_continue_departures.csv)
rose from 33 to 42 and buildings from 419 to 423. The win on 2940
came 7 minutes 5 seconds sooner.

These were selected cases where the existing policy pulled back.
Even the strong direct result on 2941 had a worse final relative
exchange and 36 fewer enemy civilian deaths after the games diverged.
Keep the 60% default for now. Check whether the column has a valuable
target in reach before asking it to spend more soldiers.

Use [pressure_orders.py](../../tools/classic_ai/pilots/recovery/pressure_orders.py)
with the runs directory, paired panel and a new CSV path. It rejects
an earlier difference, unequal forces, an incomplete roster, a missing
return or a casualty attributed by tile alone.

The [exposed target trial](results/classic_pressure_targets.csv)
required three visible workers within 15 tiles of the column and
capped the extension at 42 seconds. All four first decisions still
changed. Every recorded result of the first changed column matched
`presson`, including the decisions that accomplished nothing.
Over the whole games, relative exchange fell by 1,037 on average
and 1,486 at the median. Net advantage fell by 1,261 and 1,603.
Seeing workers nearby did not distinguish the attacks worth extending.

## Why ready economies missed an advance

On 2939 the army was ready to prepare Industrial by minute 152.3
but the manager's original timer ran to minute 214.8. The accelerated
deadline only triggered a check. The old timer still controlled
permission to order prerequisites. Classic spent its final 33 minutes
missing two qualifying buildings, with 6,814 gold and 5,999 iron left.
The matched Low replay confirmed zero of two requirements credited,
no request and no manager permission at the cutoff. A first diagnostic
with High resources was excluded.

The [two four-map trials](results/classic_prerequisite_trials.csv)
start from `provision` on 2942, 2939, 2944 and 2943.

* **Deadline** opens the old requirement chooser at the effective
  deadline. On 2939 it picked a fortress outside the available
  building list and a dock. Only the dock entered the construction
  queue. On 2942 it asked for two more docks when it already had
  three. Both players were still one prerequisite short at the end.
* **Land** credits qualifying queued buildings and foundations.
  It requests one useful, affordable local building at a time
  and checks again in 30 seconds. The usual builders still choose
  a site and a worker. On 2939 the Industrial order came at minute
  159. On 2942 the siege factory and stable also cleared both
  requirements. These two maps reached Industrial, and 2943
  reached World War I. 2944 matched the entire control.

The three affected maps gained an epoch each. At the common cutoff
2942 had 105 fewer troops, 2939 had 92 fewer and 2943 had 103 fewer.
The first two were still more than four times the opponent's power.
On 2943 the army's strength rose from 3.62 million to 4.80 million
but it lost 4,630 more in soldiers and relative exchange fell by
8,716. All four outcomes were unchanged. Mean and median relative
exchange were −1,390 and +585. The recent changes were +832 and
+650. The next comparison removes the experimental siege purchases
and tests the rule with the released economy.

## Who reaches the fight

The roster release at 172d2f27cb (`census`) reproduced all ticks
and economy samples on the 16 maps from 2932 through 2947 against
the previous default (`solvent`). During planning it checks identity,
ownership and garrison status without mutating other groups. Only a
departure transfers an upgraded member. This matters when the old
handle and the new one are both visible.

Of [34 town attacks](results/classic_roster_departures.csv), 32
faced estimated tower resistance. Six of those 32 brought a ranged
siege weapon. Three had a pair. The town attacks brought nine guns
altogether, smaller raids brought 66 and [scheduled armies](results/classic_roster_marches.csv)
brought their own. A gun can serve on more than one trip.

Use [the individual attacks](results/classic_roster_attacks.csv)
to distinguish a useful recall from a unit that failed to engage.
Three columns turned back within 17 seconds when a home alert
interrupted the approach. Five received a stalled order. The latter
include two on 2939. Of 48 soldiers each, only six and three landed
a hit. On 2940 both stalled columns had already killed 17 workers
each. A recall is a reason to look at the actual fighting. The
same reason can follow very different battles.

```sh
python3 -IB tools/classic_ai/pilots/recovery/assault_panel.py runs panel.csv attacks.csv
```

The report follows each town attack through upgrades, withdrawal
and release. It joins the actual send with the price check from the
same tick. An earlier review does not count. A missing gun count is
unknown. `supporting` is the ID of an existing raid when strategy
explicitly backs it up. `recall` is the dispatch decision and `why`
is how the group finally ended. Use `complete` to distinguish
release from reaching the sample cutoff. The military cost here is
the raw value of credited kills less member losses. The deposit
comparison belongs to the whole game.

## Timing qualifying buildings

The [16-map replay](results/classic_advance_readiness.csv) leaves
siege purchasing at its released setting. Once the effective
advance deadline arrives, `ageworks` tries to fill missing building
requirements through the normal construction queue. It makes at
most one request per 30 seconds and counts queued copies and
unfinished sites. Eight maps had requests. No map changed winner
or time limit. Both policies won four games, lost two and hit ten
limits. The same 15 games reached Bronze at the same times.

| Bronze through Industrial at the shared cutoff | Released | Immediate |
|---|---:|---:|
| Half-minute views still short after the first five minutes | 282 | 173 |
| Extra siege factory and stable requests | 0 | 15 + 7 |
| Advance orders | 65 | 70 |
| Payments | 59 | 63 |
| Advances completed | 59 | 63 |

These [stage counts](results/classic_advance_stages.csv) can include
several epochs per map. A missing building can coexist with a
resource shortfall. A view is an observation, not time attributed
solely to that building.

Four games gained one epoch each. Average military strength rose
203,412 but army size fell by 17.81 soldiers. Mean deposits rose
95, raw exchange fell 582, relative exchange fell 1,057 and the
net resource advantage fell 3,451. Median changes for these
measures were zero. Opponents lost 18.5 fewer workers per game,
[971 buildings instead of 1,165](results/classic_advance_departures.csv)
and 91 towers instead of 111. The immediate policy stays experimental.

Two follow-ups on 2932, 2939, 2934 and 2938 give other construction
up to five minutes to satisfy the requirement. Both stop waiting
at the original deadline or if an opponent is ahead. `pricedage`
also acts early if the current income could finance the next
epoch within five minutes. Only 2939 differed between these two
tests. These figures are means and medians of the four paired
changes from `census`.

| Trial | Relative exchange | Net resource lead | Civilian deaths | Extra epochs across four |
|---|---:|---:|---:|---:|
| [Immediate](results/classic_advance_readiness.csv) | −4,547 / −2,737 | −11,194 / −13,644 | −1 / +2.5 | 3 |
| [Wait](results/classic_advance_grace.csv) | −418 / +39 | +940 / +394 | −3.5 / −3 | 0 |
| [Income and time](results/classic_advance_price.csv) | +641 / +365 | +2,282 / +394 | −5.75 / −3 | 1 |

### What happened after the order

On [all sixteen maps](results/classic_advance_forecast.csv), the
five-minute forecast (`pricedage`) made [ten building requests](results/classic_advance_forecast_stages.csv)
on five maps. All five delivered more resources and finished with
a smaller, weaker army at the common cutoff. Across the panel net
lead rose 787 and relative exchange rose 162 on average. Both medians
were zero. Only 2939 completed an extra advance. Only 2942 turned a
timeout into a win. That same map was close enough to flip with the
reinforcement and late artillery changes tested separately.

[Training receipts](results/classic_advance_forecast_training.csv)
start with the first project in each pair. The army and loss counters
use the last simultaneous economy sample before it. Read each cell as
`census` then `pricedage`.

| Map | Soldiers queued | Army losses | Soldiers at cutoff | Reports holding gold |
|---|---:|---:|---:|---:|
| 2932 | 177 → 108 | 140 → 100 | 235 → 215 | 0 → 23 of 76 |
| 2933 | 45 → 13 | 17 → 31 | 97 → 39 | 0 → 12 of 13 |
| 2934 | 59 → 20 | 46 → 35 | 81 → 64 | 0 → 8 of 12 |
| 2939 | 81 → 165 | 36 → 164 | 347 → 321 | 0 of 48 |
| 2942 | 14 → 14 | 11 → 13 | 138 → 133 | 17 of 26 |

On 2933 and 2934 the new sites enabled the age order before the
player could pay for it. The army then competed with the full
metal reserve. On 2939 losses rose despite much more training.
Another trial [lent the army resources](results/classic_advance_short_refill.csv)
that could be replaced a minute before the limiting resource,
once per ten seconds. It [failed to increase soldier orders](results/classic_advance_short_refill_training.csv)
on any of the three maps. Keep the timing and reserve decisions separate.

Feed the stages file to [advance_windows.py](../../tools/classic_ai/pilots/recovery/advance_windows.py).
It counts the actual increase in each successful training command
from the first project through the common cutoff. Soldiers include
artillery. Citizens and all other classes are separate. Queueing
does not guarantee completion. A refusal, an order still waiting
and a cancelled trainee have different effects. A hold is one
purchase summary with at least one unit waiting on that resource.
The same resource can have a shortage and a hold in one summary.

### Thirty more minutes on 2933 and 2934

Repeat from Prehistoric with the original High start and a 210-minute
limit. The [full reserve](results/classic_advance_extended.csv)
is `pricedage` with the longer limit. The [quarter-income trial](results/classic_advance_quarter.csv)
also allows one training order at an idle producer, when the city
has requested a qualifying building in this epoch and the advance
still needs at least two minutes of income. It protects food for two
citizens and stops once the field army is twice the usual standing
limit. For each resource below the reserve after purchase, spend at
most one quarter of cumulative new deposits since the first eligible
order. Both trials use `census` as the control.

| Map | Policy | Industrial paid at minute | Army at 180 | Army at 210 | Epoch at 210 | Soldiers queued |
|---|---|---:|---:|---:|---:|---:|
| 2933 | Control | 193.1 | 97 | 141 | 8 | 174 |
| 2933 | Full reserve | 183.0 | 39 | 91 | 9 | 110 |
| 2933 | Quarter income | 185.0 | 63 | 115 | 8 | 141 |
| 2934 | Control | 195.7 | 81 | 159 | 8 | 172 |
| 2934 | Full reserve | 188.1 | 64 | 64 | 9 | 119 |
| 2934 | Quarter income | 192.3 | 65 | 109 | 8 | 135 |

The [full reserve orders](results/classic_advance_extended_stages.csv)
brought both players to epoch nine just 30 seconds before the cap.
[Quarter-income orders](results/classic_advance_quarter_stages.csv)
started the second advance later, with neither paid at the cutoff.
Training over the same windows is recorded for [full reserve](results/classic_advance_extended_training.csv)
and [quarter income](results/classic_advance_quarter_training.csv).
The latter pilot admits ships as well as land troops. One of the
additional orders on 2933 went to a galleon. Prices in the pilot
are actual player costs. A printed `reason=nil` means the normal
queue entry provided the purpose. The accepted receipt determines
whether a purchase happened.

On 2934 the full reserve lost 8,631 net resources and 23 additional
civilians relative to the control. The quarter rule gained 1,431
net but lost 32 additional civilians. Neither finished the game.
Keep the original policy while comparing pressure on the field
and the capacity to pay for consecutive advances.

## Reinforcing a raid

When a raid is still attacking the same opponent, a second army
can now attack the town. Strategy keeps the home alert and all
ordinary checks. It also requires twice the estimated resistance,
replacement within six income windows, at least two producers
and 12 other armed units within 20 tiles of home with at least
half health. With the current reserve and limit this needs 60
eligible soldiers and sends 48. It never starts a second raid.

The [first trial](results/classic_reinforce_trial.csv) counted
a raid on its way home. On 2942 a push set off 26 seconds after
withdrawal began. The released rule at 938dd2cb70 (`reliefwave`)
requires a nonempty group still on its raid task. On that map it
waited for the group to clear before the normal departure, and
reinforced two later raids.

The [16 paired games](results/classic_reinforce.csv) against
`census` changed five maps. Four gained net resources and one
lost 1,933. Mean net lead rose 1,052, military exchange fell 239
and relative exchange fell 137. All three medians were zero.
Civilian combat deaths changed by −0.25 for us and +9 for the
opponent on average. No departure violated a home alert.
2942 became a win 30 seconds before the time limit despite a
3,115 decline in raw exchange. Two existing wins came 415 and
48 seconds sooner. This makes five wins, two losses and nine
timeouts. A single additional finish is weak evidence for a
change in win rate.

At the common cutoffs, [town departures](results/classic_reinforce_departures.csv)
went from 33 to 36. Of [nine orders to reinforce](results/classic_reinforce_attacks.csv)
only one brought a ranged siege weapon. Eight columns got to fight
and one had only 38 seconds before the cutoff. Together they lost
67 soldiers and killed 60, with raw exchange −145. They also killed
161 civilians and destroyed 109 buildings. Four were still out at
the cutoff. These are the participants' totals. Some of the same
soldiers would have fought anyway.

With [one extra Copper draw](results/classic_reinforce_draw.csv)
on 2942, 2941, 2940 and 2939, both versions won only 2940. It ended
48 seconds sooner with reinforcement. Relative exchange fell 243
and net lead fell 1,282 on average. On 2942 the [last column](results/classic_reinforce_draw_attacks.csv)
left 20.5 seconds earlier, traded better (+430 against −980) and
destroyed 26 buildings against 11, but killed only 15 workers
against 71. All 48 participated on both sides of that comparison.
This is a different outcome even with the same map and healthy
participation.

### Sensitivity to later decisions

The [three-draw repeat](results/classic_reinforce_draw3.csv) used
the released code on the same four maps. Both versions won 2940 and
timed out on the others. The clock and all three extra draws matched
in each pair. Mean and median changes were −204 and −61 in relative
exchange, −181 and +25 raw, and −44 and +126 net resources. On 2941
the [last two columns](results/classic_reinforce_draw3_attacks.csv)
departed during the same raid. Only three soldiers in the last
column landed a hit before the cutoff. On 2940 the release won 293
seconds sooner, after gains of 415 and 48 seconds at offsets zero
and one. A faster win on one map repeated more often than a new win
on 2942. These offsets do not add independent maps.

## Paying for artillery through Industrial

The [later purchase rule](results/classic_late_guns.csv) extends
the initial pair and second pair for an unarmed column to Industrial.
An existing request, production capacity and actual resources are
still required. The four-per-epoch ceiling stays. Test `latepair`
against `census` on all sixteen maps.

| Observation through the shared cutoff | Current at 738329a440 | Later purchases |
|---|---:|---:|
| Scheduled land armies | 85 | 85 |
| With one or more guns | 44 | 51 |
| With two or more | 27 | 30 |
| Total guns with scheduled armies | 75 | 82 |
| Town attacks with guns | 6 of 33 | 6 of 35 |
| Total guns with town attacks | 9 | 9 |
| Smaller raids with guns | 45 of 301 | 41 of 290 |
| Enemy towers destroyed | 107 | 125 |

[Scheduled armies](results/classic_late_guns_marches.csv) and
[town attacks](results/classic_late_guns_departures.csv) compete
for the same weapons. Groups carrying at least two guns traded
better within three minutes, while groups without guns did worse.
The selection of troops, location and opposition also changed.
Raw exchange gained 478 on average, relative exchange 678 and
net lead 927. Medians were zero. Excluding the best gain on 2943
leaves net −1,014, raw −180 and relative −231 per map. Seven games
improved on both exchange measures, three declined and six tied.
The extra finish on 2942 also occurred under reinforcement alone.

### Combined with the second army

Repeat the same `latepair` purchasing change on 938dd2cb70, keeping the
reinforcement decision fixed. In [16 comparisons](results/classic_reinforce_artillery.csv)
both arms won five, lost two and timed out on nine. Net resources changed
by −38 on average and zero at the median. Raw and relative exchange
improved by 603 and 735 on average, both with zero median. Removing the
best map for each gives −47 and −171. We lost 0.12 fewer citizens per
game and the enemy lost 7.25 fewer.

The [85 scheduled armies](results/classic_reinforce_artillery_marches.csv)
in each arm carried 75 → 81 guns. Those with a pair or more rose from
27 to 29. Of [36 → 35 town attacks](results/classic_reinforce_artillery_departures.csv),
only six in each arm had a gun, three had a pair, and total guns fell
from ten to nine. Towers destroyed across all fighting went from 115 to
119. The purchase helped scheduled armies but the main town attack
still lacked artillery. Keep the change as an experiment.

## Attacks on a repaired house

A [48-person column](results/classic_stalled_house.csv) on 2939 took
three buildings, then kept aiming at a house at (44,51). The house
regained health. At 7,326.6 seconds, 38 soldiers were idle. Both
trebuchets were idle at (48,42) and (49,42) with eight tiles of range.
Each had the house in the group's aim table. Accepted orders alone do
not measure damage or arrival.

Use 738329a440 (`census`) in seat two and save at 6,870 seconds. The
verified checkpoint at 6,870.326 reproduced all 1,135 remaining tick
records through 7,840.751. Compare group 35 from its launch at
7,023.941 seconds through its return. The three previously recorded
variants with independent full games (`bypass`, `moveon`, `stepin`)
also matched their own recordings for every tick from the checkpoint.

| Variant | Members scoring hits | Raw exchange | Enemy workers killed | Buildings destroyed | Release reason |
|---|---:|---:|---:|---:|---|
| census | 6 | +70 | 0 | 3 | Stalled |
| bypass | 7 | +210 | 0 | 3 | Stalled |
| moveon | 12 | 0 | 0 | 3 | Home alarm |
| stepin | 12 | +630 | 0 | 3 | Stalled |
| advgun | 8 | +140 | 0 | 3 | Stalled |

Start all tests from the same policy. Apply `bypass` to skip the
unarmed building for 90 seconds after a long idle period. Add `detour`
to avoid unarmed targets nearby. The repairer counted as armed, so
this changed no orders. Add `moveon` to also pass a citizen who is
not attacking. For separate trials apply `stepin` alone to move idle
escorts to an approach tile, or `advgun` alone to try firing positions
on the near side. The latter produced new move orders, but no additional
building fell. Preserve the measured improvement in participation
separately from whether the column completed its objective.

## A raid before the enemy town is known

An exposed worker can be visible before the town. Starting with 938dd2cb70,
`spotraid` allows an ordinary raid from Copper through Industrial when
the existing target selector knows an exposed work site at least 20
tiles away. Home alarms and the usual force requirements still apply.
The [three selected maps](results/classic_unknown_town_raid.csv) all
retained their outcomes. On 2940 there were 11 extra raids and net
resources improved by 67. On 2938 and 2941 net resources fell by
17,258 and 34,678. The enemy lost 116 to 149 fewer citizens in all
three games. Do not infer pressure from the count of launches alone.

A separate `scoutline` trial redirects an existing land scout to look
behind the workers while leaving the army at home. On 2938 it changed
none of 2,093 records after the checkpoint at 3,045.840 seconds.
On 2940, by 4,320.716 seconds both the control and this trial had yet
to send a raid in the replay interval, starting at 2,610 seconds.
For both positions the control and `spotraid` matched their independent
full runs across all 4,102 post-load records. Use `--random-civ` with
the standalone runner for the same setup as these comparisons.

## Replaying the screens

Use the [disk-backed PGO setup](CLASSIC_PURCHASING.md#reproduction),
the same a45d2e32fc opponent, prehistory start, three-hour limit and
`EE_AI_EXP=deposits,spending`. The seat is one plus seed modulo two.
Use High on 2946, 2935, 2932, 2942 and 2944. Use Low on the other
maps in these screens. Use the [pilot patches](../../tools/classic_ai/pilots/campaign)
in a clean exported tree. Each name below is the patch filename
without the extension.

* For the 2932–2947 release panel and the follow-ups starting
  at 738329a440 (`census`), use High on 2932, 2933, 2934, 2935,
  2940, 2942, 2944 and 2946. Use Low on the other eight. Apply
  `ageworks` to this release, then optionally `grace` or `pricedage`.
  Apply `refillage` to `pricedage` to test training from resources
  forecast to refill. For the longer tests run `census` (`old210`),
  `pricedage` (`priced210`) and `pricedage` followed by `guardage`
  on High 2933 and 2934 for 12,600 seconds. Start `latepair` at `census` for the independent
  test of artillery in later epochs.
* For the reinforcement trial apply `surplus` to `census`. For
  the one-draw test also apply `pressure`, then use `copper_roll.py`
  on both strategies as below. The release adds missing-field
  checks on the home guard. The four one-draw pairs used the
  prototype and have identical Copper timestamps and draw receipts.
  For the three-draw test use `census` and 938dd2cb70 directly with
  three draws from each strategy.
* The diagnostic `laborwindow`, direct `workforce` and `guardedhire`
  each start at c0499632ad (`pipeline`).
* Start `hireclock`, `econclock` or `alternate` at 770d1320b5
  (`field`). The two baselines have identical ticks on the first
  four staffing maps.
* Apply `payback` after `alternate` and `bunker` after `payback`.
  The five emergency tests use 2946, 2936, 2935, 2902 and 2909.
  For the offset pairs, apply [copper_roll.py](../../tools/classic_ai/pilots/recovery/copper_roll.py)
  to both strategy modules using the same positive offset. Zero uses
  the original modules. The receipts agree on the tick and the
  draws for each nonzero pair.
* Start `readiness` or `gunsight` at `field`. After `readiness`
  apply one of `initiative`, `selective`, `strictpower`, `sliding`
  or `battery`. After `battery` optionally apply one of `assemble`,
  `purchaseonly` or `batwatch`. The two instrumented overlays are
  `gunsight` for `field` and `batwatch` for `battery`.

* Start `combine` at b2f17f2e7b. Before applying `escort`, use
  `militia.lua` from acb9083435. Apply `gunsave` or `provision`
  to `escort`. The latter uses `militia.lua` from 9b67131c26.
  The diagnostic departure counts for `field` use `gunsight`.
* Start `presson` or `backstop` at 2dd991aa7b (`affordcache`).
  Apply `anchor` after `presson`. Use High on 2940 and 2942
  and Low on 2941 and 2947 for these withdrawal screens. The
  emergency screen uses Low on 1176, 1175, 1183 and 2936.

* Apply `gunledger` to `provision` for the first four artillery
  checks. Use the observer as the recording for that label. Follow
  `battery.unit` by unit ID for ownership and `battery.audit` for
  the departure. Apply `agewatch` separately to `provision`.
  The `ageledger`, `agedue` and `ageland` pilots each start
  from `agewatch`. The two observer scripts matched all ticks and
  economy samples on Low 2939 and 2943.
* Start `exposed` from `anchor`. Start `liveguns` from 879e72878d
  and apply `fieldguns` on top of it to select eligible guns for
  attacks against towers without changing purchase rules. These
  last two runs matched each other exactly on 2935, 2947, 2932 and
  2941. Selection alone did not change those departures.

For example, run from the repository root with an unused work directory.

```sh
work=$(mktemp -d ./trial.XXXXXXXX)
git archive 770d1320b5 data/ai/classic_lua data/ai/lib/groups.lua | tar -x -C "$work"
for rule in alternate payback
do
    patch -s -d "$work" -p1 < "tools/classic_ai/pilots/campaign/$rule.patch"
done
```

Use the resulting modules for the candidate only. Each half of a pair
shares the last complete simultaneous sample. Read the result and end
time for each complete game separately.

Use [campaign_orders.py](../../tools/classic_ai/campaign_orders.py)
with a panel from [dispatch_panel.py](../../tools/classic_ai/dispatch_panel.py)
to compare departures. A policy without a gun count or an audit
contributes to the number of attacks and measured power only.
Use `push_observed` or `raid_observed` as the denominator for armed
departures. Use the number of audited departures for ownership
and training. The instrumented policy must reproduce the recorded
ticks and economy before the extra information is used.

```sh
python3 -IB tools/classic_ai/campaign_orders.py runs battery4.csv departures.csv \
    --recording field gunsight --recording battery batwatch
```

With a panel at a shared cutoff, use the following readers separately.

```sh
python3 -IB tools/classic_ai/pilots/recovery/march_panel.py runs panel.csv scheduled.csv
python3 -IB tools/classic_ai/advance_orders.py runs panel.csv stages.csv
```

The first records scheduled land marches, even if no weapon joined.
It marks a complete 180-second observation with `full=1`. The second
follows each standard epoch from Bronze through Industrial. It records
the first observed sample, order, successful payment and next epoch.
A blank means that step was never observed. `late_missing` counts
views with prerequisites still missing five minutes after the first
sample and before the order. A different condition can also delay
an advance. Use the specific decision trace to diagnose the cause.
