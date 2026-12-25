# Does the first Catapult range upgrade pay for itself?

It helps the gun shoot the assigned tower from safety. Keeping the
gun and its escort alive against soldiers remains the limiting
problem. Keep the purchase experimental while testing it with the
[escort changes](CLASSIC_ESCORT_DECISIONS.md).

## How much warning do we get?

I used the [128 games with siege purchases](CLASSIC_SIEGE_RELEASE.md)
and kept every [guard tower order](results/classic_catapult_orders.csv)
through the original game end. Repeated orders count again. Each
order follows the first named gun, the assigned tower and the
interval until the order ends. The last column includes losses to
any attacker while that order was active.

| Gun / tower range in tiles | Orders | Orders with a hit | Orders taking fire from that tower | HP lost to that tower | Gun lost |
|---|---:|---:|---:|---:|---:|
| 7 / 5 | 44 | 28 | 4 | 60 | 2 |
| 7 / 6 | 48 | 18 | 11 | 876 | 16 |
| 8 / 5 | 8 | 7 | 0 | 0 | 0 |
| 8 / 6 | 386 | 192 | 17 | 784 | 19 |

The narrowest matchup supplied 48 of 486 orders and 16 of 37
losses. That is a lead to investigate. Different ages, troops and
defenses make the rows poor estimates of an upgrade's effect.

For each game, gun and group with seven tiles of range, start the
clock at the first observed membership in that group. Use the
first tower order even if that order is later repeated. In 28 of
32 cases there was at least 61 seconds of warning. Median warning
was 128.8 seconds. The observations came from 20 party launches,
eight attack rosters and four pushes. That leaves time to research
during the approach.

## Paired test

The `catSight` trial buys the first class-wide range improvement
once the group has at least three nearby escorts. It checks actual
cost, stock and acceptance. The payment trace had to be the very
first different event, with the exact price deducted. Both games
then follow the **same Catapult ID** even if it never reaches a
tower. Its improved range when observed was 8.05 tiles.

Use every control game with a 7 / 6 order. There are 19 pairs on
ten maps, including the initial eight followed by eleven checks.
All 19 paid. Eight spent 80 wood and 80 gold, eleven spent 100 of
each. The [price traces](results/classic_catapult_prices.csv)
include the control's matching time and ID. The `purchase` field
distinguishes which side paid.

| Measure at the shared cutoff | Control | Buy range |
|---|---:|---:|
| Orders for the first selected gun against guard towers | 45 | 45 |
| Hits on the assigned tower | 98 | 147 |
| Damage to the assigned tower | 19,370 | 24,673 |
| Hits returned by that tower | 79 | 1 |
| Damage returned by that tower | 361 | 4 |
| First guns lost during such orders | 10 | 11 |
| First guns lost by cutoff | 14 | 15 |
| All guns trained | 92 | 81 |
| All guns killed by towers / soldiers | 9 / 40 | 3 / 53 |
| All completed enemy towers destroyed | 65 | 62 |
| All own deaths to enemy towers | 1,299 | 1,255 |

[Gun deaths and killers](results/classic_catapult_losses.csv)
include every lost weapon, including guns without a named order.
Across the [whole games](results/classic_catapult_games.csv)
damage to assigned towers by all ordered guns rose from 129,486 to
150,885. The army at cutoff fell by 25 in total, median −16 per
game. The military exchange measures enemy military cost lost
less our own. The delivery lead uses resources actually deposited.

| Pairs | Military exchange change | Median | Delivery lead change | Median |
|---|---:|---:|---:|---:|
| Initial 8 | +6,845 | −487.5 | +42,207 | −1,248.5 |
| Next 11 | −16,130 | −3,745 | −46,794 | −7,937 |
| All 19 | −9,285 | −1,230 | −4,587 | −2,735 |

Use this as a mechanism test. Maps recur with different draw
counts and the sample was selected for a particular control fight.
The improved range fixes return fire in that fight. It does little
to protect a gun from soldiers. A useful follow-up keeps the gun
firing during an escort withdrawal and adds the same range purchase
to that policy. The [wall exercises](CLASSIC_WALL_HELP.md) and
[retreat test](CLASSIC_STRANDED_GUNS.md) isolate other possible
causes.

## Reproduce the full games

Use the [two-seat procedure](CLASSIC_SIEGE_RELEASE.md) with
`9f9899cd14` as the script base, the same profile-guided simulator,
Classic against Classic from Prehistoric, random civilizations,
and 0, 1, 5 or 10 extra draws at Copper. Set `p` to
`tools/classic_ai/pilots/recovery`, `bank1` and `bank2` to the seat
directories and `out` to a new working directory. Keep the
`livegun` units overlay on the trial seat of both games. Apply
`$p/escort_trials/catSight.patch` with `patch -p1 -F0` at the root
of a private copy of `data/ai` and give only that seat the
additional `siege.lua`. Use 9,000 seconds and the earlier end in
each pair. Keep other scripts identical.

Rebuild the list of control orders using the published release
scores. Extract `seed,seat,offset` by column name from the `livegun` rows
in the game table for `cases.csv`. Include that header.

```bash
python3 -IB "$p/copper_range.py" "$bank1" "$bank2" \
  docs/Ai/results/classic_battery_games.csv "$out/orders.csv" --through-end --policy livegun
python3 -IB "$p/copper_counterfire.py" "$bank1" "$bank2" "$out/cases.csv" \
  "$out/games.csv" --baseline livegun --trial catSight --modules siege.lua
python3 -IB "$p/copper_range.py" "$bank1" "$bank2" "$out/games.csv" \
  "$out/prices.csv" --payments
python3 -IB "$p/copper_gun_positions.py" "$out/games.csv" "$bank1" "$bank2" "$out/losses.csv"
```
