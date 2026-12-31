# Upgrading mines with real citizens

An opponent playing without free garrison credit can get stuck
waiting to upgrade a drop-off even at full employment. A request for a
future age was enough to keep a town waiting. The normal opening
also reserved its early exception to the center limit for players
who could fill the extra seats instantly.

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
