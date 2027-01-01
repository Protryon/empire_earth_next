# How much did Yellow's start help?

In [game eight](CLASSIC_GAME_8.md), Yellow held all eight of the closest
metal deposits to its town and crossed the halfway line to take a ninth.
Blue actually had a **closer fourth mine**. Yellow's advantage appeared as
soon as the towns needed a fifth.

![Game eight with the three towns and all 23 reported metal deposits. Yellow staffed the eight within 28 tiles of home and one nearer Blue.](results/classic_pace_eight_mines.svg)

| Straight-line tiles from town to the ranked deposit | Blue | Red | Yellow |
| --- | ---: | ---: | ---: |
| Fourth | 14.1 | 15.1 | 17.0 |
| Fifth | 24.6 | 27.6 | 17.8 |
| Sixth | 30.1 | 33.1 | 20.6 |
| Seventh | 31.2 | 33.1 | 22.7 |
| Eighth | 32.6 | 36.4 | 27.2 |
| Ninth | 35.5 | 42.2 | 37.4 |

Use the [town coordinates](results/classic_pace_eight_towns.csv) and
[reported deposits](results/classic_pace_eight_deposits.csv) from the
matched opening. The human's log has 28 of the 29 deposits in the AI
reports, including stone. Gold at (85, 110) appears only when Classic
occupies Blue's slot. Every overlapping ID has the same type and
coordinates. See the [metal distances](results/classic_pace_eight_rank.csv).

The 28-tile circles make the comparison visible. They have no role in the
AI. This map omits terrain, routes and unknown deposits. A marker says
nothing about whether a worker can reach a deposit or survive the trip.

## The iron at (59, 90)

This patch was 4.8 tiles closer to Blue. Yellow made repeated attempts
to keep it. Times are rounded to the nearest second.

| Time | Evidence in the human game |
| --- | --- |
| 30:34 | Yellow ordered a settlement at (57, 90). |
| 32:59–33:17 | Red's clubmen killed three citizens near the iron. |
| 42:41–44:40 | Blue killed an iron worker, then destroyed the completed Town Center. |
| 49:01 | Six workers were assigned again. |
| 52:06 | Yellow ordered a new settlement on the same tile. |
| 55:44 | The tower order at (62, 90) recorded five miners and no tower coverage. |
| 58:31 | The first armed tower report at that spot put the iron in range. |
| 70, 85 and 100 minutes | All three samples showed six assigned on each of the same five gold and four iron patches. |
| 91:37–91:45 | Blue's Phalanxes killed six iron workers. Two had received short dodge orders. |
| 92:01–94:01 | The reported crew fell to zero, then returned to six. |

The [event list](results/classic_pace_eight_front.csv) keeps orders,
losses and the first and last armed reports at the tower site. The
[crew history](results/classic_pace_eight_mine.csv) records changes in the
reports for deposit 463. The first sampled assignment can be later than
the first order. A full crew can still be walking. The
[other mine samples](results/classic_pace_eight_samples.csv) take the
closest report within 15.5 seconds of each listed time. Missing rows mean
no qualifying report. Blue's human orders do not produce AI mine reports.

## Five changes of seats and permissions

Repeat the [game eight setup](CLASSIC_GAME_8.md#replacing-blue-with-classic)
for 135 game minutes. Use the same PGO simulator and map, initial
stock, lobby, starting upgrades and three balanced Classic controllers.
Keep Blue on ordinary sight with real garrison occupants. The two
opponents retain their playtest permissions for enemy reports and
garrison credits except in the ordinary run. All use full prices and
the lobby setting `cheats=none`.

The playtest package uses `e01b328c62`. The second package uses
`9dd62fbcf9`, before the paired gun change. Check the first site lists
for Red and Yellow and all three sets of upgrade keys. Use the nearest
half-minute sample before the player conceded. Each cell gives **gold
and iron delivered / army count** at 112:30.

| Run | Seats on second package | Blue | Red | Yellow |
| --- | --- | ---: | ---: | ---: |
| original | None | 21,327 / 73 | 16,123 / 2 | 35,301 / 103 |
| blue | Blue | 12,905 / 17 | 25,674 / 72 | 35,326 / 79 |
| rivals | Red and Yellow | 8,765 / 0 | 24,977 / 10 | 39,752 / 139 |
| recent | All | 15,694 / 42 | 20,323 / 15 | 33,859 / 61 |
| ordinary | All, same permissions | 15,459 / 32 | 15,956 / 30 | 28,345 / 66 |

Yellow led both measures in every row. Blue did best on metal with the
original package. The three-way interaction is important. In the
`recent` game Blue had 45 metal workers at minute 60 and just 25 at
minute 65. Between 58:39 and 71:24 Yellow knocked down one of Blue's
Town Centers and Red took three more. Blue also went without a stone
worker in 103 of 125 samples from just after minute 50 through 112:30.
These are reasons to investigate lost access to resources.

These five runs share one map. They cannot establish the strength of
a release or isolate the value of the two permissions. Use
[paired games on new maps](CLASSIC_RELEASE_COLUMNS.md) for that first
question.

[Seat histories](results/classic_pace_eight_levels.csv) separate fishing
boats from land workers and count the military as recorded in the game
sample. `used` is cumulative deliveries plus 2,550 starting resources
less ending stocks. The [comparison checks](results/classic_pace_eight_rematches.csv)
show the common checksum and command prefixes and first different command
time in milliseconds. Also see [losses by attacker](results/classic_pace_eight_losses.csv)
and [completed Town Centers lost by Blue](results/classic_pace_eight_centers.csv).
