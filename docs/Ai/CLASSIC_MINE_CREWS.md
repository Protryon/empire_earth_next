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
