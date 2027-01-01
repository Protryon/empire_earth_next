# Upgrading mines with real citizens

An opponent playing without free garrison credit can get stuck
waiting to upgrade a drop-off even at full employment. A request for a
future age was enough to keep a town waiting. The normal opening
also reserved its early exception to the center limit for players
who could fill the extra seats instantly.

## Full comparison without grants

In the [24-map comparison](#eight-unseen-starts-with-no-grants)
all 72 games finished or reached the limit without an interruption.
Both sides had full costs, no free garrison credit and no
full-map vision. Compare `06be6ebc17` with `6d2f73561a` from
Prehistoric. Take the last common half-minute sample for each
substitution against the previous policy's mirror. Average both
seats on each map before counting signs and taking medians.

The rule won **23, lost 16 and left nine games open** at minute
300. Seven maps improved, 13 tied and four declined. The two-sided
map sign test gives 0.549. The clearer result was economic. The
typical map gained both carried metal and bonus credit. Raw
deliveries account for about 68% of the mean increase.

| Measure | Previous mean | Current mean | Mean change | Median change | Maps up / down |
| --- | ---: | ---: | ---: | ---: | ---: |
| Metal carried | 37,592 | 40,224 | +2,632 | +1,162 | 15 / 9 |
| Metal bonus | 6,411 | 7,668 | +1,257 | +818 | 17 / 7 |
| Metal credited | 44,003 | 47,892 | +3,889 | +2,490 | 15 / 9 |
| Metal loads with at least 25% bonus | 1,453 | 1,769 | +316 | +218 | 18 / 6 |
| Citizens ordered into garrisons | 118.0 | 121.1 | +3.1 | +8.3 | 15 / 8 |
| Citizens entering garrisons | 69.0 | 73.2 | +4.2 | +2.3 | 14 / 8 |
| Citizen hires | 307.7 | 299.3 | −8.3 | −14.0 | 10 / 14 |
| Land workers | 97.1 | 125.8 | +28.7 | +30.3 | 17 / 7 |
| Land workers killed in combat | 141.0 | 101.8 | −39.1 | −38.0 | 7 / 17 |
| Army | 61.5 | 66.8 | +5.3 | +4.3 | 13 / 11 |
| Receipts less positive stock growth | 125,714 | 132,725 | +7,011 | +5,212 | 16 / 8 |
| Raw military exchange | +197 | +1,860 | +1,663 | +1,856 | 13 / 11 |
| Exchange adjusted for receipts less positive stock growth | −592 | +4,233 | +4,826 | +1,670 | 13 / 11 |

Count accepted garrison orders in workers, including repeated
assignments. Count arrivals using the off-map removal record.
Reconcile raw loads plus bonuses against each seat's running
metal total. The `spent` column in the crew data also includes
consumption of opening stock. The release statistic `used` only
credits spending from new deposits, following the
[stockpile rule](CLASSIC_RELEASE_CLAIMS.md#all-maps-at-matched-times).

### Early army size

All 48 pairs reached a common minute 90. At minute 60 the
average change was +209 metal, +1.5 land workers and −2.4 troops.
At 90 it was +576 metal, +8.1 workers and −0.6 troops. The army
median at 90 fell by five. Sixteen maps had fewer troops, seven
more and one tied. All seats reached Bronze in both versions.
The mean was 21 seconds earlier, the map median one second later.
Keep monitoring exposed openings even when late economies grow.

[Games](results/classic_pace_unassisted_games.csv) ·
[Outcomes](results/classic_pace_unassisted_outcomes.csv) ·
[Paired times](results/classic_pace_unassisted_effects.csv) ·
[Summary](results/classic_pace_unassisted_summary.csv) ·
[Income by time](results/classic_pace_unassisted_samples.csv) ·
[Crew totals](results/classic_pace_unassisted_end.csv) ·
[Crew distributions](results/classic_pace_unassisted_stats.csv)

### Default when every seat costs a citizen

`85f6dc56c4` applies the rule to standard land openings without
free garrison credit. It keeps both existing permission settings
unchanged. A full metal crew can justify a new drop-off during
recruitment from Stone through Bronze with at least 44 workers
on land and no home alarm. The same rule allows a busy mine
above the early limit during Stone and Copper. To reserve that
optional promotion, require three spare workers within 16 tiles,
or fewer if the town needs fewer. Use the same route checks for
qualification and dispatch. The ordinary garrison order can draw
idle or waiting workers from the existing wider recruitment area.
Only arrivals complete a seat. Leave active miners working.
See the [promotion checks](../../tools/classic_ai/promotion_tests.lua).

### Replay checks

Run [six starts](results/classic_pace_unassisted_verify.csv) to
minute 91. In four games without grants, compare the cleaned-up
rule on the same frozen parent (`000db01400`) to the tested
`06be6ebc17`. For both seats on 61401 with the usual Classic
permissions, compare `85f6dc56c4` with the previous factory
budget build. All 38,424 state checks and 45,358 command and
sample records match their respective references. The four
frozen replays check the implementation change. The two regular
games check that the new exception stays inactive with grants.

## Game eight

Use the [same setup and Blue replacement](CLASSIC_GAME_8.md) with
no automatic garrison credit. Give Red and Yellow a way to promote
an established mine through pending hiring orders. It needs at least
44 workers on land, a full mining crew, no alarm at home and a safe
approach. Check as often in Stone and Copper as for an ordinary
opponent. Do not take miners out of Prehistoric to do this. A start
without any town can still establish its first one.

Replay through 135 minutes. At **112:30**, near the time of the
player's concession, the same rule produced very different results
in the two opponents' seats. Totals are gold plus iron actually
credited. They include the bonus on the right.

| Seat | Reports on unseen enemies | Metal before → after | Bonus before → after | Land workers | Army |
| --- | --- | ---: | ---: | ---: | ---: |
| Yellow | Yes | 22,822 → 29,330 | 652 → 5,759 | 145 → 230 | 101 → 85 |
| Yellow | No | 25,635 → 26,054 | 2,465 → 4,728 | 157 → 186 | 66 → 63 |
| Red | Yes | 18,249 → 16,064 | 1,512 → 2,824 | 166 → 151 | 45 → 21 |
| Red | No | 19,402 → 17,255 | 1,928 → 3,438 | 163 → 147 | 68 → 79 |

Yellow put 20,448 more resources to use with reports and 15,582 more
without. Red's higher drop-off bonus did not make up for lost trips.
It issued **706 individual garrison assignments** by 112:30 in the
reports run, including repeated orders to a few workers stuck on
one tile. This is one map, and both opponents changed together.
Compare the [ages](results/classic_pace_mine_crews_ages.csv) and
[all seats](results/classic_pace_mine_crews_census.csv).
`crews` and `crews_reports` are the trials against `neither` and
`reports`. No seat used the fill command. All 180 metal totals
match the delivery records.

## Isolating recruitment

Use the six starts 59201 P1, 59202 P2 and both seats of 59203
and 59204. Freeze the same random civilizations and resource
settings in each pair. Start in Prehistoric and play 135 minutes.
Apply the experiment patches with `git apply -p0` on `0a7198ab75`.
Use [player permissions](../../tools/classic_ai/pilots/recovery/mine-permissions.patch)
on **both** seats. Verify both startup records including the engine,
normal cost, no cheats, no extra enemy reports and no garrison
credits. Hold the opponent fixed. Compare a mirror with the
[paid promotion rule](../../tools/classic_ai/pilots/recovery/mine-promotion.patch)
alone and then with [uninterrupted hiring](../../tools/classic_ai/pilots/recovery/mine-replacement.patch)
on top. During a paid promotion the settlement consumes workers as
they arrive. Holding off on their replacements for 30 seconds can
make that worse.

Compare carried metal and bonus separately. Keep promotion orders
and actual bonus receipts distinct. Check workforce, military,
losses, spending, ages reached and match results, even when income
improves. Include seats where the order never changes. Average
within a map before comparing means and medians. These four maps
are a screen for the mechanism. Changing the default permissions
would need broader evidence.

## The hiring pause matters

With both optional permissions off, the ordinary paid promotion
increased the bonus on all four maps. Carrying less metal back to
the store erased most of that gain. Two maps finished with more
metal and two with less. The same starts with the hiring pause
removed lost metal on three maps. Keep the pause for the next
comparison.

Each column compares the given rule with the unassisted reference
at their last common sample. Average the two seats on a shared
map first. The typical change is the median of four map estimates.
There were six seats overall. All 18 player runs, including the six
controls, used the same permissions and normal prices for both
sides.

| Change from reference | Paid, mean | Paid, median | Paid without pause, mean | Paid without pause, median |
| --- | ---: | ---: | ---: | ---: |
| Citizens consumed by garrisons | +24 | +21 | +12 | +8 |
| Citizen hires ordered | +33 | +47 | +13 | +16 |
| Gold and iron carried | −1,942 | −1,837 | −3,108 | −4,731 |
| Drop-off bonus | +2,474 | +2,434 | +2,135 | +1,443 |
| Gold and iron credited | +532 | +428 | −973 | −3,288 |
| Resources used | +4,211 | +5,372 | −3,486 | −4,336 |
| Workers on land | +5.4 | +4.5 | −29.0 | −7.0 |
| Army | +4.8 | +3.25 | −23.1 | −26.0 |
| Civilian combat deaths | +6.8 | +6.5 | +31.5 | +18.0 |
| Military exchange | −431 | +324 | −5,424 | −7,649 |
| Exchange relative to production less stock growth | +1,841 | +2,029 | −6,407 | −3,907 |

Reference outcomes were one win, one loss and four games still
running. Paid promotions kept the win, and the loss remained
unresolved at 135. Removing the pause gave one loss and five
unresolved games. Spending uses receipts less the stockpile change,
including initial stock. The tables separate initial stock from
the matched differences.

The largest warning was 59204 seat one. Paid promotions raised
civilian combat deaths from 90 to 222 in that game and metal
credited fell from 27,337 to 16,343. This deserves a defense
review even though the other three maps raised spending.

### Why so many orders

At 50:12 on 59202 seat two, four idle workers were at (25, 51).
All four kept receiving orders to enter the settlement eleven tiles
away. That tile accounts for 308 assignments to the same building.
On 59204 seat two, workers at (83, 40) drew orders for several
settlements and a town center. Of 582 assignments, 419 were at
least the third attempt by the same worker from the same tile for
the same building. This counts repeats across the game. It does not
assume the worker stayed still between every pair of attempts.

The same diagnostics found no third attempts for 59204 seat one.
Repeated garrison requests do not explain that collapse. The
additional position logs matched all commands and samples in all
three cases. The next comparison adds the
[blocked exit fix](CLASSIC_BLOCKED_HIRES.md) to both sides of
the comparison and keeps the paid hiring pause.

[Resources and orders](results/classic_pace_earned_town_samples.csv) ·
[Matched endpoints](results/classic_pace_earned_town_ends.csv) ·
[Map statistics](results/classic_pace_earned_town_stats.csv) ·
[Repeated orders](results/classic_pace_earned_town_approaches.csv)

## Reserve only when a crew is nearby

Repeat the same six seats across four maps through 135 minutes,
giving each test policy the new [blocked exit
handling](CLASSIC_BLOCKED_HIRES.md). Keep both optional permissions
off, prices unchanged, and the hiring pause in place. Compare
both variants with the same reference. In the second, only reserve
an optional mine during ongoing recruitment if at least three
spare workers are within 16 tiles, or fewer if that fills the town.
Count idle or waiting workers available for this task. Keep workers
cutting an exit on that job. This tests the decision to start.
The existing dispatch still chooses who walks to the town.

| Change from reference | Paid, mean | Paid, median | Local crew, mean | Local crew, median |
| --- | ---: | ---: | ---: | ---: |
| Garrison orders | +75.9 | +56 | +27.6 | +26 |
| Arrivals | +23 | +19.2 | +7.8 | +9.2 |
| Raw metal | −2,820 | −3,510 | +493 | −658 |
| Metal bonus | +2,326 | +1,965 | +524 | +513 |
| Metal credited | −494 | −1,631 | +1,017 | −89 |
| Spending | +4,302 | +1,616 | +3,830 | +3,428 |
| Land workers | +15 | +17 | +11.4 | +11.2 |
| Army | +1.6 | −1 | −6.9 | −12 |
| Civilian combat deaths | +19 | +27.5 | −16.4 | −15 |
| Military exchange | −1,119 | −199 | +1,731 | +1,726 |
| Exchange relative to production less stock growth | +46 | +710 | +3,588 | +1,897 |

Each map gets the same weight. The narrower rule increased the
bonus and reduced civilian losses on all four maps after averaging
seats. The average credit gain is sensitive to one map. At 59204 P1
the reference lost 90 citizens in combat, the ordinary paid rule
222 and the local rule 121. All six local trials hit the limit.
The reference had a win and a loss, the ordinary paid rule one win.
Repeated orders still outnumber extra arrivals. No permissions or
default behavior changed in this experiment.

For a fresh check, take one seat each on 59205–59212 in the order
1, 2, 2, 1, 1, 2, 2, 1. Keep the unassisted reference, the same
opponent and the same horizon. Check the raw metal and bonus
separately, hiring, civilian losses, spending, available army and
both exchanges. Keep every game.

[Progress by time](results/classic_pace_reserve_crew_samples.csv) ·
[Endpoints](results/classic_pace_reserve_crew_ends.csv) ·
[Map summaries](results/classic_pace_reserve_crew_stats.csv)

## Eight unseen starts with no grants

On 59205–59212, the local crew rule produced more metal in six
games and a larger army in seven. Five games had a larger bonus.
Most of the increase in metal came from gathering more of it.
Compare `06be6ebc17` with `6d2f73561a`, one seat on each map,
using the same opponent. Both sides paid for garrisons and played
without the extra reports. Use the last common sample through minute
135. On 59206 that was minute 125 and on 59212 it was minute 126.

| Change per map | Mean | Median | Higher / lower |
| --- | ---: | ---: | ---: |
| Metal before bonus | +2,486 | +1,897 | 6 / 2 |
| Drop-off bonus | +458 | +696.5 | 5 / 3 |
| Metal credited | +2,944 | +2,812 | 6 / 2 |
| Accepted garrison orders | +74.6 | +23.5 | 5 / 2 |
| Arrivals in garrison | +2.5 | +2 | 5 / 3 |
| Citizen hires | +12.9 | +6.5 | 5 / 3 |
| Army | +27.6 | +28.5 | 7 / 1 |
| Resources spent | +7,053 | +7,050.5 | 5 / 3 |
| Civilian combat deaths | −16.2 | −5 | 2 / 6 |
| Military exchange | +1,472.5 | +1,145 | 5 / 3 |
| Exchange relative to production less stock growth | +3,238 | +1,858.5 | 5 / 3 |

Each side lost on 59206. The local rule won 59212 where the
reference reached the limit. Six other games reached the limit
with both policies. Check the same scripts in both seats on
59701–59724. Use a reference mirror and two substitutions per map,
a 300-minute limit, ordinary prices and the same two permissions
disabled. Keep outcomes, raw metal, bonus, both exchanges and losses
even on maps with no early promotions. Leave the live permissions
unchanged during this test.

[Progress](results/classic_pace_reserve_maps_samples.csv) ·
[Endpoints](results/classic_pace_reserve_maps_ends.csv) ·
[Map comparisons](results/classic_pace_reserve_maps_stats.csv)

### Two trapped builders

On 59207 P2 the local rule generated 404 extra garrison orders for
two extra arrivals. The count includes repeat orders for the same
worker. We recorded the worker position each time in new runs of
59207 P2 and 59212 P1. All 13,611 and 12,572 command and sample
records, respectively, matched through the limit or game end.

* On 59207 the worker who built a tower at (94,64) got **463**
  orders to enter the settlement at (84,70). All came while idle at
  (94,65). A tree blocked the west, the tower the north and the sea
  the other two sides. The worker never delivered anything.
* On 59212 the builder of the tower at (92,57) had already delivered
  315. It then received 77 of its 78 orders to one building from
  (92,56). Neither position was at a recruiting town.

A trial extended [the town exit check](CLASSIC_BLOCKED_HIRES.md)
to small pockets beside buildings with a tree at the edge. On
59212 one clearing order sufficed. Lifetime deliveries increased
from 21 to 53 and the worker's garrison orders fell from 137 to zero.
On 59207, 149 clearing orders still brought no deliveries. Repeating
an accepted gather order can leave the same worker unavailable.

To estimate how common this is, follow the first builder for ten
minutes after each recorded tower placement with a full window.
Flag 20 or more gather, build, repair or garrison orders before a
receipt, garrison entry or recorded death. Both cases above passed
that screen among 40 mine and 75 ordinary placements in these eight
starts. On the 48 trial seats of the [exit comparison](CLASSIC_BLOCKED_HIRES.md),
one of 276 mine placements and three of 616 ordinary placements
passed. These four need individual confirmation. Check the site
before construction as well as ways out afterward.

[Repeated requests](results/classic_pace_reserve_maps_visits.csv) ·
[Nearby objects](results/classic_pace_reserve_maps_cells.csv) ·
[Attempted exits](results/classic_pace_reserve_maps_exits.csv) ·
[Flagged builders](results/classic_pace_reserve_maps_builders.csv)

The terrain field shows a seven by seven area centered on the worker,
row by row. A tilde is water, a hash is missing land access and an
x is another land region. Check the building footprints and remaining
resources separately. A land connection alone cannot establish that
a worker can get around a building.

[Replay the two tower placements](CLASSIC_TOWER_EXITS.md) to compare
recovery by cutting a tree with prevention at construction time.

See [the rerun with improved fishing](CLASSIC_GAME_8.md#can-yellow-afford-the-army-with-no-free-garrison-credit)
for the income, attacks and late army sizes in all three seats.
