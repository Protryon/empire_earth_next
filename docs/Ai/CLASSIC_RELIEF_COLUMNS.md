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
