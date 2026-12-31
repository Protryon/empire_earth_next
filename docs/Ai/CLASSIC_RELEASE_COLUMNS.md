# Classic after fishing, paid advances and formed attacks

## Frozen comparison

On 31 December 2026, before the first game, freeze the policies
below. The question is whether the combined changes improve
Classic over [the defended metal release](CLASSIC_RELEASE_CLAIMS.md).
The human game on that map used an earlier build. It motivates
the tests and contributes no matches to this comparison.

| Role | Revision | Reason |
| --- | --- | --- |
| Current | `3098eb7f38` | Includes [fishing routes](CLASSIC_FISHING_TRIPS.md), [tower exits](CLASSIC_TOWER_EXITS.md), [paid advances](CLASSIC_INTERRUPTED_ADVANCE.md), [training sites](CLASSIC_TRAINER_APPROACH.md), [recruit expiry](CLASSIC_RECRUIT_EXPIRY.md), [reserve troops](CLASSIC_RESERVE_COLUMNS.md), [siege](CLASSIC_ESCORT_PURCHASES.md) and [recalls](CLASSIC_ALARM_RECALL.md) |
| Previous | `2b8e411853` | The release compared with the game-seven policy on seeds 59601–59632 |
| Fixed | `a42fb5d22b` | The same [paid baseline](CLASSIC_PAID_UPGRADES.md) used there |

Keep the paid PGO executable, data, permissions, configuration
and scoring from the release comparison. The executable SHA-256
is `aa654b35d77bbe72fb9b62eef90171a29b61251f625cd7cd2228f33f1eac9764`.
The data and language stamps are `a278a638706f95e4` and
`78dadc79d9427c8b`. All players use ordinary Classic reports
and garrison credit. They pay for upgrades. Log deposits and
spending. Start in Prehistoric with random civilizations on
61001–61032, 16 Low and 16 High. Run the previous mirror,
replace one side at a time and play both sides against the fixed
opponent. Preserve every game through victory or minute 300.

Count wins less losses on both sides of each map against the
previous policy. Report actual wins, losses and unfinished games
at 150, 210 and 300. Treat the map as one observation. Keep ties
and use zero margin for unfinished games. Show resource splits,
mean, median, map sign test, leave-one-map-out range and
descriptive map bootstrap intervals. Keep the fixed comparison
separate. Flag any invalid blocks, preserve the original records
and distinguish any corrected reruns.

At matched times check delivered metal, income net of stock
growth, banked wood, land workers, army, worker deaths and
military exchange both raw and adjusted for production. Inspect
the largest losses. Also check age arrivals, actual siege at
departure, home recalls and whether armies reached enemy
workers and buildings. These help interpret the outcome. The
predefined test of strength remains the map margin at minute 300.
