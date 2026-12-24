# Infantry under tower fire during a sortie

**Keep the individual withdrawal separate from a group retreat.**
A group can survive overlapping fire by withdrawing together.
Whether it returns soon enough to finish the attack matters just as
much. Giving up an attack to save a handful of escorts cost more
than it gained in the full games below.

Here Step means the [eight-second withdrawal and firing position
pilot](CLASSIC_SIEGE_RETURNS.md). A sortie means enemy soldiers
coming out to fight the assault party. These are experiments.

## Can the escort reach the gun in time?

Start [two fights](results/classic_sortie_battery.csv) from
verified saves taken 1.65 and 1.48 seconds after an individual
withdrawal. Count five game minutes from the first second after
the requested save time. The first is a raid with 38 soldiers in
seed 1842, the second an ordinary attack with 12 in 1844. The
first number in each pair counts party deaths. The second counts
escort deaths to guard towers. Only the last two columns count
the whole map, for 1844.

| Decision | 1842 deaths / to towers | 1844 deaths / to towers | Finished towers destroyed | Enemy worker cost lost minus own |
|---|---:|---:|---:|---:|
| Step | 11 / 2 | 1 / 0 | 3 | 1,700 |
| Wait up to 30 seconds while the gun attacks that tower | 11 / 2 | 1 / 0 | 5 | 600 |
| Wait a fixed 22 seconds | 11 / 3 | 2 / 0 | 4 | 1,250 |
| Move the gun away from an attacker | 17 / 4 | 5 / 2 | 3 | 2,450 |
| Also check the direction and midpoint | 17 / 4 | 2 / 0 | 5 | 1,200 |
| Intercept at the gun even under tower coverage | 13 / 2 | 1 / 0 | 3 | 1,700 |
| Also intercept a soldier targeting the gun | 13 / 2 | 1 / 0 | 3 | 1,700 |
| Cover up to three approaching soldiers | 18 / 4 | 1 / 0 | 3 | 1,200 |

In 1842 the first sword hit landed at 5,469,836 ms. The group
responded at 5,472,629 ms. Step lost its gun at 5,478,728 ms.
Allowing a close intercept under a tower bought 285 ms. Moving
the gun bought 6,441 ms. Neither rescued the gun. The longer
conditional wait changed only the second engagement.

## Preserving a decision through the end of a fight

