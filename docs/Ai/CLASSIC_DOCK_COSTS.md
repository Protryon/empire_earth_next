# How many fishing boats ever delivered?

**Two exposed coasts account for 93 of the 101 boats
lost before their first delivery with the three-minute
timer.** Revisit the [dock checks under fire](CLASSIC_COASTAL_DEFENSE.md#when-the-dock-itself-is-under-attack)
there. The [launch maneuver](CLASSIC_DOCK_TIMING.md)
gets a second boat out of the dock. The fleet can still
run into an enemy ship later.

## Reading the receipts

The original dock reports looked for a fishing unit on
the military death stream. Classic reports a boat as a
naval worker in `next.death unit=boat`. We now count
on-map losses there. We also resolve accepted training
orders through the unit class. The earlier counter
recognized only the Stone version. This matters when a
game runs past Bronze. The [reader](../../tools/classic_ai/pilots/recovery/copper_fishing.py)
uses the database for the five classes, including the
Digital boat formerly missing from the deposit check.

Across the 463 rows in twelve dock tables, 234 loss
counts and 140 paid counts changed. All other columns
matched, including fishing income through minute 60
and paid orders in the 20 minutes after a launch.
Some games appear in more than one table. The [position
reader](../../tools/classic_ai/local_bank.py) already
charged lost boats when calculating capital losses.

## Long games

Each row sums games through that comparison's shared
sample. Paid includes every accepted boat, even when
still in line at cutoff. Empty counts lost boats whose
individual IDs recorded no prior food deposit. A nearby
loss is within eight tiles and two minutes of another
loss. That count can include boats that delivered earlier.

| Maps and rule | Paid | Lost | Empty | Nearby losses | Sunk by ships | Fishing food |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Eight old stalls, original | 613 | 306 | 8 | 204 | 280 | 225,043 |
| [90 seconds](results/classic_roll_launch_90_fleet.csv) | 745 | 428 | 50 | 243 | 421 | 272,010 |
| Eight old stalls, original | 619 | 325 | 10 | 214 | 299 | 225,183 |
| [Three minutes](results/classic_roll_launch_180_fleet.csv) | 774 | 437 | 101 | 297 | 421 | 258,014 |
| Three fresh triggers, original | 272 | 183 | 29 | 112 | 177 | 82,474 |
| [90 seconds](results/classic_roll_coast_90_games_fleet.csv) | 174 | 76 | 1 | 41 | 74 | 86,233 |

Each old comparison has four rolls per map. The original's
totals differ because the shared clock depends on the
other policy. Use the original directly above each rule.
The last comparison uses the three active maps from
[128 unselected starts](CLASSIC_DOCK_FRESH.md).

On 1044 P2 the three-minute rule increased losses from
12 to 119. Every one of the 119 was sunk by a warship.
Fishing food still rose from 25,760 to 29,812. On 949 P2
losses rose from 106 to 152 and fishing from 32,940 to
35,840. Before making a single delivery the two fleets
lost 27 and 66 boats respectively, up from zero and one.
These are selected examples. The comparison does not
establish how much a particular replacement earned or
whether the game would improve if training stopped.

## Other counts

The same review found the ordinary Bowman (3018) and
the flaming Bowman (3019) share one recruitment role.
The [order reader](../../tools/classic_ai/pilots/recovery/copper_orders.py)
now adds both kinds. Rechecking the [whole panel](results/classic_roll_panel_games.csv)
changed the first ten minutes of Copper on 1235 at offset
zero, where all four policies paid for four flaming
Bowmen. All other recruitment columns stayed the same.

## Reproduction

Start with the [old launch games](CLASSIC_DOCK_TIMING.md#reproduction)
and the [new coast games](CLASSIC_DOCK_FRESH.md#reproduction)
in the same workspace. The earlier [demand study](CLASSIC_DOCK_LAUNCH.md#reproduce-the-observations)
and [panel](CLASSIC_ROLL_PANEL.md) have their own commands.
The fleet audit checks the updated payments and losses
against the per-boat history before writing a row.

```bash
for name in launch_90 launch_180 coast_90_games; do
    base=$work/shore
    if [[ $name == coast_90_games ]]; then base=$work/ocean_full; fi
    table=docs/Ai/results/classic_roll_$name
    python3 -I "$p/copper_fleet.py" "$base" "$table.csv" "$work/${name}_fleet.csv"
    cmp "$work/${name}_fleet.csv" "${table}_fleet.csv"
done
```
