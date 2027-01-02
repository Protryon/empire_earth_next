# Classic infantry wait for ranged siege

Classic uses these orders in ordinary land attacks, raids and pushes
from Copper. This change only directs units that exist. An idle Siege
Factory can still spend a whole match without making a Catapult.
The [production tests](CLASSIC_SIEGE_PRODUCTION.md) and
[earlier orders](CLASSIC_SIEGE_ORDERS.md) separate those questions.
The [purchase pilot](CLASSIC_SIEGE_PURCHASE.md) keeps the new
orders on both sides of the comparison.

## What a player should see

* An attacking group needs a ranged siege weapon and three armed
  escorts within 12 tiles of the guns. If the guns outrange the
  visible defence by more than half a tile, withdraw the infantry
  behind them. A tower that hit the party gets first priority.
  Repeat the withdrawal if troops turn back on their own.
* The closest escorts can respond to a counterattack on a gun.
  The group hands close fights, superior enemy forces and defences
  it cannot outrange back to ordinary combat. A nearby attacking
  party looking at the same tower can wait with the battery.
  Home defenders keep their usual orders.
* A lone gun under repeated fire at half health or less can take
  a step back. Require two hit observations within 8.5 seconds and
  wait at least 30 seconds before adjusting that gun again on this
  target. Moving at every hit continually interrupted firing.
* Without a tower in the way, break a wall on the route to the
  objective. Give the guns nine seconds to approach the gap before
  sending the party through. A second wall or rear tower can start
  another engagement. A raid can spend at most two extra minutes
  on a live attack or crossing. It still has casualty and return
  conditions.
* Losing sight of a target never proves a breach. A gun already
  approaching its firing position gets up to 18 seconds to finish
  the move. No attack on a hidden unit is issued. Recheck the gap
  every five seconds while visible. A new wall foundation there
  invalidates it. Forget an unconfirmed opening after three minutes.

The [controller](../../data/ai/classic_lua/siege.lua) is optional in
[shared group orders](../../data/ai/lib/groups.lua). Only
[Classic](../../data/ai/classic_lua/army.lua) supplies it. Deathmatch
and variants using the separate siege tactic keep their own orders.
No special units, prices, sight, pathfinding or simulation rules
are enabled for gameplay.

## Matched drills

The [old orders](results/classic_siege_live_before.csv) and
[new orders](results/classic_siege_live_after.csv) faced 25 layouts
and tasks on four maps apiece. Eight controls with no escort or no
gun matched through the final tick. The other 92 used 1,288 Spearmen
and 256 Catapults per side of the comparison. Some had a second
party, four defending Horsemen, a wounded front rank, a second wall
or a tower behind the wall. All 32 upgraded defences bought the
range improvement. Their observed range had to reach six tiles
before the group set out. The attackers started two tiles farther back
in both versions of those cases.

| At the original time limit | Standard, old | Standard, new | Upgraded, old | Upgraded, new |
|---|---:|---:|---:|---:|
| Fights with both kinds of unit | 60 | 60 | 32 | 32 |
| Infantry dead, all causes | 290 | 6 | 194 | 11 |
| Catapults dead, all causes | 4 | 1 | 6 | 3 |
| Tower hits on infantry | 651 | 66 | 425 | 86 |
| Tower hits on guns | 31 | 44 | 120 | 468 |
| Tower damage to infantry | 34,880 | 4,612 | 22,940 | 5,904 |
| Tower damage to guns | 155 | 220 | 600 | 2,340 |
| Towers down | 72 | 88 | 40 | 52 |
| Front wall segments down | 141 | 56 | 80 | 32 |
| Infantry through the gap and six tiles beyond | 0 | 769 | 0 | 425 |
| Settlements destroyed | 0/52 | 47/52 | 1/32 | 29/32 |

**The guns still get hit.** Against upgraded defences they took
1,740 more HP of damage and three fewer guns died. Those three
remaining losses were in the Horsemen cases. Credit for passing
through the opening requires crossing at or next to a destroyed
segment after it fell, then reaching the interior. Going around
the end of a wall can still win a fight. It never earns that credit.

The [extensions](results/classic_siege_live_extra.csv) repeat all
four maps on both sides for each slow case, including the ones
that had already succeeded. All 12,960 earlier checks and 44,706
game log lines matched. For each version, replace the original
four lone-gun runs and eight double-wall runs with these longer
runs. Classic went from 1/84 to 84/84 settlements on the extended
comparison. Infantry deaths went from 491 to 17. The original
comparison was 484 to 17.

These are scripted Bronze fights where a force is already present.
The drill uses test-only placement. It tests how to fight and how
to reach a given objective. The full-game comparison below is the
check on training, grouping and first contact under normal rules.

