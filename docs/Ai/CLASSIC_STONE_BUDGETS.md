# Spending through a Stone defense

Two simple rules helped individual towns but failed on others.
We tested a four-defender limit and restrictions on spending
gold while miners were away. Keep both experimental.

## A four-unit emergency budget

The [Watchman rule](CLASSIC_STONE_RESCUES.md) can train a
guard under attack while the town saves for Copper. It can
keep doing so every time production finishes. We
[limited it to four payments](../../tools/classic_ai/pilots/recovery/roll-four.patch)
over the Stone Age. We checked every receipt against the
training order, resource balance and income at the time.
Ordinary production can continue.

* On [1135 P1](results/classic_roll_cap_1135.csv) with the
  dog handoff and on [1217 and 1219 P2](results/classic_roll_cap_repeat.csv),
  the original rule bought four, two and one guards respectively.
  The capped version reproduced every tick and event.
* On [1220 P2](results/classic_roll_cap_1220.csv), the first
  four emergency payments matched. The first difference was
  the fifth order at minute 47.4. In the next ten minutes the
  original lost 34 citizens and ended with one soldier.
  The capped versions lost 23–26 citizens and had five soldiers.
  With 28 emergency orders the town lost in Stone at 131.4.
  The limit allowed Copper at 55.7 on all four offsets.
  Only offset zero reached Bronze, at 93.4.

The losses on 1220 came at 192.3, 158.9, 152.3 and 133.7
minutes at offsets 0, 1, 5 and 10. We checked the first
10,544 ticks and all earlier gameplay events in each of
the three extensions. Capping the orders bought time. None
of these games yielded a win.

## What would change in ordinary games?

We compared the capped exception directly to the ordinary
opening on [five historical and eight screen positions](results/classic_roll_cap_ordinary.csv).
All eight inactive pairs replayed exactly. These are the five
affected starts, using zero extra draws and the original seats.
The first two columns of results cover ten minutes from the
first altered order. The last two compare the last simultaneous
sample in each pair.

| Map | Citizen deaths | Food delivered | Citizen deaths through cutoff | Soldiers alive |
| --- | ---: | ---: | ---: | ---: |
| 268 P1 | 0 → 4 | 2,310 → 2,145 | 80 → 186 | 4 → 0 |
| 284 P1 | 11 → 10 | 2,340 → 2,165 | 65 → 130 | 41 → 14 |
| 507 P2 | 9 → 1 | 1,805 → 1,535 | 131 → 91 | 1 → 20 |
| 1219 P2 | 4 → 7 | 580 → 620 | 132 → 142 | 0 → 0 |
| 1223 P2 | 19 → 5 | 2,325 → 2,145 | 149 → 21 | 11 → 92 |

The five paid defenses saved 16 citizens early. At the
matched cutoffs, the capped rule had 13 more citizen deaths,
28 fewer workers, 25,088 fewer deposits and 69 more soldiers.
The balance after unit losses fell by 22,101. On 268 both
versions lost. The normal opening lasted 190.8 minutes
after extension, compared with 147.3 for the rule. On
1223 it brought Bronze forward by 19.2 minutes. The next
test is whether an earlier response helps a town that
already has Copper.

## What happened to the gold on 264?

We tested eight variants against ordinary Classic on the
[same five historical openings](results/classic_roll_gold.csv).
Only 264 P1 changed. At minute 74.5 it was already trying
to buy Copper. It held 1,634 food, 683 gold and 873 iron.
The missing gold was 161. Recent income was 75 gold, but
the gold crew had withdrawn. The normal affordability
check released the full reserve.

| Rule | Prophets paid | Slingers paid | Spearmen paid | Gold left | First new gold deposit (min) | Citizen deaths in ten minutes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Ordinary | 3 | 2 | 7 | 23 | 76.8 | 2 |
| One order per free Temple | 1 | 16 | 7 | 3 | 76.7 | 13 |
| Defer all Temple units | 0 | 19 | 7 | 113 | 83.5 | 14 |
| Free producers only for gold | 1 | 1 | 7 | 453 | 81.1 | 9 |
| Only when threatened or below eight troops | 0 | 0 | 7 | 683 | 76.7 | 6 |
| No orders costing gold | 0 | 0 | 7 | 683 | 76.7 | 5 |
| Only soldiers in the same emergency | 0 | 0 | 7 | 683 | 76.7 | 4 |
| Brief full reserve | 0 | 0 | 0 | 683 | 76.7 | 6 |
| Same until fewer than four troops remain | 0 | 0 | 0 | 683 | 76.7 | 6 |

