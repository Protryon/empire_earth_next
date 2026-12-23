# Should Classic guards follow enemies into tower range?

Keep the [full post](CLASSIC_GUARD_RANGE.md) rule. A limit
on pursuits under enemy fire saved troops in one costly
battle but left more enemy citizens alive and cost more of
our own across six games.

## Which pursuits to stop

The [first trial](../../tools/classic_ai/pilots/recovery/posttower.patch)
ignores targets beyond the town radius if an armed building
covers the target tile. The [second](../../tools/classic_ai/pilots/recovery/postgate.patch)
moves that boundary to 16 tiles. The [third](../../tools/classic_ai/pilots/recovery/postlure.patch)
uses 16 and keeps fighting if the center of the group is
already in range of a defence. These limits apply to
land armies or reserve groups defending a post inside the
town. They use buildings remembered within 45 tiles of home,
the class's range plus one tile, and the existing filter
for walls and anti-air defences. This estimate can miss
range upgrades. A guard cancels its own matching attack
order when a target drops out. Soldiers committed to
other tasks keep their orders.

In [three games](results/classic_pressure_postshield.csv) from
minute 45 through minute 115 the last rule looked best.
Use `postcenter` for the comparison. The rows labelled
`control` predate the full post change. The `postcenter`
replays agreed with uninterrupted play at all 4,920 checks
in each game. See the [raid parties](results/classic_pressure_postshield_raid_parties.csv).

| Policy | Citizen combat deaths | Soldiers lost | Workers | Army | Deposits | Military exchange |
|---|---:|---:|---:|---:|---:|---:|
| Full post | 36 | 365 | 469 | 189 | 192,156 | −1,455 |
| Town boundary | 32 | 368 | 473 | 172 | 192,584 | −2,495 |
| 16 tiles | 42 | 377 | 482 | 182 | 191,714 | −745 |
| 16 tiles unless already exposed | 26 | 347 | 484 | 198 | 192,368 | +575 |

## From Prehistoric through minute 150

The [longer games](results/classic_pressure_lurelong.csv) compare
the last rule against the full post. Two seeds overlap the
short trials. All twelve games reached the cap. These
were selected positions, including the costly fight on 932.
See [spending](results/classic_pressure_lurelong_spend.csv) and
[raid parties](results/classic_pressure_lurelong_raid_parties.csv).

| Six starts | Full post | Stop short of cover |
|---|---:|---:|
| Citizen combat deaths | 213 | 246 |
| Soldiers lost | 1,236 | 1,237 |
| Workers remaining | 819 | 803 |
| Soldiers remaining | 337 | 376 |
| Opponent land citizens lost | 635 | 578 |
| Opponent soldiers lost | 1,146 | 1,175 |
| Deposits | 630,435 | 628,496 |
| Military exchange | −12,175 | −4,995 |
| Lead in deposits after unit losses | +7,641 | −2,884 |

On 932 the limit saved 44 soldiers but cost five extra
citizens in combat and left 24 fewer workers at the end.
On 938 it added 52 soldiers to the final army while 25
more citizens died. This restriction also affects which
units subsequently leave on an attack. The next question
is how much of the cost of those attacks comes after the
order to retreat.

## Reproduction

Use the [guard comparison setup](CLASSIC_GUARD_RANGE.md#reproduction)
in a fresh directory. Set `exe` to the release simulator
from `6b139ebb8a`. Keep the frozen runner, pilots, helper
functions and `EE_AI_EXP=deposits,spending`. The three
short windows reuse the same minute 45 saves as the longer
comparison. Output names omit `classic_pressure_`.

```bash
set -eo pipefail
p=tools/classic_ai/pilots/recovery
group_base cede6555d2
games=()
opts=(--label postlure --module trial_groups.lua)
for n in 932 933 934 935 936 938; do
    play_pressure "$work/saves" selfplan "$n" 1 9000 2700000
    for tag in postcenter postlure; do
        play_pressure "$work/saves" "$tag" "$n" "$((1+n%2))" 9000
    done
    opts+=(--pair "$work/saves/postcenter/$n" "$work/saves/postlure/$n")
done
out=$work/lurelong
python3 -I "$p/granary_pairs.py" --balances "${opts[@]}" --positions "$out.csv"
python3 -I "$p/matched_spending.py" "${opts[@]}" >"${out}_spend.csv"
python3 -I "$p/raid_parties.py" --scores "$out.csv" \
    "$work/saves/postcenter" "$work/saves/postlure" >"${out}_raid_parties.csv"
play_pressure "$work/saves" selfplan 930 1 9000 2700000
play_pressure "$work/saves" postcenter 930 1 9000
for n in 930 932 936; do
    play_window postshield "$n" 1 45 115 postcenter posttower postgate postlure
done
guard_windows postshield
```
