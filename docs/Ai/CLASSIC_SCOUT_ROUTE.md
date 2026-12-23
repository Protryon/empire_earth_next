# Should the dog scout close to home first?

Keep the [handoff](CLASSIC_SCOUT_HANDOFF.md) as a separate
experiment. A 24-tile search around town found the same number
of local metal sites as ordinary exploration on these ten starts.
Fewer sites got a worker. The route helped three struggling
towns, but one town that used to win now lost before Copper.

We selected the seven openings that changed in the first fresh
handoff test and three earlier trouble spots. These are
[development cases](CLASSIC_ROLL_DEVELOPMENT.md#opening-experiments-after-the-first-fresh-dog-sample).
Both policies claim the dog for scouting. The [local pilot](../../tools/classic_ai/pilots/recovery/roll-ring.patch)
sends an idle dog to unexplored land on the town's continent in
Prehistoric or Stone. It skips known threats and falls back to
ordinary exploration if it cannot find a nearby destination.

## What the dog found

The [observations and full games](results/classic_roll_scout_route.csv)
include all ten pairs. A site counts as staffed if at least
one worker was ever assigned in a survey sample through minute
45. A site seen on both sides of a pair counts once per policy.
All 20 passive surveys matched their full game's ticks and events.

| Total across ten towns | Handoff | Local route |
| --- | ---: | ---: |
| Iron sites seen before minute 30 | 51 | 45 |
| Iron sites known by 45 | 54 | 51 |
| Iron sites within 24 tiles | 25 | 25 |
| Iron sites ever staffed | 30 | 26 |
| Gold sites seen before minute 30 | 47 | 45 |
| Gold sites known by 45 | 52 | 52 |
| Gold sites within 24 tiles | 25 | 25 |
| Gold sites ever staffed | 32 | 26 |

On 1264, 1270 and 1271, the local route cut total citizen
combat deaths from 269 to 90. On 1257 and 1266 they rose from
23 to 170. On 1217, the ordinary scout found six iron sites
and the town staffed three. The local scout found four and
the town staffed one. The local player lost at minute 124.2.
The handoff player won at 235.3. Its extended run repeated
10,544 earlier ticks and 80,723 gameplay events.

## Trade-offs

At the last simultaneous sample on each map the local route
had 94 fewer citizen deaths and 249 fewer military losses,
with 131 more troops alive. It also had 128 fewer workers
and 60,878 fewer deposits, including 11,005 less iron and
16,170 less gold. Opposing towns deposited 50,131 more.
The balance after unit losses fell by 90,524 in total.

Nine handoff towns and eight local towns reached Copper.
There were two wins and one loss with the ordinary route,
one win and two losses with the local route, and seven
unresolved pairs. A fixed local route did not address the
metal problem. Keep ordinary exploration in the independent
handoff test.

## Reproduce the comparison

Use the [handoff setup](CLASSIC_SCOUT_HANDOFF.md#reproduce-the-two-comparisons)
in the same Bash session. The commands below restage the two
existing controls alongside the new route and its survey.

```bash
campaign_arm ring explore all roll-clear roll-ring roll-draft
campaign_arm track explore all roll-clear roll-ring roll-draft roll-map
maps=(1264 1270 1271 1257 1262 1265 1266 1135 1217 1219)
for n in "${maps[@]}"; do
    case $n in
        1135|1257|1264|1265) seat=1 ;;
        *) seat=2 ;;
    esac
    for arm in draft ring; do run_game "$work/ring" "rng${arm}00" "$n" "$seat" 9000; done
    for arm in trail track; do run_game "$work/ring" "rng${arm}00" "$n" "$seat" 2700; done
done
route() {
    python3 -I "$p/copper_scouts.py" "$work/ring" "${maps[@]}" \
        --trial ring --reference draft --eyes "$work/ring" "$@"
}
route --plan >"$work/route.plan"
while read -r n seat off arm; do
    run_game "$work/route_long" "rng$arm$(printf '%02d' "$off")" "$n" "$seat" 18000
done <"$work/route.plan"
route --longer "$work/route_long" >"$work/route.csv"
cmp "$work/route.csv" docs/Ai/results/classic_roll_scout_route.csv
```