The payment counts and gold balance refer to that single
update. The first seven policies also paid for a raft.
The [Temple limit](../../tools/classic_ai/pilots/recovery/roll-temple.patch)
alone allowed Slingers to consume the savings. The broader
[threat exception](../../tools/classic_ai/pilots/recovery/roll-shield.patch)
lasted nine seconds before allowing a Prophet and Slinger.
Even protecting gold left seven Spearmen and a raft
drawing down food or iron.

The [grace period](../../tools/classic_ai/pilots/recovery/roll-shelter.patch)
kept the full reserve for 90 seconds after the last
qualifying check. Then just after a worker delivered
15 gold, the town spent down to eight gold in one update.
The first sample with at least one assigned gold worker
was minute 75.5 for every version. That was a poor guide
to future receipts. All nine versions lost in Stone.

One possible follow-up is to separate the cost of a fighter
available soon from that of a long queue at a recently
attacked town. Judge it first by what is training and the
worker losses around the order. These Stone tests give no
reason to increase the emergency budget across the board.

## Reproduce both comparisons

Use the [Stone opening recipe](CLASSIC_STONE_RESCUES.md)
in the same Bash session for the controls, the existing
Watchman games and `extend_games`. Keep the same script
version, ordinary civilizations and Low Continental maps.

```bash
campaign_arm temple units all mintgate roll-temple
campaign_arm worship units all mintgate roll-temple roll-worship
campaign_arm mint units all mintgate roll-temple roll-mint
campaign_arm shield units all mintgate roll-temple roll-mint roll-shield
for arm in vault levy; do
    campaign_arm "$arm" units all mintgate roll-temple roll-mint roll-shield "roll-$arm"
done
campaign_arm shelter units all roll-shelter
campaign_arm respite units all roll-shelter roll-respite
campaign_arm four units all roll-aid roll-watchman roll-four
for off in 00 01 05 10; do
    cp -R "$scripts/rngfour$off" "$scripts/rngteamfour$off"
    cp "$scripts/rngdraft$off/explore.lua" "$scripts/rngteamfour$off/"
done
history=(264 266 268 284 507)
for n in "${history[@]}"; do
    seat=1
    if ((n == 507)); then seat=2; fi
    for arm in temple worship mint shield vault levy shelter respite; do
        run_game "$work/early" "rng${arm}00" "$n" "$seat" 9000
    done
done
python3 -I "$p/copper_gold.py" "$work/early" "${history[@]}" >"$work/gold.csv"
run_game "$work/aid" rngteamfour00 1135 1 9000
for n in 1217 1219; do run_game "$work/aid" rngfour00 "$n" 2 9000; done
for off in 00 01 05 10; do run_game "$work/aid" "rngfour$off" 1220 2 9000; done
limited() { python3 -I "$p/copper_four.py" "$work/aid" --watchman "$@"; }
limited 1135 --draft >"$work/cap_1135.csv"
limited 1217 1219 >"$work/cap_repeat.csv"
limited 1220 --offsets 0 1 5 10 --plan >"$work/guard.plan"
extend_games "$work/aid_long" <"$work/guard.plan"
limited 1220 --offsets 0 1 5 10 --longer "$work/aid_long" >"$work/cap_1220.csv"
towns=("${history[@]}" {1217..1224})
for n in "${towns[@]}"; do
    case $n in
        507|1218|1219|1222|1223) seat=2 ;;
        *) seat=1 ;;
    esac
    for arm in home four; do
        run_game "$work/origin" "rng${arm}00" "$n" "$seat" 9000
    done
done
ordinary() { python3 -I "$p/copper_four.py" "$work/origin" "${towns[@]}" "$@"; }
ordinary --plan >"$work/trials.plan"
extend_games "$work/origin_long" <"$work/trials.plan"
ordinary --longer "$work/origin_long" >"$work/cap_ordinary.csv"
for table in gold cap_1135 cap_repeat cap_1220 cap_ordinary; do
    cmp "$work/$table.csv" "docs/Ai/results/classic_roll_$table.csv"
done
```
