# Should only unassigned soldiers close on a target?

Keep the broad Orders change as a pilot. Its first moves improve,
but the benefit fades. Across two full seats per map the change
also weakens military pressure in later fights. Test the movement
of infantry waiting for siege separately.

## First minute

[Orders](CLASSIC_SIEGE_RETURNS.md#orders-during-a-sortie) lets a
group send its unassigned members forward while the others keep
their individual attacks. A soldier under separate orders also
keeps them in ship avoidance. These rules affect groups before
Copper and apply well beyond the siege escort.

In the [paired games](results/classic_order_games.csv) the original
Classic issued an attack and then a move with matching player, time,
first unit, count and selection hash 79 times. The repeated selections
contained 481 members, counting repeats. Orders took both counts to
zero. Overlaps between different selections can still occur.

The first different command was a move in 29 games. Three had
identical orders. In 22 of those 29 moves the log shows an attack
by the named first unit followed by a move at the same time. Both
versions picked the same target in all 22. Follow just those 22
soldiers for the next 60 seconds from that first difference.

| Named soldiers | Original | Orders |
|---|---:|---:|
| Damage to named target | 54 | 65 |
| Damage to all enemies | 579 | 730 |
| Damage taken | 436 | 340 |
| Deaths | 5 | 4 |

The log only identifies the first member of each selection. This
comparison keeps the same soldiers on both sides of the decision.
A later difference can involve different troops.

## The rest of the game

The [combat windows](results/classic_order_windows.csv) include all
29 changed pairs. Military exchange means enemy replacement cost
lost minus own replacement cost lost. The change across all games
is −620 after one minute, −1,280 after two, +1,785 after five,
+1,220 after ten and +1,875 after twenty. Two pairs end before
twenty minutes elapsed. Each window uses both sides' shared time.

At the last common half-minute sample within 150 minutes, the
military advantage has reversed. Orders lost 58 fewer land troops
but killed 301 fewer. Worker replacement cost lost fell by 4,750
at home and 15,000 for the opponent. Own deliveries rose by 47,200
while enemy deliveries fell by 23,104.

| Change per game | Mean | Median map | Omit any one map | Maps up / down |
|---|---:|---:|---:|---:|
| Military exchange | −461 | −1,040 | −846 to −276 | 5 / 11 |
| Army | −5.28 | −2 | −7.43 to −1.77 | 7 / 9 |
| Workers | +2.59 | +4 | −2.73 to +6.50 | 8 / 6 |
| Delivery lead after losses | +1,319 | +3,219 | −830 to +4,873 | 9 / 7 |

[Map effects](results/classic_order_effects.csv) give each map one
vote after averaging both seats. The economic result is encouraging.
The military regression survives the removal of any one map.

At 150 minutes the win, loss and unresolved counts were 5/5/22 for
the original and 4/3/25 for Orders. The [47 continuations](results/classic_order_finishes.csv)
matched 495,568 simulation checks and 3,539,012 earlier log events.
At 300 minutes the results were 10/10/12 and 11/13/8. Four
unresolved games became wins, two became losses, two wins remained
unresolved and one win became a loss. This small outcome sample
does not settle the value of the rule on its own.

## How to reproduce

Use the [same two banks and executable](CLASSIC_SIEGE_RELEASE.md#how-to-verify-the-comparison)
as the purchase study. Start from `9f9899cd14` with unchanged
Classic in both seats, the `home` control. For `keepaim` apply
`roll-member-orders.patch` to a fresh candidate's `lib/groups.lua`.
Use 1841 through 1856, both candidate seats, zero extra draws, random
civilizations, a Prehistoric start and 9,000 game seconds. Run each
unfinished game to 18,000 seconds in a corresponding longer bank.
Use the same script overlay, seat, executable and options. The
scorer checks the earlier trace and events again before using the
later result. Unresolved games count separately.

The optional Lua checks apply to the historical experiment tree.
Set `LUA` to the path to a Lua 5.4 interpreter or the local
Lua test runner.

```bash
p=tools/classic_ai/pilots/recovery
mkdir -p "$job/tree"
git archive 9f9899cd14 data/ai tools/classic_ai/siege_tests.lua | tar -xf - -C "$job/tree"
patch -F0 -d "$job/tree/data/ai" -p1 < "$p/roll-member-orders.patch"
patch -F0 -d "$job/tree" -p1 < "$p/roll-member-checks.patch"
(cd "$job/tree" && "$LUA" tools/classic_ai/siege_tests.lua)
{
    echo seed,seat,offset
    for n in {1841..1856}; do
        for s in 1 2; do echo "$n,$s,0"; done
    done
} > "$job/starts.csv"
python3 -I "$p/copper_counterfire.py" "$bank1" "$bank2" "$job/starts.csv" "$job/orders.csv" \
    --baseline home --trial keepaim --modules lib/groups.lua --from-start \
    --effects "$job/effects.csv" --longer "$long1" "$long2" --all-caps
for seat in 1 2; do
    awk -F, -v s="$seat" 'NR==1 || $2==s' "$job/orders.csv" > "$job/orders-$seat.csv"
    root=$bank1
    if [[ $seat == 2 ]]; then root=$bank2; fi
    python3 -I "$p/copper_after.py" "$root" "$job/orders-$seat.csv" keepaim \
        --reference home --minutes 1 2 5 10 20 > "$job/window-$seat.csv"
done
```
