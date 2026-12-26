# Keeping the escorts close enough to help

**Rally idle escorts to the guns. Have ranged units concentrate
fire on defenders.** This is the Classic default for land armies
attacking territory with siege. In [544 matched battles](results/classic_pursuit_battles.csv)
the combination saved 592 attackers and 20 guns, cut tower damage
to escorts by 35% and destroyed 46 more towers. Across 22 full games
the candidate won five and lost five, against two wins and five
losses before. Twelve timed out. The main risk is missing a chance
to kill workers while the escort stays with the guns.

## A command that undid the tactic

In a full Classic duel on map 2831, two Phalanxes and a Catapult
marched on a Bronze wall. At 6,391,925 ms the gun was at 40,77.
One wall segment was at 38,66. These were the first orders to differ.

| Rule | Gun order | Phalanx order | Losses in 15 minutes | Completed structures destroyed | Gun damage |
| --- | --- | --- | ---: | ---: | ---: |
| Previous Classic | Attack target 16781138 | Attack the first segment | 0 | 6 | 38,658 |
| Limit all members | No new order | No new order | 2 | 5 | 44,551 |
| Limit only escorts | Attack first segment, then walk to it | Walk to first segment | 3 | 1 | 9,926 |
| Suppress the fallback move | Attack first segment | No new order | 3 | 1 | 12,943 |
| Rally alone | Attack first segment | Both move to 40,77 | 0 | 5 | 41,999 |

The third row is a trap in the original group logic. Once a soldier
had no aim, the group could issue a move to **all** members without
a separate commitment, including a gun it had just ordered to fire.
It used the first land target, even when the pursuit limit had
excluded that target. The Catapult still landed shots. Removing the
move alone did not save it. The last row gave the two Phalanxes a job.
The group received no logged enemy damage in those 15 minutes. By
30 minutes all three were still alive with ten structures taken,
nine of them wall or gate sections. The original group had lost
all three after destroying nine structures, five of them barriers.
This single example motivated a repeat test. Destruction totals
include completed farms and individual wall sections.

## Orders

