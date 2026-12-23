# Who answers a call for help?

[Early interception](CLASSIC_EARLY_RESPONSE.md) helped
the town from the third playtest. On fresh maps, the side
that already had the upper hand sent fewer raids and lost
workers. Switching seats showed why we need to test both.
The weaker towns launched more raids and ended with more
soldiers under exactly the same rule.

## The same 16 maps in the other direction

Both experiments changed one player in a Classic mirror
match from Prehistoric. The other player kept the existing
logic. In the first direction, the pilot played P1 on even
seeds. In the reverse direction it played P2 on those seeds.
Seeds 977–992 supply 16 distinct starts. Changing sides
does not give 16 more independent maps.

| Total | [First controls](results/classic_pressure_firwake.csv) | First with response | [Reverse controls](results/classic_pressure_firback.csv) | Reverse with response |
|---|---:|---:|---:|---:|
| Wins / losses | 3 / 0 | 4 / 0 | 0 / 3 | 0 / 3 |
| Citizens killed in combat | 246 | 256 | 1,885 | 1,857 |
| Soldiers killed | 3,283 | 3,087 | 2,714 | 2,747 |
| Workers left | 2,799 | 2,744 | 1,293 | 1,295 |
| Soldiers left | 1,204 | 1,125 | 192 | 299 |
| Enemy soldiers left | 224 | 244 | 1,193 | 1,229 |
| Deposits | 1,823,028 | 1,789,431 | 1,248,329 | 1,240,508 |
| Military exchange | −50,740 | −38,990 | +48,790 | +40,005 |
| Raids | 215 | 167 | 31 | 56 |
| Citizens killed by raiding parties | 623 | 485 | 42 | 79 |
| Town attacks | 25 | 21 | 1 | 4 |

Across the two directions the pilot saved 18 citizens and
ended with 28 more soldiers, but left 53 fewer workers and
deposited 41,418 less. The reverse side had fewer
[raids](results/classic_pressure_firback_raid_parties.csv) and
[town attacks](results/classic_pressure_firback_returns.csv) to
give up in the first place. Three reverse trials produced
identical simulations. On 983 the defenders saved 89
citizens. On 980 they lost 97 more. Look at the
[spending records](results/classic_pressure_firback_spend.csv)
and individual games alongside the aggregate.

## Where the soldiers were going

A call required two idle soldiers somewhere in the
eligible pool. The order went to the closest reachable
soldiers, including those moving. We recorded each
[roster](results/classic_pressure_alertunits.csv) in five branches
and checked its member count, first ID, ordered selection
checksum, command, target and timestamp. All 18,142
simulation checks matched the ordinary pilot over
the same periods.

* In 17 orders, 48 of the 130 selections were idle and
  82 were moving. The same soldier can appear more than
  once. A defense task covered 114 selections. Three
  belonged to town attacks and none to dedicated raids.
* Six groups had fewer than two idle soldiers. On 981
  one idle and seven moving soldiers answered three
  raiders. On 982 the first two orders had no idle
  soldiers. The second targeted the same enemy nine
  seconds later and repeated seven of the eight IDs.
* In [37 full trials](results/classic_pressure_callspace.csv)
  there were 305 orders. Of 123 that came within 30 seconds
  of the previous order, 117 were within eight tiles of
  its target and 42 targeted the same enemy. Those 37
  include both directions above, four earlier Low starts
  and the High playtest map.

## Picking the group

The [seven Low attacks](results/classic_pressure_readyLow.csv),
[four High attacks](results/classic_pressure_readyHigh.csv) and
[five newer Low positions](results/classic_pressure_readyfir.csv)
started from verified saves. Each entry below is the
change in citizen combat deaths against the unchanged
script, so a negative number means fewer deaths.
The last two rules use the same [Low](results/classic_pressure_gateLow.csv),
[High](results/classic_pressure_gateHigh.csv) and [newer
Low](results/classic_pressure_gatefir.csv) windows.

| Additional condition | Seven Low | Four High | Five newer Low |
|---|---:|---:|---:|
| Control deaths | 235 | 204 | 32 |
| Two of the soldiers sent must be idle, `earlyready` | −23 | −16 | −5 |
| Send at most the visible enemy count, `earlyenough` | −29 | −16 | +16 |
| Only idle soldiers, at least three, `earlyreserve` | −1 | +13 | −13 |
| Eligible pool no larger than the visible band, `earlythin` | −23 | −16 | +10 |
| At least six visible enemies, `earlysevere` | +3 | −15 | +1 |

