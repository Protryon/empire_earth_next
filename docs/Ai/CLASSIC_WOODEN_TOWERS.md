# A wooden tower while waiting for stone

Keep the [normal tower range purchase](CLASSIC_TOWER_RANGE.md).
Classic can pay for a wooden guard tower during a stone shortage,
and some of those towers fired hundreds of times. The proposed
substitution protected too few crews in the new games to enable
it generally. These are test overlays only.

## Which requests could change

Between Copper and Middle outside Deathmatch, a regular tower
can have a specific resource crew to guard. If the tower is
available but lacks stone, the trial allows a wooden tower at
that same working site. It requires at least three assigned
workers, a clear site, a builder, the normal affordability
check, fewer than three wooden towers and none unfinished.
A rejected build keeps the request. An accepted order clears
the original charge against resource needs. A wooden tower
only counts toward spacing within five tiles.

The [observer](../../tools/classic_ai/pilots/recovery/stakewatch.patch)
samples requests on the construction pass about every 15 seconds.
Repeated checks can be the same order. The first trial waits 30
seconds after a qualifying check and retries at intervals of at
least 15 seconds. It requires 675 wood, leaving 500 at the normal
price. A second trial requires 1,175 wood and waits if two more
periods like the last 60 AI steps could cover the stone cost.

The [reader](../../tools/classic_ai/pilots/recovery/wooden_towers.py)
requires a matching crew, site and successful build of class 786.
We count enemy hits by the resulting unit ID. A hit can do little
damage. We also counted citizen combat deaths within eight tiles
of the first site in the ten minutes after the first order, using
the same position and time in the control. The original control
had no observer. Observer traces had to match it.

## Selected games from minute 60

Changes are relative to the same seed, seat and opponent. Positive
death counts mean more losses. The two versions in the first two
rows overlap. The third and fourth rows show the more conservative
rule on additional saves.

| Trial | Games | Ordered | Firing | Hits | Citizen deaths | Soldiers lost | Workers | Army | Deposits | Military exchange |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| [675 wood](results/classic_pressure_stakecrew.csv) | 4 | 2 | 2 | 300 | +41 | −18 | −48 | −46 | −10,914 | +545 |
| [1,175 and stone check](results/classic_pressure_stakerich.csv) | 2 | 2 | 2 | 230 | −30 | +16 | −8 | −29 | −835 | −230 |
| [1084, 1087, 1078](results/classic_pressure_bladefence.csv) | 3 | 4 | 3 | 74 | −89 | +38 | +73 | +14 | +14,910 | −6,825 |
| [1094, 1102, 1100](results/classic_pressure_seenfence.csv) | 3 | 1 | 1 | 2 | −35 | −24 | +34 | +48 | +4,781 | +1,930 |
| [Extra range on four sites with orders](results/classic_pressure_stakefar.csv) | 4 | 8 | 7 | 416 | +2 | +12 | −29 | −28 | +12,949 | −10,780 |

* On 1104 the [first order](results/classic_pressure_stakefirst.csv) at
  61:18 covered five workers. The tower hit 80 different enemies
  211 times, and the player lost 59 fewer citizens overall.
* On 1093 the first rule built at 72:39. The town still paid for
  Bronze at the same 4,437,908 ms as before. Most of the 100 extra
  citizen deaths came much later. The [stricter check](results/classic_pressure_richfirst.csv)
  delayed construction to 74:57, after payment. This town lost 29
  more citizens than the original and still finished one age behind.
* On 1087 the [three orders](results/classic_pressure_bladeposts.csv)
  included a second tower for the same patch. The town lost 11
  citizens instead of 45 in ten minutes but lost four near the
  site instead of two. On 1100 the [one tower](results/classic_pressure_seenposts.csv)
  first hit an enemy more than 33 minutes after the order.

Both 1093 and 1104 had already bought regular tower range.
The new wooden towers still reported a range of 500 and one
available level for 175 wood. A [separate purchase](results/classic_pressure_farfirst.csv)
left 1,000 wood. These four replays overlap earlier rows. They
include two more towers built on 1093 after the games diverged.

## Prehistoric starts

The [16-game comparison](results/classic_pressure_stockade.csv) on
1105–1120 checked the actual wood price plus 1,000 instead of
assuming the price was always 175. Four games changed. Every
first changed tick followed the first wooden tower order within one
second. The other 12 produced identical ticks. We tried the
[range upgrade](results/classic_pressure_stockreach.csv) on the four
affected maps. The two rows below use the original version without
wooden towers as the reference. See spending
[without](results/classic_pressure_stockade_spend.csv) and
[with](results/classic_pressure_stockreach_spend.csv) the extra range.