The [port](../../data/ai/ageofai/mass.lua#L307) and
[upstream army code](https://github.com/Grille/Empire-Earth-Age-of-AI/blob/f34b1e23a29a8cf638c44d6c19156e9c00bce35b/dll/ai/mass.c#L351-L393)
use a distance from the middle of a formation to reject faraway
targets. A soldier can still engage within its own reach plus two
tiles. The upstream default distance is 12. Classic already looks
for nearby targets around the group. The middle of an advancing
group can be a long way ahead of its siege.

For this comparison, the [group controller](../../data/ai/lib/groups.lua)
takes the mean tile of the group's live Catapults, Trebuchets and
other ranged siege, rounding each coordinate down. An escort member
can pick a new target if it passes the usual rules and either

* the target is within six tiles of the guns, or
* the target is within that member's range rounded down to whole
  tiles, plus two.

The six-tile rule uses squared distance. It covers buildings too.
It leaves the current aim alone while that aim remains a candidate.
The group may keep walking and the enemy can still draw a soldier
away by running after it has been targeted. The guns are free to choose
distant targets. The last gun dying releases the escort on the
next assignment.

When the rule leaves a soldier without any other target and the
formation is still fighting, suppress the advance toward the first
land target. Order only those unassigned soldiers more than two
tiles from the center back to the battery. Give that forced move
at most once every four seconds per group. The
[order tests](../../tools/classic_ai/pursuit_tests.lua) check the
whole turn, including the Catapult's order and which soldiers walk.

The combined version also gives ranged members, including guns,
a preference when choosing between enemy soldiers. A target already
assigned some attack gets a four-tile advantage if three times that
attack is still below its HP. A wounded target gets up to two tiles
of preference. This uses estimated attack for the current update.
Armor, range, projectiles in flight and actual arrival times can all
change how much damage lands.

This applies to regular land attacks on territory (mission 2) when
[Classic's siege controller](../../data/ai/classic_lua/army.lua)
is active, starting in Copper. It leaves raids, pushes, defense,
air, navy, Deathmatch and explicit formation orders alone. Existing
siege commands and commitments take priority. Search for
`classic_lua fort.cover` in a playtest log. It gives the group, battery
center, member ID, target ID and target tile on the first exclusion.
A skipped candidate could also have lost the ordinary target ranking.
The full-game analysis checks actual orders separately.

## Battles at fixed cost

Each fight ran for seven game minutes with Classic orders against
defenders hunting the guns, two towers and a Barracks. The attacker
used both player numbers. No extra recruits were added. Military
exchange is the replacement cost of guards killed less the cost of
the attackers killed. Gains compare this value to the same position
with the previous Classic orders. A positive change favors the attack.
Gun deaths are a subset of deaths.

First isolate the effect of the rally, leaving ranged preferences
unchanged. Then add focus on the same starting positions.

| Army source | Positions | Dead | Guns lost | Towers down | Barracks down | Exchange gain, mean / median |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| First four contact maps | 60 | 257 → 186 | 56 → 56 | 72 → 77 | 36 → 38 | +95 / +30 |
| Other seven contact maps | 76 | 353 → 257 | 60 → 54 | 106 → 116 | 53 → 54 | +160 / 0 |
| Earlier armies, two approaches | 204 | 2,667 → 2,563 | 284 → 289 | 128 → 128 | 47 → 47 | +36 / 0 |
| Earlier armies, paired walls | 204 | 2,734 → 2,612 | 314 → 310 | 121 → 131 | 44 → 43 | +51 / 0 |
| All | 544 | 6,011 → 5,618 | 714 → 709 | 427 → 452 | 180 → 182 | +65 / 0 |

The first two sets use [34 marching groups](CLASSIC_GUARD_SIGHTINGS.md)
and the first armed defenders they saw, on two approaches. The
[other 51 groups](results/classic_tower_rosters.csv) fought 13 guards
on two approaches with different widths, separations and walls.
On their walled approach the rally **lost** ten more guns and
destroyed seven fewer towers. On the open approach it saved five
guns and took seven more towers.

In the last set 12 guards fit in one rank. We could add nine wall
segments while holding every other unit, its starting tile, terrain,
approach and player number fixed. The 102 walled positions saved 53
attackers and five guns and took eight more towers. On open ground
the rally saved 69 attackers, lost one more gun and took two more
towers.

These comparisons reuse 85 armies from 32 source seeds. Exchange
improved in 250 positions and fell in 173, with 121 ties. Averaging
the positions within each seed first gives a gain of 40 on average
and 68 at the median. There were 24 ahead, seven behind and one tied.
Removing seed 1986, which contributed 11,030 of the 35,455 resources
gained, still gives +49 per position. Tower damage to escorts fell
from 441,169 to 306,921. Guards killed rose from 3,636 to 3,738.
Including destroyed structures gives +74 per position.


With ranged focus as well, guards killed reached 3,763 and tower
damage to escorts fell to 288,622. Military exchange improved in
265 fights, fell in 165 and tied in 114. Giving each seed equal
weight yields a mean gain of 84 and a median of 74. Twenty-four
seeds improved, seven got worse and one tied.

## Which part helped?

All rows below compare the listed order with the previous Classic on
the **same 544 positions**. A negative change to deaths is good.
Labels refer to the [replay scripts](../../tools/classic_ai/battles/pursuit_variants.py).
The first two versions retained the fallback march. The rally version
uses the same pursuit rule as the second.

| Rule | Attacker deaths | Gun deaths | Towers down | Barracks down | Mean exchange gain |
| --- | ---: | ---: | ---: | ---: | ---: |
| Limit both guns and escorts (`actual`) | −156 | −18 | +18 | +6 | +37 |
| Limit only escorts (`escort`) | −267 | −21 | +22 | +7 | +52 |
| Limit only guns (`artillery`) | +26 | 0 | −4 | −10 | −17 |
| Limit both against soldiers only (`soldier`) | −157 | −20 | +18 | +4 | +19 |
| Limit escorts and drop the fallback march (`waitCrew`) | −177 | +1 | +21 | −7 | +26 |
| Rally (`nearCrew`) | −393 | −5 | +25 | +2 | +65 |
| Ranged focus alone (`ranged`) | −68 | −12 | +12 | +1 | +32 |
| Limit only escorts and focus (`careFire`) | −342 | −34 | +31 | +12 | +84 |
| Drop the fallback march and focus (`waitFocus`) | −223 | −16 | +23 | −3 | +46 |
| Rally and focus by guns only (`batteryFocus`) | −503 | −15 | +41 | +4 | +85 |
| Rally and focus by other ranged troops only (`bowFocus`) | −482 | −9 | +43 | +8 | +85 |
| Rally and focus (`nearFocus`) | −592 | −20 | +46 | +6 | +103 |

Ranged focus uses the [shared target scorer](../../data/ai/lib/groups.lua).
It favors wounded soldiers and soldiers that have already drawn
some fire this update, with a cutoff based on current HP and the
attack assigned so far. The cutoff is an estimate. The other
weapons' actual counters and projectile travel times can differ.
The two narrower versions each gained 85 per fight. Focusing the
entire ranged force gained 103. On the 136 contact positions alone
the gains from adding focus were small. The main effect came from
the earlier armies against a fixed guard.

Four more ideas were tried only on the 136 contact positions.
Limiting only escorts chasing soldiers (`guard`) lost 15 resources
per fight. Using the army center (`tether`) gained 12. Giving
preference to targets vulnerable to the attacker using
[weapon factors](CLASSIC_WEAPON_FACTORS.md) (`damage`) gained five.
Focusing all attackers on soldier targets (`focus`) gained 13.

## Does focus merely delay the breach?

Running the same 204 paired positions for
[ten minutes with the rally](results/classic_pursuit_long_nearCrew.csv)
and [ten with focus added](results/classic_pursuit_long_nearFocus.csv)
changed the result behind the walls. No additional attacking units
or guns died between the two cutoffs in any arm.

| All 204 positions | Towers at 7 min | At 10 min | Barracks at 7 min | At 10 min | Barracks behind walls only, 7 → 10 min |
| --- | ---: | ---: | ---: | ---: | ---: |
| Previous Classic | 121 | 122 | 44 | 55 | 14 → 25 |
| Rally | 131 | 133 | 43 | 55 | 14 → 26 |
| Rally and ranged focus | 137 | 139 | 41 | 60 | 9 → 28 |

At seven minutes on the walled sites the rally increased gun damage
to walls from 215,208 to 242,031, and to towers from 124,473 to
135,620. The Barracks took 17,640 from guns against 17,911 before.
With focus added, damage to the Barracks from guns reached 27,142
by ten minutes, up from 24,360 in the original battles. Counting
only buildings destroyed by seven minutes would have missed the
follow-through. These tests contain no repair workers or new recruits.

## Full games with the rally alone

Play Classic against Classic from Prehistoric for up to 12,000 game
seconds. Use a random civilization and alternate the candidate seat by
seed parity. The opponent always uses the previous Classic.
The [paired report](results/classic_pursuit_games.csv) scores each
pair at its last shared sample. Total match outcomes refer to the
actual finish or timeout. The deposit lead is our deliveries less
our opponent's. Military exchange excludes citizens and buildings.
An increase in enemy worker deaths is usually favorable.

The first four seeds exposed the original problem. Ten more from
the earlier set and eight fresh seeds followed. Four of 22 games
had no change in orders with the rally alone. Keep those ties. In
this table each arrow gives the total before and after the rally.
The last two rows show changes per game.

| Whole player | Earlier 14 | Fresh 8 | All 22 |
| --- | ---: | ---: | ---: |
| Wins / losses / timeouts | 1 / 1 / 12 → 3 / 1 / 10 | 1 / 4 / 3 → 1 / 5 / 2 | 2 / 5 / 15 → 4 / 6 / 12 |
| Own worker combat deaths | 1,972 → 1,942 | 2,178 → 2,465 | 4,150 → 4,407 |
| Enemy worker combat deaths | 2,678 → 3,007 | 713 → 922 | 3,391 → 3,929 |
| Completed enemy guard towers taken | 55 → 82 | 34 → 32 | 89 → 114 |
| Lost to tower fire | 1,311 → 1,311 | 540 → 485 | 1,851 → 1,796 |
| Guns lost | 160 → 169 | 52 → 49 | 212 → 218 |
| Military exchange, mean / median | +58 / +242.5 | +176 / +607.5 | +101 / +242.5 |
| Deposit lead, mean / median | +5,551 / +1,422.5 | +3,207 / 0 | +4,699 / +173.5 |

The rally alone improved military exchange on 11 maps and hurt on
seven. Own deliveries gained 2,101 on average with a median change
of zero. Three of the fresh games were unchanged. On the other
five, the field armies ended 53 troops smaller in total. These
are single draws from each map. A stronger exchange can still
leave the town poorly defended.

### Who made the attack?

The [decision records](results/classic_pursuit_orders.csv) follow
the soldiers who originally left town. The [verifier](../../tools/classic_ai/pilots/recovery/pursuit_orders.py)
requires the same departure roster and the first excluded target to
appear at the first change in orders. It checks that an accepted
attack on that target really changed. A single turn can contain several
attack batches. On 2826, the first target to be excluded was the third
one ordered in the original game. The first two batches also changed.

Track members after upgrades and reassignment. Credit only their own
kills. Count the original soldiers without recorded deaths when a gun
is lost. This is an upper bound on how many could help. They may
have split up or joined another group. The windows use the same
game clock and require complete follow-up in both arms. A battle
ending early can remove it from the longer windows.

| Since first changed order | Groups | Attackers lost | Guns lost | Enemy workers killed | Structures taken | Military exchange gain, mean / median |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 2 min | 18 | 51 → 30 | 4 → 4 | 18 → 2 | 8 → 6 | +20 / 0 |
| 5 min | 18 | 114 → 77 | 20 → 13 | 37 → 17 | 37 → 32 | +306 / +125 |
| 15 min | 17 | 181 → 193 | 30 → 32 | 65 → 56 | 30 → 79 | +269 / +70 |
| 30 min | 16 | 184 → 182 | 32 → 31 | 67 → 62 | 37 → 84 | +372 / +50 |

At five minutes the original groups had lost ten members to towers,
down from 19. Only five guns died with the last original escort
already dead, down from ten. At 30 minutes 31 of the 32 guns
were gone anyway. Of the 47 extra structures, 31 were farms, four were barriers,
three were towers and nine were other buildings.
On 2808 alone the new orders accounted for 23 destroyed farms.
One trade is clear. Staying near the guns can cost an early chance
to hit workers.

### Where the rally lost workers

Two maps in the fresh set added 397 worker deaths between them.
Both armies first changed orders **after** falling behind in age.
Both stayed in Bronze throughout, even in the original games.

| Map | Enemy at first change | Workers killed before change | First 5 min | Next 10 min | Rest of shared time | Workers left |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| 2835 | Industrial | 354 | 28 → 19 | 68 → 185 | 133 → 202 | 104 → 49 |
| 2839 | Middle Ages | 72 | 8 → 9 | 21 → 15 | 235 → 460 | 100 → 2 |

The first groups on these maps lost all 12 members in both versions
within 15 minutes. Neither group killed a worker or took a building.
Partisans killed 161 of the 185 workers on 2835 in the second interval
with the rally. On 2839 the additional deaths accumulated later,
turning a timeout into a loss. An earlier age gap is a separate
problem worth testing. The rally could still have made the collapse
worse.

## Rally and focus together

Use the [combined comparison](results/classic_pursuit_combined.csv)
to judge the version in play. Each comparison uses its own matched
cutoff. If the new tactics end a game earlier, the old version is
also scored earlier. That changes the control totals between tables.

| Whole player | Earlier 14 | Fresh 8 | All 22 |
| --- | ---: | ---: | ---: |
| Wins / losses / timeouts | 1 / 1 / 12 → 3 / 1 / 10 | 1 / 4 / 3 → 2 / 4 / 2 | 2 / 5 / 15 → 5 / 5 / 12 |
| Own worker combat deaths | 1,965 → 1,701 | 2,229 → 1,989 | 4,194 → 3,690 |
| Enemy worker combat deaths | 2,470 → 3,065 | 791 → 890 | 3,261 → 3,955 |
| Completed enemy guard towers taken | 48 → 90 | 41 → 38 | 89 → 128 |
| Lost to tower fire | 1,277 → 1,045 | 512 → 378 | 1,789 → 1,423 |
| Guns lost | 160 → 146 | 51 → 51 | 211 → 197 |
| Military exchange, mean / median | +5,502.5 / +4,037.5 | +128 / 0 | +3,548 / +1,035 |
| Deposit lead, mean / median | +17,614 / +18,856 | +3,533 / +2,503 | +12,494 / +8,481 |

There were 13 better exchanges, six worse and three ties. Removing
2827, the largest gain, leaves +2,760 per game. The new maps were
more even. Classic took three fewer towers, with three
better exchanges, three worse and two ties. Removing their largest
gain on 2839 gives −954 per game on the remaining seven.

Across all maps Classic delivered 3,681 more resources on average
and 465 more at the median. The median map saved one worker. The
number of surviving workers gained 8.8 on average and nine at the
median. The military headcount fell by 2.8 on average and grew by
4.5 at the median. One game, 2825, ended with 176 fewer troops
at the common time. A bigger army at the cutoff can mean
reinforcements arrived or an attack never left. Inspect the orders
before interpreting either change.

### First attack affected by either change

The [original groups](results/classic_pursuit_armies.csv) started
with the same members on both sides of the comparison. The first
change coincided with an excluded target on 17 maps. On 2822 and
2833 the first change was a shot. On 2839 the pursuit limit and
focus both affected the same turn. Count that group only once.

| Time | Groups | Attackers lost | Guns lost | Workers killed | Structures taken | Exchange gain, mean / median |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 2 min | 19 | 52 → 31 | 5 → 5 | 17 → 2 | 10 → 6 | −15 / 0 |
| 5 min | 19 | 111 → 81 | 19 → 15 | 38 → 19 | 41 → 25 | +261 / +120 |
| 15 min | 18 | 178 → 200 | 29 → 31 | 66 → 54 | 34 → 60 | +434 / +75 |
| 30 min | 17 | 181 → 192 | 31 → 30 | 68 → 55 | 41 → 67 | +431 / +105 |

After 30 minutes the extra 26 structures include 13 farms, seven
barriers, two guard towers and four other buildings. Eleven exchanges
improved and six got worse. The guns inflicted 237,881 damage against
216,727. The early reduction in losses was temporary. At the last
cutoff, 30 of 31 original guns were dead.

For a playtest, watch where the escort stops chasing and whether a
gun under attack gets help. Check again once the first wall drops.
The full-game result favors these orders for attacks on a town. An
early chance to kill a worker can slip away, and the surviving escort
still needs a way to protect or replace a damaged weapon.

### What did focus change?

The [direct pairs](results/classic_pursuit_focus.csv) use the
[identical group script](../../tools/classic_ai/pilots/recovery/copper_counterfire.py)
except for the one targeting condition. Against rally alone, adding
focus gained 3,246 in military exchange on average and 1,310 at the
median. Enemy guard towers taken rose from 102 to 125. Worker
deaths fell from 4,445 to 3,740. The median saving was five.
Exchange gained 5,218 per game on the earlier maps but lost 204 on
the fresh eight, where it was unchanged at the median.

The [first changed attacks](results/classic_pursuit_shooters.csv)
give a reason to keep testing this. Eighteen games changed an
order. On each side the first named attacker in the first changed
batch belonged to the same departing group. A command has a first
ID, count and digest. A changed batch need not mean its first
member switched targets.

After 15 minutes those groups won 153 more resources in military
exchange on average and 65 more at the median. Eleven improved,
five got worse and two tied. They lost 163 members against 153
and took 32 structures against 52. The gun losses were identical
at 32 of 33. Map 2808 accounted for 12 extra deaths and 16 fewer
farms destroyed. Without that one map, deaths changed from 141 to
139, enemy workers killed from 14 to 24 and structures taken from
27 to 22.

## Reproduce the battles

From the revision that introduced this note, set `bank` to a **new**
absolute directory and `exe` to the absolute path of the
[PGO simulator](CLASSIC_WEAPON_FACTORS.md). The battle harness
uses the published departure and sighting tables. The comparison
reads the deployment lists, battle logs, manifests and exact controller
bytes. It checks that adding a wall to the paired panel leaves the
battle site unchanged.

```bash
set -euo pipefail
mkdir -p "$bank/source/build" "$bank/tests"
git archive 9173a765f6 data/ai data/db data/lang tools | tar -xf - -C "$bank/source"
ln -s "$PWD/build/data-root" "$bank/source/build/"
b=tools/classic_ai/battles
f="$bank/tests"
base="$bank/source/data/ai/lib/groups.lua"
orders="$PWD/data/ai/lib/groups.lua"
python3 -IB "$b/pursuit_variants.py" "$base" "$orders" "$bank/variants"
run_case() {
    (cd "$bank/source" && python3 -IB "$b/run.py" "$@" --seconds 420 --jobs 3 --exe "$exe")
}
for part in pilot later wall paired; do
    python3 -IB "$b/contact_orders.py" "$part" "$f/${part}base.json"
    python3 -IB "$b/contact_orders.py" "$part" "$f/${part}trial.json" --trial
    run_case "$f/${part}_base" --replay "$f/${part}base.json"
    modes=(nearCrew waitCrew escort actual artillery soldier ranged careFire nearFocus waitFocus batteryFocus bowFocus)
    if [[ $part == pilot || $part == later ]]; then
        modes+=(guard focus damage tether)
    fi
    for rule in "${modes[@]}"; do
        run_case "$f/${part}_$rule" --replay "$f/${part}trial.json" \
            --trial-groups "$bank/variants/$rule.lua"
    done
done
python3 -IB "$b/pursuit_variants.py" "$base" "$orders" "$bank/review" --review "$f"
cmp "$bank/review/battles.csv" docs/Ai/results/classic_pursuit_battles.csv
mkdir "$f/long"
(cd "$bank/source" && python3 -IB "$b/run.py" "$f/long/paired_base" --exe "$exe" \
    --jobs 2 --seconds 600 --replay "$f/pairedbase.json")
for rule in nearCrew nearFocus; do
    (cd "$bank/source" && python3 -IB "$b/run.py" "$f/long/paired_$rule" --exe "$exe" \
        --jobs 2 --seconds 600 --replay "$f/pairedtrial.json" --trial-groups "$bank/variants/$rule.lua")
    python3 -IB "$b/contact_orders.py" paired "$bank/$rule.csv" --seconds 600 \
        --report "$f/long/paired_base" "$f/long/paired_$rule" "$bank/variants/$rule.lua"
    cmp "$bank/$rule.csv" "docs/Ai/results/classic_pursuit_long_$rule.csv"
done
```

## Reproduce the full games

Use the same `bank`, `exe` and generated variants from the battle
commands above. The common gameplay files for the duels include
[second batteries](CLASSIC_SECOND_BATTERY.md). Keep the analysis
tools from the revision introducing this note. Each candidate has the
same zero-draw Copper marker.

```bash
set -euo pipefail
p=tools/classic_ai/pilots/recovery
mkdir -p "$bank/live/build" "$bank/arms"/rng{home,nearCrew,nearFocus}00
git archive 21a3edfc24 data/ai data/db data/lang tools | tar -xf - -C "$bank/live"
ln -s "$PWD/build/data-root" "$bank/live/build/"
python3 -IB "$p/copper_roll.py" "$bank/live/data/ai/classic_lua/main.lua" "$bank/arms/rnghome00/main.lua" 0
for arm in nearCrew nearFocus; do
    mkdir "$bank/arms/rng${arm}00/lib"
    cp "$bank/arms/rnghome00/main.lua" "$bank/arms/rng${arm}00/"
    cp "$bank/variants/$arm.lua" "$bank/arms/rng${arm}00/lib/groups.lua"
done
export EE_AI_EXP=deposits,spending
duel() {
    local seed=$1 seat=$2 policy=$3 out
    out="$bank/games$seat/rng${policy}00/$seed"
    mkdir -p "$(dirname "$out")"
    (cd "$bank/live" && python3 -IB tools/classic_ai/local_duel.py "$out" --exe "$exe" \
        --seed "$seed" --seconds 12000 --random-civ --candidate "$bank/arms/rng${policy}00" --candidate-seat "$seat")
}
echo seed,seat,offset > "$bank/all.csv"
for seed in 2831 2827 2808 2812 2804 2814 2821 2822 2824 2825 2826 2828 2829 2830 {2832..2839}; do
    seat=$((1+seed%2))
    echo "$seed,$seat,0" >> "$bank/all.csv"
    duel "$seed" "$seat" home
    duel "$seed" "$seat" nearCrew
    duel "$seed" "$seat" nearFocus
done
score() {
    python3 -IB "$p/copper_counterfire.py" "$bank"/games{1,2} "$bank/$1.csv" "$bank/$2.csv" \
        --seconds 12000 --baseline "$3" --trial "$4" --modules lib/groups.lua
    cmp "$bank/$2.csv" "docs/Ai/results/classic_pursuit_$2.csv"
}
score all games home nearCrew
score all combined home nearFocus
score all focus nearCrew nearFocus
python3 -IB "$p/pursuit_orders.py" "$bank/games" "$bank/games.csv" --policy nearCrew > "$bank/orders.csv"
cmp "$bank/orders.csv" docs/Ai/results/classic_pursuit_orders.csv
python3 -IB "$p/pursuit_orders.py" "$bank/games" "$bank/focus.csv" --policy nearFocus > "$bank/shooters.csv"
cmp "$bank/shooters.csv" docs/Ai/results/classic_pursuit_shooters.csv
python3 -IB "$p/pursuit_orders.py" "$bank/games" "$bank/combined.csv" --policy nearFocus --combined > "$bank/armies.csv"
cmp "$bank/armies.csv" docs/Ai/results/classic_pursuit_armies.csv
```