The six [full games](results/classic_pressure_readywhole.csv) with
two idle soldiers in the actual group changed two timeouts
to wins. Classic lost 20 more citizens and ended with 18
fewer workers and 47 fewer soldiers. Compared with
[the original early response](results/classic_pressure_readybase.csv)
it gained one win and saved nine citizens but ended with 82
fewer soldiers. Both [comparisons](results/classic_pressure_readywhole_spend.csv)
use [matched spending](results/classic_pressure_readybase_spend.csv).

## Limiting the trigger

These six full games tested which threats to answer.
They are a different selection from the six above.
In each, Classic kept the original group selection once
it decided to send soldiers. All reached the time limit.

| Total | Control | [No local surplus](results/classic_pressure_earlythinfull.csv) | [Six visible](results/classic_pressure_earlyseverefull.csv) |
|---|---:|---:|---:|
| Citizen combat deaths | 576 | 637 | 513 |
| Soldier deaths | 1,090 | 1,238 | 1,212 |
| Workers left | 637 | 622 | 727 |
| Soldiers left | 100 | 112 | 147 |
| Enemy soldiers left | 386 | 289 | 312 |
| Deposits | 532,656 | 505,429 | 559,683 |
| Military exchange | +12,330 | +6,315 | +5,575 |

The six-enemy threshold saved 97 citizens on 983 and
cost 40 on 980. On 949 it left 97 extra workers, more
than the net gain across all six maps. It spent more
soldiers despite ending with more. Check [payments with
the smaller pool](results/classic_pressure_earlythinfull_spend.csv)
and [payments with the larger enemy band](results/classic_pressure_earlyseverefull_spend.csv).
The concentration of the gains calls for a wider test.

## Giving the first group time

We tried longer delays on the five saved attacks where
the first rule made a second call within 30 seconds.
The first four cover 946, 968 and two attacks on High.
The fifth covers minute 45–110 on 982. Results are
changes in combat deaths relative to ordinary Classic.

| Minimum between calls | Commitment per soldier | [Four attacks](results/classic_pressure_pacedalarm.csv) | [982](results/classic_pressure_pacedfir.csv) |
|---|---|---:|---:|
| 9 seconds | 9 seconds, `earlyanchor` | −17 | +20 |
| 30 seconds | 9 seconds, `earlyspace` | +3 | +8 |
| 9 seconds | 30 seconds, `earlycover` | +20 | +8 |
| 30 seconds | 30 seconds, `earlyhold` | +20 | −2 |

The last rule took losses on 982 from two to zero. It
also cost 20 additional deaths across the other four.
A nearby second call can still matter if the first group
is too small or busy. Keep the short commitment for now.

## Reproduction

