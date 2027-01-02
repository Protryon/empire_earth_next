# Keeping a landing force alive

The [worker and ferry release](CLASSIC_ISLAND_JOBS.md) changed who
reached each beach. Many of those groups still died in the first
five minutes. We tested one particularly costly trip in a full game,
then repeated the fight separately to compare loads and fire support.

## A real trip

On 67022, Carthage played the same policy (`82ca71afd1`) in the
first seat against Ancient Greece in the second. The baseline here
includes the Bronze hiring limit without the later ferry fixes.
Each replay starts in Prehistory on Small Islands with high resources
and runs for 205 game minutes. Only the second seat changes.

| Second seat | Landings | Ashore with five minutes available | Still in play after five minutes | Buildings lost to these troops | Worker combat deaths, full game |
| --- | ---: | ---: | ---: | ---: | ---: |
| Hiring alone | 10 | 97 | 0 | 1 | 68 |
| Wait for a larger first wave | 8 | 86 | 1 | 1 | 71 |
| Divert patrol ships | 8 | 74 | 0 | 1 | 77 |
| Prepare transport capacity and siege | 4 | 34 | 0 | 0 | 30 |
| All three experiments | 3 | 23 | 0 | 0 | 43 |
| Released hiring and ferry rules | 3 | 48 | 10 | 3 | 5 |
| Prepare siege and require an escort | 2 | 30 | 14 | 5 | 4 |

These are main army landings. Small independent raids are separate.
In the first row a further 18 passengers landed too late for five
minutes of follow-up. In the siege replay, army 13 landed seven
phalanxes and two catapults. Horsemen killed both guns within 25
seconds. Army 25 landed just the two catapults. Both died again.

In the final replay the second landing had sixteen soldiers and two
catapults. Both guns survived the first five minutes. That group
destroyed five buildings. Five other attempts ended waiting for an
escort. Four of those were later than the successful landing. The
town finished one epoch behind the version that prepared siege
without waiting. These runs help explain a failure on one start.
They cannot tell us which policy wins more games.

See [the seven replays](results/classic_pace_beachhead_replays.csv),
[first command differences](results/classic_pace_beachhead_prefix.csv)
and [landing rosters](results/classic_pace_beachhead_landings.csv).
The rows use the table order. In the replay file `citizens` counts
combat deaths and `raided` counts troops delivered by sea raids.

## Repeat the battle

The [fixture](../../tools/classic_ai/battles/beachhead.lua) uses
the simulator, real Large Islands terrain, normal vision, the
transport manifest and the ordinary group and siege controllers.
It stages both armies, a dock and a scout. The supporting ships use
a simple order to move toward the landing and shoot armed enemies
in reach. The transport plan uses a specified beach. The experiment
bypasses strategic beach selection, production, repairs and further
reinforcements. It measures the fight conditional on reaching this
objective.

A clear requires the tower and every guard to be down with at least
one member of the arriving land force alive five minutes after final
unload. We count all attempts in the denominator. The four unloading
timeouts among 341 distinct cases have no five-minute score.
The casualty ledger starts before the first ship unloads. It counts
all deaths of the assigned classes on both sides through follow-up,
including warships and transports. Field exchange is enemy military
cost lost less our own. We score the tower separately. Listed force
cost includes reusable ships. The scenarios do not debit a treasury.

An exit is the first observation of a passenger on the destination
island during unloading. The assault group gets the survivors still
there after the last unload. The two observations can differ. Across
eight cases, 31 passengers were outside the final survivor count
without a corresponding death. Keep those separate from casualties.

## Results

Against eight horsemen, two catapults alone died on all three pilot
maps with the tower still at full health. Adding eight bowmen to
the defense gave 12 trials per escort across four loads. Eight
cleared without support, eleven with two heavy ships, eleven with
two frigates and nine with two galleys.

Eight more maps gave this result. Each entry counts clears out of
eight. The tower stood six tiles inland with the same mixed guard.

| Phalanxes + catapults | Transports | Alone | Two heavy ships | Two frigates |
| --- | ---: | ---: | ---: | ---: |
| 0 + 2 | 1 | 0 | 0 | 0 |
| 7 + 2 | 1 | 0 | 5 | 3 |
| 24 + 0 | 2 | 8 | 8 | 8 |
| 20 + 2 | 2 | 8 | 8 | 7 |
| 16 + 4 | 2 | 8 | 8 | 6 |
| 30 + 4 | 4 | 8 | 8 | 8 |

On the same eight maps we moved the tower to five tiles inland and
increased the defense to fourteen horsemen and twelve bowmen.
This is a harder situation with two changes to the defense.

| Load | Support | Cost | Clears | Total field exchange | Median exchange gain over same load alone |
| --- | --- | ---: | ---: | ---: | ---: |
| 20 + 2 | None | 2,300 | 0 | −1,250 | 0 |
| 20 + 2 | Two frigates | 2,800 | 8 | +15,360 | +2,120 |
| 20 + 2 | Two heavy ships | 3,300 | 7 | +17,090 | +2,175 |
| 20 + 2 | Four frigates | 3,300 | 8 | +16,920 | +2,320 |
| 16 + 4 | None | 2,660 | 0 | −7,290 | 0 |
| 16 + 4 | Two heavy ships | 3,660 | 8 | +15,780 | +3,200 |
| 32 + 2 | None | 3,270 | 8 | +12,900 | 0 |
| 30 + 4 | None | 4,000 | 8 | +11,460 | 0 |

For roughly 3,300 resources, both a third transport full of guards
and a naval escort were viable. For a smaller existing force,
available frigates made a large difference. A large column needs
less help. This gives strategy a reason to look at soldiers,
available lift and nearby ships together. There is no general
winner among ship classes here.

The [case file](results/classic_pace_beachhead_sorties.csv)
includes all 341 encounters. The [summary](results/classic_pace_beachhead_arms.csv)
pairs exchange with the same map and load without support, among
completed encounters. Comparisons of means, medians and signs use
one difference per map. The 32 overlaps between the last two runs
matched on every field and appear once.

## Reproduce

Point `DATA` at a staged game data tree and `SIM` at the native
`ee-sim` executable. Run from the repository root with fresh output
directories. Keep the traces for the individual boarding times.

```sh
battle() {
    python3 -IB tools/classic_ai/battles/beachhead.py --data "$DATA" --exe "$SIM" "$@"
}
battle --out riders --seeds 3530 3532 3533 --horses 8 --armies guns small line pair battery column large
battle --out mixed --seeds 3530 3532 3533 --horses 8 --bows 8 --armies small pair battery column --ships none heavy frigate galley
set -- 3534 3535 3537 3538 3541 3501 3506 3516
battle --out additional --seeds "$@" --horses 8 --bows 8 --armies guns small line pair battery column --ships none heavy frigate
battle --out dense --seeds "$@" --horses 14 --bows 12 --depth 5 --armies line pair battery column --ships none heavy
battle --out parity --seeds "$@" --horses 14 --bows 12 --depth 5 --armies pair battery vanguard --ships none heavy frigate squadron
```
