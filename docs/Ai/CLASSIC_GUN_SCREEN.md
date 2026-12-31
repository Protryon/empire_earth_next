# Moving a threatened gun behind its escort

In three attacks with four guns each, all twelve guns were lost.
On 57904 seat 2, Phalanxes reached Catapults that were still firing
at a building. The army had escort orders. The target of the
counterattack had no move of its own.

## Tactic

In [siege.lua](../../data/ai/classic_lua/siege.lua), keep the existing
intercept. On a confirmed hit from an armed melee soldier of the
target player within three tiles, let one affected gun move behind
a nearby escort. Require an offensive land mission outside an active
battery line. Never use an older remembered hit to start a new move.

Choose the nearest qualifying soldier within four tiles on the side
away from the attacker. Require a weapon that can hurt that attacker.
Aim two tiles beyond the soldier. Require explored ground, a reachable
destination and room outside the firing ranges of known defenses and
visible armed units. This checks the destination. It cannot guarantee
the path or predict where a pursuing rider will go.

Only an accepted order marks the gun busy. Keep the move while it
still has the same objective and destination. A rejected order leaves
the gun available and the escort can still counterattack. Search
a playtest log for `fort.screen` to see group, gun, opponent, escort
and destination. [Order tests](../../tools/classic_ai/siege_tests.lua)
cover a second attacker, a blocked move and resuming control after
an arrival or a change of objective.

## Full game test registered before launch

Play Classic against Classic from Prehistoric on 58401–58424.
Use the previous policy in both seats for the mirror, then change
one seat at a time against the same opponent. The pinned comparison
is `65681ca4ee` to `1c8ddce466`. Only siege.lua changes during play.
It includes worker relief and leaves the amount of siege requested
unchanged. The release uses `aeb58e22dc` with the same
tactical code and the newer trainer location trace.

1. Validate the map settings, receipts, replay and common prefix.
   Check whether the first changed command is a withdrawal. Match
   the unit, time and destination. Keep unchanged seats in overall
   estimates and count how often the rule actually applies.
2. For each affected pair, start at that gun's first changed decision.
   Check survival of that gun and the losses and combat value on both
   sides at 1, 5, 10 and 20 minutes where available. Identify kills
   by the soldiers that reached the gun and any lost pressure on
   buildings. Separate cost during the fight from later replacement.
3. At the common finish report workers, troops, citizen deaths, metal,
   deposits less stock growth, military exchange and exchange adjusted
   for income less stored wood. Score results separately at minutes
   150, 210 and 300. Average the seats on each map before reporting
   mean, median, bootstrap interval and sensitivity to either extreme.
   Keep the first engagement distinct from the subsequent campaign.

## What happened in the battles

The [battle generator](../../tools/classic_ai/battles/escort_screen.py)
preserves the order of every unit in the three recorded attack columns.
A reconstruction reuses the roster on controlled terrain. Its starting
position, health and opposing force differ from the original fight.
Every pair uses the same initial state and one change to the attacking
controller. The defending soldiers use the same hunt response. Count
a pull only with a matching successful single-unit move receipt at the
same time, by the same player, for that gun and destination.

* **Charge** uses the 35, 35 and 44 troops on 57904 P2, 57903 P1 and
  57901 P1. Each has four Catapults or Trebuchets. Try a barracks with
  zero or two towers, two starting positions, and a counterattack by
  infantry, cavalry or mixed troops.
* **Phalanx** uses 30 spears and four guns or 36 and six. Vary Bronze
  and Middle ages, starting sides and an open barracks or two towers
  with a wall. Test cavalry, cavalry with archers, and mixed opposition.
* **Approaches** uses new ground, all five selected rosters, two
  towers, both sides and three enemy compositions. A narrow line
  starts 14 tiles away against the full defense. A wide line starts
  18 tiles away and reinforcements arrive after 32 seconds.
  Distance, width and delay change together.

Each battle lasts up to 300 seconds. These are fixed situations.
The 144 pairs cover repeated rosters and positions and are not 144
independent map samples. Compare two rules to the same original on
each panel. **Move** checks the nearest escort, terrain and buildings.
**Clear** also checks the reach of mobile enemies and tries another
escort if needed. The second panel exposed a weakness in move and
was used while refining the rule. The third uses new positions.

| Panel and rule | Positions cleared | Troops lost including guns | Guns lost | Towers destroyed | Military exchange |
| --- | ---: | ---: | ---: | ---: | ---: |
| Charge, original | 29/36 | 691 | 77 | 24 | −1,720 |
| Charge, move | 31/36 | 626 | 78 | 28 | +3,760 |
| Charge, clear | 32/36 | 597 | 76 | 30 | +6,270 |
| Phalanx, original | 28/48 | 1,254 | 170 | 29 | −16,900 |
| Phalanx, move | 29/48 | 1,279 | 164 | 27 | −17,290 |
| Phalanx, clear | 27/48 | 1,280 | 169 | 28 | −17,150 |
| Approaches, original | 39/60 | 1,564 | 175 | 84 | −16,945 |
| Approaches, move | 49/60 | 1,429 | 160 | 99 | −3,090 |
| Approaches, clear | 47/60 | 1,447 | 165 | 96 | −5,850 |

