# Return fire during an assault

A defender arriving after an attack had started could shoot a whole
line of troops while they kept hitting a barracks or a drop site.
In `4bce5c817c` ordinary attackers answer armed defenders they can
hurt within weapon range, with a two-tile allowance for melee. They
prefer a favorable damage multiplier and short travel. Siege keeps
working on its objective. The rule leaves reserved units, raids and
the tower approach alone. It does not change purchasing or require
a new order from strategy.

A Furies can kill a formation as it dies. Shooters with at least
four tiles of range can intercept one up to a tile beyond range,
even if they already have a military target. The unit has to be a
candidate in the existing fight. See `attack.turn` for group, number
redirected, armed defenders and how many switched to Furies.

## How often this happened

Start with the [frontline upgrade](CLASSIC_FRONTLINE_UPGRADES.md#sixteen-fresh-maps)
and [game eight](CLASSIC_GAME_8_REMATCHES.md) panels, seeds 65301–16
and 65401–16, both challenge seats using `8b98ac7243`. Count losses
of infantry, archers, cavalry, tanks, mechs and anti-air units to an
opponent from these families or a gun. For each death find the first
hit by its final killer in the last 20 seconds. Require at least two
hits by the victim since then, all on the same other ID. Identify that
ID by a deposit, production site or building loss. Exclude recorded
guard towers, forts, anti-air emplacements, space turrets and pillboxes.

This flagged [631 deaths](results/classic_pace_target_incidents.csv)
out of 20,217 qualifying losses across [54 of 64 seats](results/classic_pace_target_risk.csv).
The trace misses buildings that never show up in those records. It also
includes some cases where the victim could not hit the attacker back.
These are indications of a possible missed opportunity. The experiment
requires the actual weapon check.

## Controlled battles

[The generator](../../tools/classic_ai/battles/relief.py) starts an
attack against a barracks. Both sides use Classic's group orders.
Reinforcements arrive after contact starts. Each pair shares a verified
initial state, defenders, arrival time and seat. Only the attacking
siege module changes. The map, spawned armies and starting research
are fixtures. Actual movement, sight, projectiles, damage and losses
come from the simulator. The tests omit production and transport.

| Panel | Pairs | Barracks taken, before → after | Attacking forces wiped out | Attacker deaths | Defender deaths | Military exchange |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Nine matchups | 54 | 19 → 43 | 42 → 12 | 773 → 382 | 179 → 451 | −67,220 → +1,420 |
| Narrower formation | 36 | 8 → 28 | 29 → 8 | 530 → 252 | 109 → 292 | −45,160 → −15 |
| Explosive mechs | 30 | 6 → 20 | 24 → 6 | 449 → 222 | 6 → 125 | −68,500 → +3,975 |
| Screening different forces | 78 | 21 → 33 | 60 → 35 | 1,362 → 1,028 | 78 → 384 | −134,820 → −3,255 |

The first two panels cover spears through mechs. In the 70 cases
without enemy helicopters the objective fell 24 times before and
70 after. The other 20 went from three to one. The unescorted
Marine and Leopard force died every time against the gunships and
the combined defense. Screening six mobile anti-air units at a
similar price killed all four helicopters in each of the two pure
gunship fights, with six friendly deaths across the pair. The same
force lost both mixed fights. A landing needs its own test.

In an island match on 48517, P2 landed eight Thor guns at 1,371 s.
Six switched to a Furies at 1,385 s. They killed it and a Leopard
but all eight died by 42 seconds after landing. The earlier group
destroyed a tank factory and a Leopard and died by 39 seconds.
The tactical opportunity is clear. Winning that beach is still open.

Use [all 396 outcomes](results/classic_pace_relief_encounters.csv)
and the [grouped counts](results/classic_pace_relief_battle_summary.csv).
Exchange is enemy military cost lost less friendly military cost lost.
A wiped force lost every attacker, even if it destroyed the objective.

## Replaying the failure in games

Pick six affected game eight seats, run the same starts with each
change on `8b98ac7243` and follow every arm through 6,480,446 ms.
These are selected 108-minute traces. Five games had a different
order under the final rule. One stayed identical. Each row includes
all six. The second column uses the narrow diagnostic above. The
next two columns count all military losses using the game evaluator.

| Rule | Flagged losses | Own military lost | Enemy military lost | Citizen losses, own / enemy | Military exchange | Workers left | Army left |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Previous | 34 | 845 | 1,142 | 110 / 335 | +11,115 | 1,092 | 362 |
| Release aim and let group pick | 12 | 894 | 1,171 | 96 / 313 | +7,495 | 1,056 | 462 |
| Pick defender within range plus two | 17 | 832 | 1,096 | 97 / 435 | +5,965 | 1,090 | 354 |
| Answer in reach | 13 | 850 | 1,199 | 114 / 412 | +16,190 | 1,064 | 396 |

Two minutes from the first changed command the last rule gained
2,725 in raw exchange and 2,780 after adjusting for income. It
saved seven citizens and left six more workers and 13 more troops.
At the shared end raw exchange was up 5,075, mean +1,015 and median
+1,135 over the five changed seats. Adjusted exchange gained 5,327.
There were 28 fewer workers, four extra citizen losses, 34 more
troops, 1,391 less metal delivered and 2,121 more resources spent.
The local combat result supports the default. These seats cannot
establish a win rate or an economic gain.

See [shared prefixes](results/classic_pace_target_proof.csv),
[orders](results/classic_pace_target_orders.csv),
[diagnostic counts](results/classic_pace_target_locked.csv),
[game totals](results/classic_pace_target_games.csv) and
[paired windows](results/classic_pace_target_effects.csv). The
300-minute row asks for the last shared observation. Shorter windows
require both sides to be observable, leaving three pairs at ten minutes.

## Reproduce

Use the battle runner at `f34defbdca` with `siege.lua` from
`4bce5c817c`. Set `sim`, `data`, `trial` and an empty disk directory
`out`. The PGO executable digest starts with `99086226702a0fc` and the
AI overlay is `af48a577dcb0c60b`.

```bash
b=tools/classic_ai/battles
python3 -IB "$b/relief.py" "$out/ages.json" --seeds 4814 --times 16 24 40
python3 -IB "$b/relief.py" "$out/narrow.json" --seeds 4821 --times 19 32 --width 7
python3 -IB "$b/relief.py" "$out/air.json" --seeds 4822 --times 24 --panel air
python3 -IB "$b/relief.py" "$out/explosives.json" --seeds 4821 --times 24 --panel explosives
for panel in ages narrow air explosives
do
  python3 -IB "$b/run.py" "$out/$panel" --replay "$out/$panel.json" \
    --exe "$sim" --data "$data" --trial-siege "$trial" --seconds 225 --jobs 1
done
```

The fresh check uses maps 65601–65616 with the same resource split
as the game eight comparisons. Run a mirror of `df04a8631a` and
both challenge seats of `4bce5c817c` per map through defeat or
300 minutes. Keep unchanged games, report the two resource levels
and check military exchange alongside worker survival and spending.

## Sixteen fresh maps

All 48 games finished without exclusions. In the two challenge
seats combined, the release won 14, lost 10 and left 8 open.
Low was 9/6/1. High was 5/4/7. At minute 210 the tally was 8/8/16.
Compared with its own mirror, 65609 P2 went from loss to victory,
65604 P1, 65610 P2 and 65615 P1 went from open to win, and 65616
P2 went from open to loss. The other 11 maps tied on outcome.
The two-sided sign test gives 0.375. This is stronger evidence
for better exchanges than for a change in win rate.

Compare with the previous version in the same seat at the last
common sample. Average both deltas per map before computing means
and medians. Signs count maps. The last row measures the advantage
over the opponent in production less growth in stockpiles, including
the opponent's change from its own reference. The adjusted exchange
uses that measure of production on each side to weight losses.

| Change per map | Mean | Median | Up / same / down |
| --- | ---: | ---: | ---: |
| Land workers | +10.62 | +4.75 | 11 / 0 / 5 |
| Army | +8.69 | +11.50 | 10 / 0 / 6 |
| Workers killed in combat | −3.31 | 0 | 7 / 2 / 7 |
| Metal delivered | +1,302 | +329 | 10 / 0 / 6 |
| Own deliveries less store growth | +1,922 | +71 | 8 / 0 / 8 |
| Military exchange | +3,792 | +1,191 | 12 / 0 / 4 |
| Adjusted exchange | +6,255 | +2,384 | 12 / 0 / 4 |
| Production advantage | +16,363 | +8,664 | 13 / 0 / 3 |

Exchange still gained 2,436 on average after omitting its best
map. Both exchange measures have a two-sided sign probability
of 0.077. These are descriptive checks across several outcomes.

The targeting diagnostic flagged 259 of 12,218 eligible deaths
before and 189 of 11,070 after, a decline from 2.12% to 1.71%.
The subset still hitting a store went from 131 to 89. Orders or
samples changed on 26 of 32 challenge seats. In 25 the first
`attack.turn` was on that exact step. On 65616 P2 the first
proposed change preceded an actual difference by 10.26 seconds.
Time the comparison from the actual change.

| Minutes since change | Seats | Exchange | Adjusted exchange with both incomes | Own worker deaths | Workers left | Army left |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 2 | 26 | −605 | −8 on 23 | +1 | −7 | +9 |
| 5 | 26 | −8,035 | −7,336 on 24 | +15 | +5 | −5 |
| 10 | 26 | +12,735 | +15,550 on 26 | +41 | −49 | +73 |
| 20 | 25 | −1,870 | +3,313 on 25 | +26 | −22 | −44 |

These are totals over the indicated seats. Short windows are
uneven. At twenty minutes raw exchange improved on 15 of 25,
with a median gain of 825 despite the negative total. Keep the
default and track the worker cost alongside battlefield results.
The [air defense experiments](CLASSIC_BEACH_SCREEN.md) show a
case where a better targeting rule cannot solve the matchup.

[Games](results/classic_pace_relief_check_games.csv),
[activation](results/classic_pace_relief_check_orders.csv),
[paired seats](results/classic_pace_relief_check_cases.csv),
[outcomes](results/classic_pace_relief_check_score.csv),
[map statistics](results/classic_pace_relief_check_measures.csv),
[shared prefixes](results/classic_pace_relief_check_prefix.csv),
[turns](results/classic_pace_relief_check_orders_turn.csv),
[first windows](results/classic_pace_relief_check_windows.csv),
[flagged losses](results/classic_pace_relief_check_incidents.csv)
and [eligible losses](results/classic_pace_relief_check_locked.csv)
