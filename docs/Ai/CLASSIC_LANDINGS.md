# How Classic gets an army across water

[Raw crossings](results/classic_pace_island_waves.csv) · [Test harness](../../tools/classic_ai/battles/waves.py) · [Earlier transport tests](CLASSIC_COVERAGE.md)

## Large convoys

`7fa27cb504` changes `lib.navy` for groups of four or more ships.
Try to load every passenger and retry the boarding orders every twelve
seconds. The three minute cutoff and minimum of half the troops still
apply. Once all ships are within fifteen tiles of the destination and
at least half within six, begin unloading. Eight transports in formation
can spend minutes trying to squeeze into a single six-tile radius.

Both versions sailed eight ships with fifty M1A1 tanks on each of eight
maps. The maps had passed a smaller crossing test. They were separate
from the twelve convoy development maps. Times are medians over all
eight games, including aborts. Assembly means at least 25 tanks together
near the inland rally point at some time during the test.

| Defense | Alive ashore out of 400 | Lost ships out of 64 | Assembly in eight | Seconds to finish |
| --- | ---: | ---: | ---: | ---: |
| Open | 383 → 394 | 0 → 0 | 8 → 8 | 270 → 175 |
| One WWI tower | 188 → 383 | 33 → 6 | 2 → 8 | 243 → 165 |
| Two Nautilus submarines | 112 → 187 | 53 → 47 | 2 → 4 | 222 → 157 |

The tower killed 195 tanks in the earlier tests and 14 with the new
orders. The submarines still killed 212. Timing alone offers little
protection against a defended sea lane.

## How to choose a route

The [helicopter controller](../../data/ai/classic_lua/airlift.lua) handles
loading, holding, flying, unloading and returning empty. The commander
chooses when to commit or recall. These experiments drive the tactics
directly. This release enables the convoy change in regular games.
Buying a wing and choosing a route in a live game need separate tests.

Each force had 50 tanks. The alternatives were eight transports, ten
Chinooks or three transports plus six Chinooks with 21 tanks at sea
and 29 in the air. The mixed force launches both arms as they become
ready. Match spending separately before inferring what to build.

| Opponent on the beach | Sea | Air | Mixed |
| --- | ---: | ---: | ---: |
| None | 149 | 150 | 149 |
| Three F-15s | 148 | 107 | 113 |
| Three 88 mm anti-aircraft guns | 149 | 145 | 141 |
| Two Nautilus submarines | 44 | 150 | 101 |
| Two Bismarcks | 55 | 148 | 92 |

Counts are surviving tanks ashore out of 150 on three development
maps. A mixed force lost **every ship** to the submarines and also to
the battleships. Treat the two routes as separate decisions. Tank
survival alone can hide expensive losses after unloading.

### Cover against three F-15s

A second panel used twelve consecutive new seeds. Seed 3556 lacked a
suitable pair of coasts. All seven configurations played the same eleven
remaining maps. Halfway is the median seconds to assemble at least 25
tanks among games reaching that point. Aircraft lost counts Chinooks,
including after their passengers have disembarked.

| Route | Support | Landed / 550 | Aircraft lost | Assembled half | Halfway |
| --- | --- | ---: | ---: | ---: | ---: |
| Sea | None | 550 | — | 11 | 151 |
| Sea | Two cruisers | 550 | — | 11 | 129 |
| Air | None | 341 | 95 / 110 | 9 | 79 |
| Air | Two cruisers | 540 | 5 / 110 | 11 | 76 |
| Air | Carrier with five F-14s | 493 | 57 / 110 | 10 | 77 |
| Mixed | None | 415 | 62 / 66 | 11 | 113 |
| Mixed | Two cruisers | 544 | 6 / 66 | 11 | 82 |

The carrier group also lost 53 of 55 fighters. All carriers survived
the fighter tests. In the first three maps the subs and battleships
each sank all three carriers in each route. Some carriers went down
before they could finish training. Check whether cover is actually in
position, whether it can counter this threat and whether it survives.
With contested skies and a usable sea route, prefer ships. When the
air corridor is clear, use helicopters to bypass threats at sea. Use
both if both routes are usable and the extra capacity matters.

### Naval bombardment

On the three development maps against anti-aircraft guns, placing two
Bismarcks directly off the beach cut helicopter losses from eight to
zero and raised deliveries from 145 to 149. Putting them six tiles to
either side lost two helicopters. Large ships can also obstruct the
landing. Against those same guns the all-sea convoy took a median 220
seconds alone, 388 with the battleships directly ahead and 300 with
them off to the sides. Test fire support clear of the unloading lane.

## Reproduction

Use a simulator with the [transport class fields](CLASSIC_COVERAGE.md)
and a local game data directory. These tests used the PGO simulator
with SHA-256 `a4776ea57071d36cb22346717a506e3c138e73c5142ee9d8cba567fbf754bb9c`.
The fixture deploys units on a generated Small Large Islands map at
Modern, Medium, Deathmatch, fixed civilizations, 44 PT rate and normal
sight. A scout marks the destination. Carrier fighters and the defenders'
interceptors train at their real bases. Other equipment is placed by
the fixture, including ships already off the beach. Neither side pays
for sailing its escorts into position. The objective is delivery.
Capturing a town and replacing combat losses are separate outcomes.

```sh
git show 4dfeba5537:data/ai/lib/navy.lua > build/old-navy.lua
waves() {
    panel="$1"
    shift
    python3 tools/classic_ai/battles/waves.py --exe "$SIM" --data build/data-root \
        --out "build/waves/$panel" "$@"
}
waves convoys --seeds 3530 3532 3533 3534 3535 3537 3538 3541 --routes sea --prior-navy build/old-navy.lua --defenses none tower subs
waves forces --seeds 3501 3506 3516 --routes sea air mixed --defenses none fighters guns subs battleships
waves shelling --seeds 3501 3506 3516 --routes sea air mixed --defenses guns tower --cover none bombard flank
waves escorts --seeds 3501 3506 3516 --routes air mixed --defenses fighters subs battleships --cover carrier cruisers
waves air_cover --seeds 3550 3551 3552 3553 3554 3555 3556 3557 3558 3559 3560 3561 --routes air --defenses fighters --cover none cruisers carrier
waves sea_cover --seeds 3550 3551 3552 3553 3554 3555 3556 3557 3558 3559 3560 3561 --routes sea mixed --defenses fighters --cover none cruisers
```

The table joins the two cover checks and retains the nine identical
unescorted gun tests once. That leaves 251 crossings and seven skipped
cases. The clock starts when boarding is allowed, after 170 seconds
with fighters or carriers and eleven seconds otherwise. `ms` records
when both tactics stopped or hit the 470 second limit. `first` and
`last` are the first arrival and last increase in the high-water count
on the destination island. `peak` is the most simultaneously aboard.
`halfway` is the first time half the force was within nine tiles of
the rally point eleven tiles inland. Zero means the event did not occur.
Score positions again thirty seconds after completion. `landed` counts
survivors on that island, `assembled` those also near the rally point.
`lost`, `home`, `other` and `aboard` account for all remaining passengers.
`deployed` counts completed escorts, excluding the carrier itself.