| Rule | Firing / ordered | Hits | Citizen deaths | Soldiers lost | Workers | Army | Deposits | Enemy deposits | Military exchange |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| [Wood only](results/classic_pressure_stockfirst.csv) | 3 / 7 | 103 | +45 | +12 | −58 | −18 | −23,668 | −17,923 | −16,495 |
| [Wood and range](results/classic_pressure_reachfirst.csv) | 4 / 7 | 96 | +26 | −31 | −19 | +55 | +15,787 | +2,486 | −13,095 |

Both versions in the full comparison won two games and reached
the 150-minute cutoff in the rest. On 1105 all three new towers
went unused. Within ten minutes of the first orders no citizens
died near the sites in either policy or their controls. The extra
range changed the outcome on 1108 from 19,165 fewer deposits to
20,114 more. Even with range, 1109 lost 42 extra citizens.
This gives us little evidence that spending surplus wood wherever
a crew happens to be working prevents losses. A better signal to
test is a previous raid at that particular site.

## Reproduction

Use [branch60 and blades](CLASSIC_TOWER_ASSAULTS.md#reproduction),
[canopy](CLASSIC_TOWER_CREWS.md#reproduction),
[shade](CLASSIC_BACKUP_DEFENDERS.md#reproduction),
[field_score](CLASSIC_FIELD_SAFETY.md#reproduction) and
[sea_score](CLASSIC_FISHING_SEAS.md#reproduction).
Prepare the overlays from this revision.

```bash
set -eo pipefail
p=tools/classic_ai/pilots/recovery
export EE_AI_EXP=deposits,spending
exe=$bin/ee-sim-21cd0102dd
group_base e3ad66656c
branch60 "$work/canopy" palisade 'stakewatch stakecrew' '1104 1 130' '1096 1 132' '1093 1 136' '1101 1 138'
branch60 "$work/canopy" palisade 'stakerich stakefar' '1104 1 130' '1093 1 136'
branch60 "$work/canopy" palisade stakequote '1104 1 68' '1093 1 82'
branch60 "$work/canopy" palisade 'stakewatch stakecrew stakerich' '1094 1 140' '1102 1 142' '1100 2 145'
group_base 258c8fd9c8
branch60 "$work/blades" palisade 'stakewatch stakecrew stakerich' '1084 1 140' '1087 1 143' '1078 2 145'
branch60 "$work/blades" palisade stakefar '1084 1 140' '1087 1 143'
set -e
for n in 1104 1093;do
    d="$work/palisade"
    test -s "$d/stakequote/$n/ticks"
    cmp -n "$(wc -c <"$d/stakequote/$n/ticks")" "$d/stakequote/$n/ticks" "$d/stakerich/$n/ticks"
    grep -m1 'tower.price .*range=500 level=1 max=1 wood=175 stone=0' "$d/stakequote/$n/game.log"
done
field_score stakecrew palisade stakecrew 1104 1096 1093 1101
field_score stakerich palisade stakerich 1104 1093
field_score bladefence palisade 'stakecrew stakerich' 1084 1087 1078
field_score seenfence palisade 'stakecrew stakerich' 1094 1102 1100
field_score stakefar palisade stakefar 1104 1093 1084 1087
wood_sites() {
    local label=$1 tags=$2 tag n
    local -a args=()
    shift 2
    for n in "$@"; do
        args+=(--group "$work/palisade/stakewatch/$n")
        for tag in $tags; do args+=("$work/palisade/$tag/$n"); done
    done
    python3 -I "$p/wooden_towers.py" "${args[@]}" >"$work/$label.csv"
}
wood_sites stakefirst stakecrew 1104 1096 1093 1101
wood_sites richfirst stakerich 1104 1093
wood_sites bladeposts 'stakecrew stakerich' 1084 1087 1078
wood_sites seenposts 'stakecrew stakerich' 1094 1102 1100
wood_sites farfirst stakefar 1104 1093 1084 1087
group_base 53d0f81f6d
shade=$work/shade
wood_games() {
    local tag=$1 label=$2 n
    shift 2
    for n in "$@"; do play_pressure "$shade" "$tag" "$n" "$((1+(n%4)/2))" 9000; done
    sea_score "$tag" "$tag" "$shade/selfplan" "$shade/$tag" build "" "$@"
    python3 -I "$p/wooden_towers.py" --direct "$work/$tag.csv" "$shade/selfplan" "$shade/$tag" >"$work/$label.csv"
}
wood_games stockade stockfirst {1105..1120}
wood_games stockreach reachfirst 1105 1108 1109 1116
for name in stakecrew stakefirst stakerich richfirst bladefence bladeposts seenfence seenposts stakefar farfirst \
        stockade{,_spend} stockfirst stockreach{,_spend} reachfirst; do
    cmp "$work/$name.csv" "docs/Ai/results/classic_pressure_$name.csv"
done
python3 -I "$p/wooden_towers_tests.py"
```