The [citizen speed fix](CLASSIC_SAVE_REPLAY.md#citizen-movement-without-a-purchased-level)
lets us test this in three late attacks on one map. These use
the historical private group module in seat two, with no extra
gun purchase. Compare against Step on the same save. The regular
attack roster includes every logged chunk and excludes subsequent
deaths before the cutoff. Follow those soldiers even if the party
breaks up. The three observations are related. The last two
ten-minute windows overlap by 50 seconds in the original game.

In attack 66 two visible towers and four soldiers were near the
gun. Over [five minutes](results/classic_sortie_five.csv) Step lost
20 of 21, including the gun. Independent timers for wounded soldiers
lost 20. Firing from the current position more than doubled the
gun's damage from 1,336 to 2,810 but lost all 21. A short regroup
away from the towers also lost all 21.

Changing the task to retreat gave four withdrawal orders in
this attack. Once the group switched from fighting to moving,
the army planner treated the fight as over and picked another
task. Clearing `was_fighting` when committing to the retreat, as
the existing tactics judge does, reduced that to one order. It
also gave the gun time to come back.

[Ten-minute outcomes](results/classic_sortie_ten.csv) include
4,260 matching checks of the shorter runs' tick and event prefixes.
The table shows deaths within the original roster, with gun
deaths included in the total.

| Attack | Started | Step deaths / guns | Home without clearing the flag | Home with flag cleared |
|---|---:|---:|---:|---:|
| 66 | 21 | 21 / 1 | 21 / 1 | 5 / 0 |
| 106 | 8 | 8 / 4 | 7 / 3 | 5 / 1 |
| 114 | 25 | 12 / 1 | 12 / 1 | 12 / 1 |

The returning gun in 66 did 4,775 damage to an unfinished guard
tower and destroyed it. It did another 8,470 in 22 hits to a
completed tower. The defender issued two accepted repair orders
for the latter between the first and last hit. The tower was still
standing at the cutoff. The table separates unfinished foundations
from completed towers and counts repair orders, not the amount
healed. Combat records give IDs. Damage attributed to towers
is a lower bound using identities confirmed by the end of the window.

## Does the route home matter?

[Four versions](results/classic_sortie_route.csv) use the original
destination when retreating. The initial rule requires a tower hit,
a nearby free siege weapon, at least two visible guard towers within
15 tiles and an armed soldier within ten. The direction checks apply
to the vector from the gun toward home. A reachable tile alone says
little about incoming fire on the way there.

| Variant | Additional requirement | 66 / 106 / 114 deaths |
|---|---|---:|
| `outflank` | Same decision as `homeward` after removing unused pilot state | 5 / 5 / 12 |
| `avenue` | Home must be within 45 degrees of directly away from every nearby tower | 21 / 8 / 12 |
| `rear` | Gun clear of each tower by one tile beyond displayed range and initially moving away from each | 5 / 5 / 12 |
| `safeway` | As above with two tiles, at least two enemy soldiers and only regular attacks | 5 / 5 / 12 |

On [nine assaults](results/classic_sortie_retreat.csv) against two
towers and four cavalry, the first rule called off four assaults.
The original town could lie beside the approach or even beyond the
towers. Infantry deaths went from 31 to 39, guns lost from 3 to 14
and completed towers destroyed from 16 to 8. The narrow cone never
activated. The one-tile rule acted once and lost three extra guns.
The two-tile rule left all nine matches unchanged.

## A defended way back

Now put a reachable rally point behind the guns. Let the infantry
advance until the towers hit, then send six Horsemen. They attack a
visible gun when available and acquire targets normally otherwise.
If the attacking group regains its post, the drill gives the survivors
one more attack on the original objective after 30 seconds. No fresh
troops join. Both sides use the same script apart from the declared
siege change. Observe eight minutes including setup and the tower range
upgrade.

| Maps and starting guns | Infantry deaths | Guns lost | Infantry reaching the interior | Towers destroyed | Settlements destroyed |
|---|---:|---:|---:|---:|---:|
| [Initial three](results/classic_sortie_pursuit.csv), three guns | 38 → 18 | 0 → 0 | 4 → 24 | 6 → 6 | 1 → 1 |
| Initial three, one gun | 34 → 26 | 0 → 1 | 0 → 0 | 6 → 5 | 0 → 0 |
| [Next four](results/classic_sortie_follow.csv), three guns | 48 → 19 | 0 → 0 | 8 → 37 | 8 → 8 | 2 → 4 |
| Next four, one gun | 52 → 31 | 1 → 0 | 0 → 0 | 6 → 7 | 0 → 0 |

The arrows compare Step to `safeway`. All 14 retreats reached the
second attempt. Interior counts require crossing at an opening and
reaching six tiles beyond the wall. A soldier can reach the interior
and die later. The comparison assumes a spare gun costs nothing
to add to the fixture. It does not measure the economic cost of
training and assembling a three-gun battery.

## What happens without the scripted retry?

The [initial six games](results/classic_sortie_outflank.csv) came
from siege contacts with the broader group order pilot. Four changed.
The group retreat saved two guns and lost three completed tower
kills. Its [direction check](results/classic_sortie_rear.csv) changed
two of those four, saving two guns at a cost of two tower kills.

In a separate set of [eight games](results/classic_sortie_games.csv)
using ordinary group orders, Step and the purchase, select regular
attacks on towers with an observed withdrawal. Three games changed.
At their last shared samples `safeway` destroyed 12 fewer finished
towers and lost one additional gun. Military exchange fell by 3,435
in total. Neither selection represents the frequency in all games.

Follow the [first affected parties](results/classic_sortie_parties.csv)
for ten minutes from the first changed order. Attack numbers come
from the game log. Time to the next attack is the first observed
attack task for the same group. Sampling can delay that observation.

| Seed, seat, draws | Party | Roster | Deaths | Gun deaths | Completed enemy towers destroyed on map | Home / next attack, seconds |
|---|---:|---:|---:|---:|---:|---:|
| 1844, 1, 0 | 48 | 12 | 2 → 1 | 1 → 1 | 6 → 0 | 107 / 287 |
| 1854, 1, 0 | 66 | 7 | 7 → 6 | 1 → 0 | 0 → 0 | 68 / 188 |
| 1843, 1, 5 | 56 | 8 | 8 → 8 | 3 → 3 | 4 → 0 | 68 / 188 |

The roster in 1843 spanned a missed 30-second sample. Strategy
steps 1,026 ms apart can skip the 1,000 ms logging window. The
tool requires the same pre-order members in both games. For this
older snapshot it also requires those exact survivors at the next
control snapshot. It rejects a mismatch.

## A shorter retreat

Keep the same objective. Pick a reachable, explored and undefended
tile four tiles behind the gun, call the whole group back to it and
wait eight seconds. Break the wait if the tower hits the gun. Allow
at least 45 seconds between attempts. In a second version only the
escorts move and the tile is two tiles back.

In the [two saved attacks](results/classic_sortie_recall.csv), both
versions lost all 21 members of attack 66 within five minutes.
In 106 the four-tile version lost five units,
including one gun. It did 2,814 damage with the tracked weapon to
towers, with two completed enemy towers destroyed on the map.
The shorter version lost all eight including four guns. Neither
result established whether a local rally would preserve pressure
in a fresh game.

Replay only the three games that responded to `safeway`. These are
a deliberate stress test. Each change below compares with Step in
that game. Party deaths over the first ten minutes include guns.
All other columns cover both sides' shared game duration and all
armies. Positive exchange means a better balance of military costs
destroyed versus lost. Delivery lead compares both players' resource
deposits after subtracting the cost of lost workers, troops and support.

| Order | Seed | Party deaths | Guns lost | Towers destroyed | Military exchange | Delivery lead |
|---|---:|---:|---:|---:|---:|---:|
| [Whole group](results/classic_sortie_local.csv) | 1844 | +4 | +2 | −3 | −2,010 | −1,758 |
| Whole group | 1854 | 0 | 0 | 0 | −1,680 | −3,550 |
| Whole group | 1843 | 0 | 0 | 0 | −3,115 | −3,718 |
| [Escorts](results/classic_sortie_short.csv) | 1844 | +10 | +5 | −5 | −2,820 | −4,803 |
| Escorts | 1854 | 0 | 0 | 0 | −590 | −2,167 |
| Escorts | 1843 | −1 | −1 | +3 | +675 | −494 |

The [four-tile](results/classic_sortie_local_parties.csv) and
[two-tile](results/classic_sortie_short_parties.csv) rosters show
one rally each. In 1844 the tracked gun did 5,511 damage to towers
under Step. It did 562 after the longer rally and 281 after the
shorter one. Even though the party kept its objective, its gun
lost much of the opportunity to fire. Keep looking at the orders
of the specific units under fire and at the gun's firing position.

## Reproducing the checks

Use the scripts from `9f9899cd14` for the original games. Use the
current [recovery tools](../../tools/classic_ai/pilots/recovery)
as `p`. The files in [escort_trials](../../tools/classic_ai/pilots/recovery/escort_trials)
are cumulative along these paths. Apply `roll-step-back.patch` to
the original `siege.lua` first. Each name below means the patch
of that name applied to the preceding version on its line.

```text
Step → slip → bend
Step → reply → station
Step → spreadout → counter
Step → reform → distance
Step → reform → renew → homeward → outflank → avenue → rear → safeway → rally → recall
Step → linger
Step → longer
Step → pointGuard → pointAhead
Step → blanket
```

For the [1846 saved game](CLASSIC_SAVE_REPLAY.md#citizen-movement-without-a-purchased-level),
set `src` to the verified original game directory and `old` to
the checkout with its duel harness. Set `exe` to a simulator with
the citizen speed fix and `job` to a fresh working directory.
For instance, to test attack 66 for ten minutes, use

```bash
diffs=()
for layer in reform renew homeward outflank avenue rear safeway
do
    diffs+=(--siege-patch "$p/escort_trials/$layer.patch")
done
out="$job/safeway"
EE_AI_EXP=deposits,spending python3 -IB "$p/breach_resume.py" "$src" 12130000 "$out" \
    --exe "$exe" --harness "$old/tools/classic_ai" --stop-seconds 12731 \
    --siege-patch "$p/roll-step-back.patch" "${diffs[@]}"
python3 -IB "$p/breach_escort.py" "$src" 12130000 "$job/windows.csv" \
    --seat 2 --group 66 --gun 33573610 --at-ms 12131000 --seconds 600 \
    --regular --branch safeway "$out"
```

Repeat for each needed branch and pass the other `--branch NAME PATH`
pairs to the scorer. For prefix checks supply the five-minute
branches with `--earlier NAME PATH`. For all these saves start the
observation one second after the requested checkpoint and stop the
simulation at the end of the window.

| Seed | Seat | Extra draws | Save, ms | Group | Gun | Original |
|---:|---:|---:|---:|---:|---:|---|
| 1846 | 2 | 0 | 12,130,000 | 66 | 33573610 | Orders |
| 1846 | 2 | 0 | 16,650,000 | 106 | 33576796 | Orders |
| 1846 | 2 | 0 | 17,200,000 | 114 | 33576829 | Orders |
| 1842 | 2 | 5 | 5,442,000 | 20 | 33555856 | Purchase and Step |
| 1844 | 1 | 0 | 8,354,000 | 48 | 16779662 | Purchase and Step |

The last two originals use the [purchase overlay](CLASSIC_SIEGE_RELEASE.md)
and ordinary group orders. Apply only the branch patches after Step.
Omit `--regular` for the raid in 1842.

For the drills use the [fortification fixture](../../tools/classic_ai/pilots/recovery/breach_probe.py)
with Step in the script tree, `--siege` and the private
`--groups` file made with `roll-member-orders.patch`. Supply
`--siege-script` for the altered versions and `--reference` pointing
at the Step results. The `cover_cross`, `cover_cross_axis` and
`cover_cross_rush` cases run 420 seconds each on 1811, 1812 and
1815. The `pursuit` and `pursuit_one` cases run 480 seconds on the
same seeds and then on 1820, 1825, 1828 and 1829. These were the
first four usable sites starting at 1820. The fixture rejected
1819 in the first set and 1821–1824, 1826 and 1827 in the second
for lack of a dry approach, before scoring.

The [order comparison](CLASSIC_SIEGE_RETURNS.md#full-games) uses
`copper_counterfire.py` with a CSV of `seed,seat,offset` and
`--baseline safeplant --modules siege.lua` for the ordinary games.
Pass the trial directories' shared policy name as `--trial`.
[Follow the original party](../../tools/classic_ai/pilots/recovery/copper_withdraw.py)
with `--reforms` for group retreats. The saved games, fixture and
full games answer different questions. Counts from one are never
added to the others.