## A full match with the original economy

[Seven selected matchups](results/classic_siege_live_games.csv) used the
same Prehistoric openings, random civilizations and 150-minute limit
on each side of the comparison. Four had normal Classic opponents,
three faced the same experimental forward-tower opponent in both games.
The four ordinary cases also ran with the change on both sides.
That makes 18 games. The [order log](results/classic_siege_live_orders.csv)
contains 24 decisions from each of the two changed versions of 1780.
The remaining six matchups reproduced every checked tick and gameplay
event with no new orders.

On 1780 the first different command came at 118:59 on the strategy
step that opened fire. Both updated versions won at 142:51.
[Extending the control](results/classic_siege_live_long.csv) matched
all 10,544 earlier simulation checks and 78,302 events. It also
won, at 166:35. This is one win 23:44 earlier, with the same winner.
We used this map to debug the orders, so keep it out of win-rate
estimates.

### Why an opening was wasted

The [saved branches](results/classic_siege_live_branches.csv) start at
122:05 and 122:29 on the same attack. Group 36 had four escorts
and Catapult 16793292. Wall 33556337 fell at 122:26. Switching from
fighting to moving caused the army manager to treat the attack as
finished. The group promptly aimed at the adjacent wall 33556338.

| Orders after that breach | Damage to adjacent wall by that gun | First hit on tower | First tower down | Damage received from that tower | Original five recorded dead |
|---|---:|---:|---:|---:|---:|
| Choose a new task | 7,750 | 126:42 | 128:24 | 130 | 4 |
| Retain objective | 2,086 | 122:49 | 124:37 | 145 | 5 |
| Also refresh the visible gap | 0 | 122:49 | 124:37 | 145 | 5 |
| Also withdraw a badly hit gun | 0 | 122:49 | 124:54 | 90 | 0 |

Here the first row already uses the new firing and screening orders.
The two saves give the same answer for each listed choice. Each
branch is a continuation of an observed state. Only the original
unmodified replay must match its reference. The final withdrawal
branch also matched the full new game from both saves. Five more
withdrawal settings in the branch table start at the second save.
An ID can change at upgrade. Death counts use the original five IDs
and end at the branch's own final timestamp.

[Ten firing orders](results/classic_siege_live_volleys.csv) track what the
named gun did in the finished game. It fired 26 hits into the first
wall. It took 18 hits from the first tower, pulled back once, and
dealt all 1,691 HP to that tower in 14 hits. This is why both orders
and actual damage matter for playtests.

## How to reproduce the checks

Use the PGO simulation and a staged data tree as in the
[earlier drills](CLASSIC_ESCORT.md). Run the same fixture on each
side. Supplying the controller to both versions is intentional.
The old group code ignores the extra argument. This isolates the
orders without changing spawn times, visibility or the defender.

```bash
set -e
p=tools/classic_ai/pilots/recovery
out=$(mktemp -d)
git show e1339eb1ca:data/ai/lib/groups.lua >"$out/old.lua"
run_pair() {
    local name=$1
    shift
    local probe=(python3 -I "$p/breach_probe.py")
    local common=(--exe "$exe" --jobs 2 --siege "$@")
    "${probe[@]}" "$out/${name}-base" "${common[@]}" --groups "$out/old.lua"
    "${probe[@]}" "$out/${name}-test" "${common[@]}" --reference "$out/${name}-base"
}
regular=(--seeds 1811 1812 1815 1819)
up=(--seeds 1811 1812 1815 1820)
run_pair regular "${regular[@]}" --seconds 420 --cases outside inside open two raid push pair one foot solo sortie lead follow rush layer second double
run_pair range "${up[@]}" --seconds 540 --cases range_rush range_sortie range_layer range_double range_two range_raid
run_pair slow "${up[@]}" --seconds 840 --cases range range_one
run_pair one "${regular[@]}" --seconds 720 --cases one
run_pair second "${regular[@]}" --seconds 660 --cases double
run_pair rear "${up[@]}" --seconds 780 --cases range_double
python3 -I "$p/breach_probe.py" "$out/load" --exe "$exe" --siege --seeds 1811 --cases second --seconds 420 --verify-save-at-ms 60000 160000 230000
python3 -I "$p/breach_probe.py" "$out/load-range" --exe "$exe" --siege --seeds 1811 --cases range_two --seconds 540 --verify-save-at-ms 180000 320000
```

