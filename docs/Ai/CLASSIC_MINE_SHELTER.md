# What happens to the rest of a crew after a shell hits a mine?

Once a ranged siege unit kills a citizen working near a known mine,
Classic can pull back the workers gathering from that deposit. It
needs at least two survivors with a clear route to the same completed
guard tower. The armed tower must be four to sixteen tiles from the
deposit and more than one tile beyond the weapon's range. Try the
nearest such tower first, breaking ties by ID. The ordinary assignment
pass can then send the survivors to new jobs.

The rule uses the existing enemy report and movement permissions.
It applies from Copper, outside Deathmatch. It excludes builders,
workers on other deposits and anyone who is garrisoned or outside
Lua control. A rejected or partial move leaves the assignment records
intact. A successful group move clears the orders only for those sent.

## Test on new maps

Freeze `70bff049b3` against `185dcd5ebe` on 62101–62124.
Use the [same three-game design](CLASSIC_HOME_QUARRY.md) from
Prehistoric with a mirror and both substitutions through minute
300. Alternate low and high starting resources. Log and verify the
first `mine.pull` order against the movement receipt in each changed
seat. The control must agree up to that order. Follow the very same
worker IDs in both games, including workers who change resources.

The primary measure is the change in enemy kills of those workers
within five minutes of the order. Exclude the initial casualty.
Use the shorter common interval if a game ends early and report it.
Score an unchanged seat as zero. Average both seats within each map
before calculating the mean, median and win, tie and loss counts.
Report the same result among complete withdrawals separately.

Track non-wood deliveries by those IDs, deliveries of the original
mineral, deaths across town, army size and military exchange at five
and ten minutes. Keep the longer economic and combat outcomes and
the full-game results separate. Saving a crew can leave a production
gap or draw the enemy toward other workers.
