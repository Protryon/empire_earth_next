# When to advance on an island

The game 9 question is whether Classic can turn a quiet island
into a productive base and still afford to fight. The land opening
and these islands have different food supplies and different costs
of taking a seventh metal site.

## Independent match plan

Freeze `98a277bb90` and `6c87d45b73` before the first new result.
Both have the same [fishing rules](CLASSIC_ISLAND_ROUTES.md).
Keep every seed 68401–68416. Use two Medium balanced Classic
players from Prehistoric, random civilizations, matching both
players' bonuses. Repeat Large Islands Low, Small Islands High,
Large Islands High and Small Islands Low. Map sizes on successive
blocks of four are Small, Medium, Medium and Small. Play the earlier
policy against itself, then replace just seat one and just seat two.
Hold the profile-guided simulator, data, prices and trace settings
fixed. Finish at the result or 300 game minutes.

Count wins, losses and games still open at 150, 210 and 300 minutes.
Report both seats, paired by map. Keep the uncapped outcomes visible.
Check actual advancement and how many seats are still waiting.
Compare common-time land workers, strength, gold and iron deliveries,
stores, spending, combat losses, raw military exchange, exchange
relative to income, and landings. Look for changes on both rich
and poor starts, mean and median gains and how concentrated they are.
Avoid calling an unresolved game a win on the strength of the score.

## What ships

[Purchasing](../../data/ai/classic_lua/purchasing.lua) owns the
decision to bank an advance. In a Standard island spear opening,
`6c87d45b73` uses town readiness in place of the personal epoch
countdown. A fully funded advance or an opponent already ahead can
still trigger the old catch-up decision. Prerequisite buildings,
prices, eligible producers and the chosen end epoch still apply.
Deathmatch, planets, starts in Stone or later and explicit epoch
cheats retain their own rules.

* Keep the initial forage crew. `eafd22c34e` requires a real
  garrison for every promotion seat in this opening, even with
  `fills_garrison` enabled. Keep the exception for founding the
  only town. In the game 9 log Red received two places at 70:09.
  This permission is separate from the lobby's `cheats=none`.
  Neither side of the final 27-start comparison received any such
  credit. The old rule could still take five real workers out of
  production in Prehistoric. Other openings and map knowledge
  settings have not changed.
* In Stone, 32 land workers with six boats or 44 land workers can
  start saving for Copper. Keep hiring up to the normal opening
  allowance of 75 including boats. Open nearby mines earlier.
* In Copper, 54 on land, twelve troops and one working crew per
  metal can start saving for Bronze. Having a metal's full payment
  on hand also qualifies for that resource. For a further town
  center at a busy mine during hiring, require Copper or Bronze,
  at least 85 land workers, a full mine, a safe site and nearby
  residents who can reach it. Active island gatherers can join
  the crew. Boats do not fill the 85 places.
* From Bronze through Industrial, two crews per metal, three on
  food and half the guard can bank an advance while other jobs
  remain vacant. Crew size follows the mining limit. These island
  conditions defer to home defense. The existing worker, guard and
  income alternatives still apply when the extra conditions fail.

The [timing tests](../../tools/classic_ai/copper_timing_tests.lua)
exercise early and expired timers, staffing, alerts and the guard.
The [promotion](../../tools/classic_ai/promotion_tests.lua) and
[garrison](../../tools/classic_ai/garrison_tests.lua) tests cover
real workers, the land threshold, a walking crew and legacy starts.

## Twelve development maps