For the recorded tests the old group ignored an earlier copy of the
controller. `--siege-script` names the one replacement allowed in
addition to the group code, with both players' scripts checked.
The tables retain both hashes. On a fresh checkout leave that flag
off to use the same controller on both sides. The group, terrain,
initial roster, start time and damage trigger are checked before
allowing the first divergence. `--score` reads an existing bank.

To run the exact stock matchup without private modules, use the
checkout with these orders and no further strategy changes.

```bash
EE_AI_EXP=deposits,spending python3 -I tools/classic_ai/local_duel.py "$out/full" --exe "$exe" --seed 1780 --seconds 9000 --random-civ
python3 -I "$p/playtest_walls.py" "$out/full/game.log" "$out/aim" --self-play
```

It repeated all 10,042 checks and the complete gameplay event
stream of the comparison that assigned the new orders to both seats.

For an ordinary game use `playtest_walls.py LOG OUT`. For an
AI-only log add `--self-play` to skip human construction orders.
`volleys.csv` follows the named gun in each volley until its next
order, the target's destruction, loss of the gun, reassignment,
a confirmed passage or the end of available evidence. Incoming
damage counts only hits on that gun from the named target. An
unfilled stop time means there was no closing event in the log.
No extra logging switch is required for the new strategy decisions.

The [seven reloads](results/classic_siege_live_saves.csv) matched
4,393 simulation checks through the ends of the runs. The two
full-match checkpoints bracket the first adjustment. Some intervals
overlap. They test replay fidelity, not additional games.

## Interrupting visible repairs

At `a142038d76`, a battery of two or more guns can use one to
[interrupt a repair](CLASSIC_NAVAL_COUNTERS.md#spotting-repairs).
The worker has to be visible, repairing this exact damaged building
and within the gun's present range. Pulling a damaged gun to safety
still takes priority. The other guns stay on the building. Everyone
fires at the building if a full volley could finish it. This uses
attack and the damage multiplier as an estimate before armor and
misses. The log records accepted diversions as `fort.crew`.

[Each order comparison](results/classic_pace_repair_guns_orders.csv)
lasts up to 315 seconds. The first panel uses one, two or four
Trebuchets, two guard towers and three relief waves. The second
uses two, four or six guns, 24 melee troops and six ranged troops
in Bronze, Middle and Industrial. Six riders arrive on 1982 and
twelve on 1991. The third swaps the player seats on the second
panel, changing which civilization attacks. These are related
formations on two maps. Counts below compare `26fd68701d` to
the finishing-volley rule, with one column per objective or cost.

| Active crews | Orders changed | Towers destroyed | Barracks destroyed | Attackers lost | Guns lost (included) | Military exchange |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Relief waves, 24 pairs | 3 | 48 → 48 | 23 → 22 | 104 → 101 | 26 → 25 | 33,770 → 34,190 |
| Broader lines, 72 pairs | 32 | 120 → 124 | 49 → 53 | 549 → 535 | 125 → 125 | 9,750 → 11,410 |
| Reversed, 72 pairs | 30 | 118 → 118 | 51 → 51 | 492 → 495 | 122 → 119 | 13,390 → 13,870 |

In all 168 pairs the mean change in military exchange was +15.2
resources per attack. Twelve improved, five worsened and 151 tied,
so the median was zero. Counting structures and workers as well,
the mean was +27.0, with 19 better and eight worse. The lower bound on
HP repaired fell by 30,628. It measures damage beyond tower health
and misses repairs on surviving towers. All 24 extra idle controls
kept identical commands. There is no full-game win estimate here.

The unrestricted pilot let a gun leave the final volley. It reduced
military exchange by 980 in the broader lines and gained two towers.
Keep the finishing check. One fewer barracks fell in the relief
waves under either version. In the reversed panel the three saved
guns came at a cost of six other attackers.

To repeat the paired test, use a separate checkout of `a142038d76`
with the rebuilt simulator, preserve the new module in the output
directory and put the reference module in the checkout. Use absolute
paths for `OUT`, `DATA` and `SIM`.

```sh
mkdir -p "$OUT"
c=data/ai/classic_lua/siege.lua
b=tools/classic_ai/battles
cp "$c" "$OUT/volley.lua"
git show 26fd68701d:"$c" > "$c"
for p in repairs repair-lines repair-reverse
do
    python3 -IB "$b/bombardment.py" "$p" "$OUT/$p.json"
    python3 -IB "$b/run.py" "$OUT/$p" --replay "$OUT/$p.json" \
        --data "$DATA" --exe "$SIM" --trial-siege "$OUT/volley.lua" --seconds 315 --jobs 4
    python3 -IB "$b/bombardment.py" "$p" "$OUT/$p.csv" --rescore "$OUT/$p" --name volley
done
cp "$OUT/volley.lua" "$c"
```