On the second panel, against riders alone, clear lost 16 fewer
units and took three more towers. Against riders with archers, losses
rose by 34 and two fewer towers fell. On the third panel military
exchange with clear rose by 185 per pair on average and 60 at the
median. It improved in 32 pairs, fell in 14 and tied in 14.
[Results by fight](results/classic_pace_gun_cover_arena.csv)
include the shared starting fingerprint, first changed command time
and final replay fingerprint. Check the [paired totals](results/classic_pace_gun_cover_fights.csv)
for the contribution of individual battles.

## Matched games from Prehistoric

Replay 57901–57906, alternating seats starting with player one, through
minute 120 against the fixed opponent `e14da131e0`. Use `056916279f`
as the control for ordinary siege demand. Also test the same decisions
with a separate experimental plan for assembling four guns, comparing
against its own control `09d8769c2b`. Both comparisons use the same
six positions. The second set tests an interaction. It adds no
independent maps.

All [six pairs per rule](results/classic_pace_gun_cover_pilot.csv)
ran until the time limit. Count [successful moves](results/classic_pace_gun_cover_moves.csv)
across all six games. Match [the first move](results/classic_pace_gun_cover_first.csv)
to each control. Changes are means across all six seats including
identical games, except for the median column. Exchange is enemy
military losses less our losses, both at resource cost. Adjusted
exchange accounts for relative income after discounting stored wood.

| Demand and rule | Games changed | Moves | Citizen deaths in land combat | Troops | Resources used | Exchange | Median exchange change | Adjusted exchange |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Ordinary, move | 5 | 17 | +2.5 | +2.7 | +58 | −32 | +308 | −38 |
| Ordinary, clear | 4 | 8 | −3.2 | +15.2 | −239 | +393 | +365 | +104 |
| Four guns, move | 5 | 29 | +4.5 | −7.2 | +830 | +2,483 | +1,915 | +2,593 |
| Four guns, clear | 5 | 14 | +3.0 | −3.3 | +507 | +1,468 | +460 | +1,254 |

We chose **clear** as the default. It preserved more of the army
with fewer orders in ordinary games, where it also improved mean
and median exchange. Both alternatives took more positions in the
new battles. Move won two more of those fights and performed well
with the four-gun plan. Revisit the choice if production changes.
These six maps are too few to establish a change in win rate.

### The gun that moved

With ordinary demand and clear, all four first changed orders were
successful moves on the tick of the first withdrawal. The log
recorded eight withdrawals overall. All four guns had taken a hit
from the named attacker. Five minutes later, three of the four
guns had died, compared with four of four in the control. By minute
120 all four had died. The important difference was on 57903 P1.
The Catapult that originally died to a tower dealt 635
damage in five minutes. With the change it survived that window
and dealt 1,638. On 57904 P2 a Catapult died to a Phalanx either way
and its damage dropped from 165 to two.

Across these four guns in the [first five minutes](results/classic_pace_gun_cover_windows.csv),
damage rose from 1,058 to 1,833. Count lost hit points per confirmed
enemy damage event. A moving gun can cause many one-point hits.
There were 200 in the new games. Removing **all** one-point events
still leaves 1,633 damage compared with 1,058. Hit counts are a
poor proxy for artillery shots. In the same window the military
exchange across the whole map rose from +1,085 to +2,125. Results
at ten and twenty minutes cover only three and two games respectively.

## Replaying the comparisons

Use the checkout at `7233180f06` for the original controller and
battle tools. Export the trial file from `aeb58e22dc` for clear
or use the [movement patch](../../tools/classic_ai/battles/escort_move.patch)
from this release with `git apply --unidiff-zero` on a separate copy
of the original script for move. The first approaches run for move
failed the file integrity check after an edit to the reference checkout.
We discarded it and reran the panel in isolation. Keep the simulator,
data and reference scripts fixed for the entire run. With
`$exe` and `$data` set for the local game, run the following in
the original checkout. Use a new output directory per panel and rule.

```sh
b=tools/classic_ai/battles
git show aeb58e22dc:data/ai/classic_lua/siege.lua > "$out/trial.lua"
python3 -IB "$b/escort_screen.py" approaches "$out/approaches.json"
python3 -IB "$b/run.py" "$out/battles" --exe "$exe" --data "$data" \
  --replay "$out/approaches.json" --trial-siege "$out/trial.lua" --seconds 300 --jobs 1
python3 -IB "$b/escort_screen.py" approaches "$out/results.csv" --score "$out/battles"
```