Use the [same lobbies](CLASSIC_ISLAND_ROUTES.md#twelve-island-maps)
and the simulator with linked boat IDs. Run Classic in every seat,
changing the policy in all seats together. Keep the map and
civilization upgrades fixed. Each player on each map counts once
in the 120-minute totals. The 27 seats share twelve games per
policy. These are development comparisons, including opponents'
reactions. They cannot measure a win rate.

The [starts](results/classic_pace_island_pace_starts.csv) compare
`port9` (the dock rule, before the extra resume trace) with
`tall9` (the release). Dates are in game milliseconds. Epoch dates
are actual arrivals. The sample is within a second of the cutoff.
A blank date means the player had not arrived at the cutoff.

| Arrived by 120 | Before | After | Both | Mean minutes gained | Median | Earlier / later |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Stone | 27 | 27 | 27 | 1.43 | 1.99 | 20 / 5 |
| Copper | 27 | 27 | 27 | 2.71 | 1.97 | 23 / 4 |
| Bronze | 27 | 27 | 27 | 3.69 | 4.95 | 19 / 8 |
| Dark | 26 | 27 | 26 | 5.05 | 5.48 | 16 / 10 |
| Middle | 16 | 22 | 13 | 3.52 | 3.25 | 11 / 2 |
| Renaissance | 4 | 3 | 3 | 2.92 | 3.61 | 2 / 1 |

The timing columns use only players that arrived in both games.
The gain depends on the lobby. Across the first four maps with
eleven players, Bronze was 0.22 minutes later at the median. On the
eight additional two-player maps it came 5.87 minutes earlier,
with 14 of 16 players improving. The number reaching Renaissance by
the cutoff fell by one. Watch later ages separately.

| At 120 | Before | After | Mean change per seat | Median |
| --- | ---: | ---: | ---: | ---: |
| Land workers | 3,930 | 3,914 | −0.6 | +4 |
| Miners | 938 | 927 | −0.4 | 0 |
| Carried metal | 502,822 | 519,627 | +622 | +390 |
| Metal bonus | 62,278 | 76,606 | +531 | +447 |
| Total metal delivered | 565,100 | 596,233 | +1,153 | +1,084 |
| Metal used | 526,373 | 540,192 | +512 | +275 |
| Food delivered | 996,666 | 959,838 | −1,364 | +876 |
| Deposits less current stores | 1,758,603 | 1,753,872 | −175 | +1,252 |
| Same measure excluding wood | 1,273,884 | 1,300,390 | +982 | −484 |
| Army count | 2,716 | 2,443 | −10.1 | −7 |
| Reported military strength | 20,887,718 | 22,251,260 | +50,502 | +50,067 |
| Land workers killed in combat | 87 | 67 | −0.7 | 0 |
| Fishing boats lost in combat | 266 | 235 | −1.1 | −1 |
| Raiders landed | 380 | 303 | −2.9 | 0 |
| Army troops reported ashore | 260 | 218 | −1.6 | 0 |

The [stock table](results/classic_pace_island_pace_stock.csv)
separates accumulated deliveries and reserves. Gold plus iron
deliveries rose on nine maps and fell on three. Of the 110,010
drop in wood delivered, 78,773 came out of unused stocks. Removing
wood altogether gives a higher total use and a lower median, with
six maps better and six worse. The spending proxy subtracts final
stock from receipts. Initial resources cancel across paired seats.
Metal used includes starting metal. The landing counts are sums of
arrival reports and can include a second trip by the same soldier.

**Keep the faster development and paid promotions.** Army count
includes ships. The force was smaller on nine maps while reported
strength rose on seven. The clearest cost is reduced offensive
delivery. The extra two-player games alone went from 258 to 193
raiders and from 144 to 86 army arrivals. Follow the transport
orders and landings before raising the replacement queue again.

### Purple

On the game 9 map, Purple reached Bronze at 65:06 instead of
73:15, Dark at 80:28 instead of 95:07 and Middle at 104:46
instead of 118:33. At minute 120, metal went from 19,458 to
23,030 and food from 36,217 to 43,103. Purple had 95 military
units instead of 92, with 7% less reported strength. In the
extended run it reached Renaissance at 120:49. The [human
playtest](CLASSIC_GAME_9.md) had Purple reaching it at 146:48.
Here another Classic player controls Blue. The playtest is a
description of the problem and cannot serve as the control.

## Trials before the final combination

The [pilot rows](results/classic_pace_island_pace_pilots.csv) cover
the first eleven players. The eight additional maps are in the
starts table above. Use the same cutoff for both policies.
`brine` is `4d82d81150`, before the dock purchase check. The
controls for these trials differ from the final comparison.
An opening change can alter everything after the first different
order, including the opponent's behavior.

| Question | Trials | Observation on the first four maps |
| --- | --- | --- |
| Can we cap automatic replacements? | `hull` stopped at one guard in quiet towns from Copper through Industrial. `lean9` used eight troops in Stone and twenty in Copper. | By 120 the first cut 8,360 metal spent on soldiers but put only 87 raiders ashore against 125. The second reached Bronze in nine of eleven starts by 80, down from eleven. |
| Can we just reuse mainland readiness? | `state9` used it throughout. `store9` started in Copper. | The first lost 14,382 metal by 120 with the same total advances. The second gained three advances and lost 74 raid arrivals. |
| What changes the opening? | `crew9` added island readiness. `grow9` kept the normal hiring allowance. `vein9` tried early mine allocation alone. `ore9` combined allocation and `grow9`. | At 80 `vein9` delivered 107,962 metal against 105,433 but delayed Bronze. In combination nine of eleven reached Bronze sooner. By 120 `ore9` had 825 military units against 1,212. |
| Would a different saving threshold fix it? | `flow9` raised workforce requirements. `basis9` protected 75 land workers in Stone and 85 in Copper. `subs9` allowed a hire that could refill the reserve ahead of its bottleneck. `sink9` restored mainland conditions from Bronze. | The larger threshold lost metal by 80. The next two gained four advances by 120 but sent only 21 and 35 raiders. The last sent 16. |
| How early should mines get a paid center? | `paid9` let a mine promote with 44 land workers. `staff9` raised that floor for each extra center. `spare9` required all vacancies to have local spare or wood workers. | All three increased bonus credit but cut metal carried at 110. Together with `ore9`, the 44-worker rule (`cash9`) cut Purple's food to 23,875 from 36,288 by 120. |
| Does the island need a free garrison? | `clear9` removed the grant and protected the Prehistoric crew. `rent9` added early mining, island readiness and extra promotions with 85 land workers from Copper. | The first kept 50 advances. The second delivered 243,785 metal against 227,606 and reached 57 advances. Across all 27 players, 18,811 of its 32,670 extra metal came from carrying more and 13,859 from the bonus. |

Read `carried`, `bonus`, `credited` and `quarter` from delivery
receipts through the cutoff. The last column named here sums the
credited metal on deliveries paying at least 25% bonus. A worker
order or a settlement foundation earns no credit. The nearest
regular sample supplies `metal` and can differ by one delivery.
`granted` counts successful free garrison places. These tests do
not measure what a player with normal sight could have discovered.

## Independent results on all sixteen maps

The new opening reached Bronze earlier on 24 of 32 seats. It also
spent more of its income and took more seats into the late game.
It did little to change total metal deliveries. High-resource
starts lost ground at sea. Keep the opening and investigate how
to get a large army across before a shore fills up with towers.

All 16 control mirrors and all 32 head-to-head matches reached
the time limit. Among the head-to-head games the count was **0
wins, 0 losses and 32 open** at each of 150, 210 and 300 minutes.
Each game ran from Prehistoric with the profile-guided build at
`b4869bfcb6`. The two policies had identical opponent scripts,
civilizations, bonuses and lobby settings within each seat pair.
Both paid list prices before civilization discounts and used no
extra resources. Both had the existing computer map knowledge and
automatic garrison setting. Read the checks on free garrison places
in the opening above. There was no normal-sight treatment here.

* [Per-seat observations](results/classic_pace_island_review_seats.csv)
  contain both seats of each mirror, each compared to the same seat
  after changing only that player. The 64 rows describe 48 games.
  All share a last sample at 18,000,028 ms. `prefix` counts identical
  tick records before divergence.
* [Advance times](results/classic_pace_island_review_advance.csv)
  count every arrival by each cutoff. The timing difference in
  seconds uses pairs where both seats arrived. Blank arrival times
  are censored. Earlier is negative.
* [Paired effects](results/classic_pace_island_review_effects.csv)
  give totals, then the mean and median of each map's average
  change across both seats. The intervals resample maps 10,000
  times using [the same summary](../../tools/classic_ai/release_panel.py).
  The omit columns drop one map at a time. The subgroups each
  contain eight maps.

| Epoch | Reached by 300 before / now | Both | Mean change | Median change | Reached sooner |
| --- | ---: | ---: | ---: | ---: | ---: |
| Stone | 32 / 32 | 32 | −2m26s | −2m41s | 26 |
| Copper | 32 / 32 | 32 | −2m45s | −2m52s | 24 |
| Bronze | 32 / 32 | 32 | −3m48s | −4m21s | 24 |
| Dark | 32 / 32 | 32 | −4m07s | −5m03s | 22 |
| Middle | 32 / 32 | 32 | −4m37s | −5m23s | 19 |
| Renaissance | 32 / 32 | 32 | −14m11s | −10m30s | 22 |
| Industrial | 27 / 28 | 25 | −17m26s | −11m02s | 16 |
| Digital | 9 / 17 | 9 | −16m21s | −14m03s | 6 |
| Space | 7 / 12 | 7 | −13m58s | −11m18s | 6 |

At 120 minutes, 24 seats had reached Middle, up from 17.
By 210 minutes all 32 had reached Renaissance, up from 27,
and 16 had reached World War I, up from 8. The average final
epoch gain of 0.84 had a map median of 0.5. The Bronze median
improved on both Low and High. For Middle the Low median moved
three seconds later and High moved 6m20s earlier.

### Where the resources went

| Metric | Previous total | Current total | Mean change per seat | Map median |
| --- | ---: | ---: | ---: | ---: |
| Land workers | 4,699 | 4,816 | +3.7 | +0.8 |
| Gold delivered | 1,567,920 | 1,582,750 | +463 | −305 |
| Iron delivered | 1,638,088 | 1,637,557 | −17 | +1,051 |
| All deliveries | 10,681,970 | 10,460,700 | −6,915 | −13,387 |
| Added stores | 4,299,276 | 3,731,864 | −17,732 | −26,149 |
| Added wood stores | 1,120,110 | 872,074 | −7,751 | −5,421 |
| Deliveries less added stores | 6,382,694 | 6,728,836 | +10,817 | +7,110 |
| Recorded purchases | 6,810,448 | 7,485,090 | +21,083 | +13,651 |
| Army count | 9,238 | 7,897 | −41.9 | −50.5 |
| Reported strength | 392,929,546 | 567,085,989 | +5,442,389 | +3,738,272 |
| Citizens killed on land by enemies | 1,449 | 1,476 | +0.8 | +6.2 |
| Military lost | 1,408,960 | 1,480,295 | +2,229 | +189 |
| Enemy military lost | 1,408,960 | 1,519,085 | +3,441 | +1,490 |
| Raw exchange | 0 | +38,790 | +1,212 | −180 |
| Income-adjusted exchange | 0 | +15,254 | +477 | −2,894 |
| Exchange adjusted for deliveries less stores | 0 | +15,515 | +485 | −2,180 |

Added stores count only positive growth since the start, capped
at deliveries for that resource. `paid` subtracts those stores
from deliveries. `charged` sums the actual spending trace,
including purchases paid for out of starting resources. Of the
674,642 increase in purchases, 360,492 went to epochs and 146,400
to the soldier category. Metal grew 0.45% overall, up 32,150
on Low and down 17,851 on High.

The mirror exchange totals are zero by symmetry. The treatment
totals compare each changed player with its opponent in that
game. The mean raw gain changes sign if the strongest map is
omitted. Both adjusted medians are negative. There is no clear
exchange or match result advantage here.

### Coastal losses

| Metric | Low before / now | High before / now |
| --- | ---: | ---: |
| Food delivered by fishing boats | 149,197 / 142,796 | 145,254 / 136,144 |
| Boats killed by enemies | 502 / 573 | 512 / 738 |
| Crossing reports | 235 / 236 | 216 / 223 |
| Stopped at a guarded beach | 117 / 103 | 115 / 99 |
| Stopped for lack of ships | 47 / 53 | 23 / 34 |
| First landings per group and objective | 40 / 47 | 34 / 27 |
| Troops on those landings | 597 / 645 | 793 / 339 |

Use [the arrival accounting](CLASSIC_ISLAND_REMATCHES.md)
for repeated landings. Across all maps there were 74 first
landings in each arm. The number of distinct troops arriving
fell from 1,376 to 972. First landings included 41 guns, down
from 49. Of the troops with a full five minutes of follow-up,
716 of 965 died, compared with 1,055 of 1,390 before. The High
starts lost both frequency and size, from 23.3 troops per first
landing to 12.6. Low starts sent more troops overall. Check
transport loads, repairs under fire and the ability to suppress a
guarded coast independently of advancement in the next trials.