Use the [early response setup](CLASSIC_EARLY_RESPONSE.md#reproduction)
through the original full trials, including the saves,
`earlysight` checks and shell functions. Prepare the
[overlays](../../tools/classic_ai/pilots/recovery/overlays.txt)
at this revision. These trials use the same frozen scripts
as the original comparisons, before the change to garrison
crews' wood orders.

```bash
set -eo pipefail
p=tools/classic_ai/pilots/recovery
group_base 17d6711a3e
exe=$bin/ee-sim-013c27381a
mirror=$work/mirror
alert_full "$firs" "$mirror" selfplan earlyanchor firback other "" {977..992}
party_records firback "$firs/selfplan" "$mirror/earlyanchor"
python3 -I "$p/response_orders.py" --calls "$calls/earlyanchor/"{946,949,953,975,1323416794} \
    "$firs/earlyanchor/"{977..992} "$mirror/earlyanchor/"{977..992} >"$work/callspace.csv"
alert_full "$firs" "$firs" selfplan earlyready readywhole first "" 978 981 982 983 988 990
alert_full "$firs" "$firs" earlyanchor earlyready readybase first "" 978 981 982 983 988 990
for tag in earlythin earlysevere; do
    args=(--label "$tag" --module militia.lua)
    for spec in '949 2' '953 1' '980 2' '982 1' '983 1' '990 2'; do
        read -r n seat <<<"$spec"
        source_dir=$firs
        if (( n < 977 )); then source_dir=$calls; fi
        play_pressure "$work/gateTest" "$tag" "$n" "$seat" 9000
        args+=(--pair "$source_dir/selfplan/$n" "$work/gateTest/$tag/$n")
    done
    out=$work/${tag}full
    python3 -I "$p/granary_pairs.py" --balances "${args[@]}" --positions "$out.csv"
    python3 -I "$p/matched_spending.py" "${args[@]}" >"${out}_spend.csv"
done
```

Resume the earlier verified games. Keep one original
control per position for each comparison.

```bash
ready=(earlyready earlyenough earlyreserve)
gate=(earlythin earlysevere)
pace=(earlyspace earlyhold earlycover)
group_base d4b53524c7
for group in Low High; do
    specs=('947 1 72 83' '953 1 114 129' '954 2 96 108' '946 2 101 110'
           '949 2 88 99' '975 1 63 74' '968 1 108 119')
    if [[ $group == High ]]; then
        specs=('1323416794 2 41 58' '1323416794 2 62 79'
               '1323416794 2 101 118' '1323416794 2 128 148')
    fi
    for kind in ready gate; do
        tags=("${ready[@]}")
        if [[ $kind == gate ]]; then tags=("${gate[@]}"); fi
        positions=()
        for spec in "${specs[@]}"; do
            read -r n seat at end <<<"$spec"
            src=$work/alarm
            dest=$work/warn
            exe=$bin/ee-sim-855379d01a
            case $n in
                975) exe=$bin/ee-sim-ba093cef04 ;;
                968) exe=$bin/ee-sim-013c27381a; src=$work/mendpass ;;
                1323416794) exe=$bin/ee-sim-2e1a94c3c9; src=$work/coast$at; dest=$work/warn$at ;;
            esac
            for tag in "${tags[@]}"; do
                alert_branch "$src/selfplan/$n" "$dest/$tag/$n" "$tag" "$seat" "$((at*60000))" "$((end*60))"
                positions+=(--trial "$tag" "$dest/$tag/$n")
            done
        done
        alert_rows "$kind$group"
    done
done
positions=()
for spec in '946 2 101 110' '968 1 108 119' '1323416794 2 101 118' '1323416794 2 128 148'; do
    read -r n seat at end <<<"$spec"
    src=$work/alarm
    dest=$work/warn
    exe=$bin/ee-sim-855379d01a
    case $n in
        968) exe=$bin/ee-sim-013c27381a; src=$work/mendpass ;;
        1323416794) exe=$bin/ee-sim-2e1a94c3c9; src=$work/coast$at; dest=$work/warn$at ;;
    esac
    positions+=(--trial earlyanchor "$dest/earlyanchor/$n")
    for tag in "${pace[@]}"; do
        alert_branch "$src/selfplan/$n" "$dest/$tag/$n" "$tag" "$seat" "$((at*60000))" "$((end*60))"
        positions+=(--trial "$tag" "$dest/$tag/$n")
    done
done
alert_rows pacedalarm
```

For the newer positions, load the save from minute 45.
Use the same graph of matches for the trace and the pilots.

```bash
group_base 17d6711a3e
exe=$bin/ee-sim-013c27381a
selected=$work/selectfir
args=()
for spec in '978 1 136' '979 2 95' '981 2 62' '982 1 110' '983 2 80'; do
    read -r n seat end <<<"$spec"
    tags=(earlydetail "${ready[@]}" "${gate[@]}")
    if [[ $n == 982 ]]; then tags+=(earlyanchor "${pace[@]}"); fi
    for tag in "${tags[@]}"; do
        alert_branch "$firs/selfplan/$n" "$selected/$tag/$n" "$tag" "$seat" 2700000 "$((end*60))"
    done
    args+=(--pair "$firs/earlyanchor/$n" "$selected/earlydetail/$n")
done
python3 -I "$p/response_orders.py" "${args[@]}" >"$work/alertunits.csv"
for kind in ready gate; do
    tags=("${ready[@]}")
    if [[ $kind == gate ]]; then tags=("${gate[@]}"); fi
    positions=()
    for n in 982 981 978 979 983; do
        for tag in "${tags[@]}"; do positions+=(--trial "$tag" "$selected/$tag/$n"); done
    done
    alert_rows "${kind}fir"
done
positions=()
for tag in earlyanchor "${pace[@]}"; do positions+=(--trial "$tag" "$selected/$tag/982"); done
alert_rows pacedfir
for name in alertunits callspace firback{,_spend,_raid_parties,_returns} \
    {ready,gate}{Low,High,fir} paced{alarm,fir} {readywhole,readybase,earlythinfull,earlyseverefull}{,_spend}; do
    cmp "$work/$name.csv" "docs/Ai/results/classic_pressure_$name.csv"
done
```
