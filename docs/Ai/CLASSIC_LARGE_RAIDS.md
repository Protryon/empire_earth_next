# Defending workers against six or more raiders

The [first rule](CLASSIC_EARLY_RESPONSE.md) sent soldiers
when it saw three enemies. It improved one very difficult
High game but the stronger towns became less aggressive.
[Five smaller tests](CLASSIC_RESPONSE_CREWS.md) suggested
raising the minimum to six. In the first two directions
on 16 Low maps, the new rule saved 213 citizens and 213
buildings in total. It cost 182 extra soldier deaths.
These were the same maps used to choose the rule.

## What the army sees

The `earlysevere` pilot uses the siege response check
every three seconds from Copper outside Deathmatch. A
visible siege target still takes priority. If there is
none, look for six or more visible armed enemy soldiers
within 24 tiles of town. The count covers the town, so
it can include soldiers from different groups.

Look for one of these enemies near three citizens. Leave
it alone if there are already three armed mobile friendly
soldiers within eight tiles. Otherwise send the nearest
three to eight reachable soldiers who can hurt that target,
provided there are at least two idle in the local pool.
Skip active fights, siege weapons and troops already
committed by the militia. Keep the nine-second pause and
the nine-second commitment between calls. Workers receive
no orders from this rule.

## Changing one side at a time

Each of the two directions compares one changed side
against the unchanged Classic opponent from Prehistoric
for up to 150 game minutes. P1 went first on even seeds
and P2 on odd seeds. The two directions share the same
16 controls. The first direction included most of the
stronger positions. Pairs use the last sample in common.

| Totals for seeds 977–992 | [First controls](results/classic_pressure_severefront.csv) | First with six | [Reverse controls](results/classic_pressure_severeback.csv) | Reverse with six |
|---|---:|---:|---:|---:|
| Wins / losses | 3 / 0 | 3 / 0 | 0 / 3 | 0 / 3 |
| Citizen combat deaths | 249 | 242 | 1,885 | 1,679 |
| Soldier deaths | 3,295 | 3,285 | 2,714 | 2,906 |
| Workers left | 2,795 | 2,821 | 1,293 | 1,309 |
| Soldiers left | 1,193 | 1,200 | 192 | 294 |
| Enemy soldiers left | 192 | 228 | 1,193 | 1,105 |
| Buildings lost | 231 | 235 | 1,120 | 903 |
| Farms lost | 90 | 86 | 583 | 440 |
| Granaries lost | 2 | 5 | 65 | 45 |
| Deposits | 1,831,792 | 1,838,157 | 1,248,329 | 1,213,670 |
| Enemy deposits | 1,248,329 | 1,213,846 | 1,831,792 | 1,796,723 |
| Military exchange | −48,790 | −51,205 | +48,790 | +32,810 |
| Deposits after unit losses relative to opponent | +621,398 | +667,406 | −621,398 | −637,318 |

The [same opponents](results/classic_pressure_severeback_spend.csv)
lost more income than the defenders did. Across both
directions, own deposits fell by 28,294 and opponent
deposits fell by 69,552. Charging both sides for lost
workers, military and support units at the
[recorded prices](../../tools/classic_ai/exchange.py) left
a relative gain of 30,088. Military exchange alone fell
by 18,395. These measures leave out the cost of destroyed
buildings. Check [spending](results/classic_pressure_severefront_spend.csv)
and final armies as well.

Citizen deaths within 12 tiles of town fell from 1,008 to
846. In the next twelve tiles they fell from 766 to 653.
Beyond 24 tiles they rose from 360 to 422. Two of the
weaker seats, 989 and 983, saved 147 and 97 citizens. On
981 and 980 the same rule cost 63 and 40 respectively.
There is still a real cost to pulling local guards into
a different fight.

In the first direction, [raids](results/classic_pressure_severefront_raid_parties.csv)
fell from 215 to 196 and [town attacks](results/classic_pressure_severefront_returns.csv)
rose from 25 to 32. In reverse, [raids](results/classic_pressure_severeback_raid_parties.csv)
rose from 31 to 61 and [town attacks](results/classic_pressure_severeback_returns.csv)
rose from one to three. The extra raiding in the second
direction killed 38 workers against 42 before the change.

There were [29 calls in the first direction and 162 in
reverse](results/classic_pressure_severecalls.csv). On every map
where an order was sent, the first changed simulation
check came within one second of that order. The other
eleven trials matched their controls throughout.

## Throughput

On release `013c27381a` with 16 workers the reverse set
completed in 212.23 seconds. The first direction took
217.46 seconds. Each set covered 38.04 game hours for
a combined rate of 645× and 630× real time respectively.
The machine was shared. An earlier attempt at the first
direction hit the temporary storage quota. We excluded
every game from that attempt and ran all 16 again.
Use the [controlled timing](CLASSIC_REPLAY_TIMING.md)
to compare executables.

## Sixteen new maps

Seeds 993–1008 use both seats equally and the newer
woodcutter fix. The pilot saw these maps only after
we chose the six-enemy rule. One map turned a timeout
into a defeat. **Keep this rule experimental.**

| Totals on the [new maps](results/classic_pressure_severereef.csv) | Controls | With response |
|---|---:|---:|
| Wins / losses | 1 / 2 | 1 / 3 |
| Citizen combat deaths | 1,014 | 1,070 |
| Soldier deaths | 3,293 | 3,130 |
| Workers left | 1,900 | 1,924 |
| Soldiers left | 717 | 676 |
| Enemy soldiers left | 695 | 987 |
| Buildings lost | 682 | 654 |
| Farms lost | 358 | 376 |
| Granaries lost | 34 | 39 |
| Deposits | 1,536,270 | 1,504,689 |
| Enemy deposits | 1,429,949 | 1,428,605 |
| Military exchange | −35,240 | −34,000 |
| Deposits after unit losses relative to opponent | +84,031 | +55,734 |

See [spending by game](results/classic_pressure_severereef_spend.csv).
The defenders sent [157 raids instead of 147](results/classic_pressure_severereef_raid_parties.csv).
Their raiding parties killed 416 citizens, up from 334.
[Town attacks](results/classic_pressure_severereef_returns.csv)
rose from 15 to 16. All six games without a response
matched their controls. For the other ten, simulation
checks first changed within one second of the first
[response order](results/classic_pressure_reefcalls.csv). There
were 69 such orders across these maps.

### How the town fell on 997

At 53:16 P1 sent all eight available soldiers toward ten
visible raiders. At 60 minutes P1 still had ten soldiers
against four in the control. The situation changed in
the next attack. At 72:14 Classic sent eight of eleven
to one raider, then the last three to the same target
nine seconds later. By then at least twelve raiders were
visible. At 72:54 the militia reported zero soldiers near
the fight. P1 had no soldiers at minute 75 and lost 80
citizens between minutes 75 and 80.

At the last common sample P1 had one worker instead of
144. Combat deaths rose from 34 to 262. That increase
outweighed the 172 citizens saved across the other 15
games. The simulations had diverged 19 minutes before
the second attack. To test whether the extra orders left
the town exposed, keep some troops in reserve and measure
both defense and counterattacks.

### Time and memory

Fourteen workers ran 32 games and the 16 control reloads
in 771.69 seconds, covering 99.65 game hours. That is
465× real time across the machine, including startup,
tracing and save validation. All 106,803 checks after
the saves matched. The largest job used 243.5 MiB.

## Reproduction

Start with [the shared functions](CLASSIC_EARLY_RESPONSE.md#reproduction)
including `alert_full` and `party_records`. Build the
named executables in release mode and set `bin` to their
directory. Use the same original runs for each reverse pair.

```bash
set -eo pipefail
export EE_AI_EXP=deposits,spending
firs=$work/firs
mirror=$work/mirror
reef=$work/reef
group_base 17d6711a3e
exe=$bin/ee-sim-013c27381a
alert_full "$firs" "$firs" selfplan earlysevere severefront first 2700000 {977..992}
alert_full "$firs" "$mirror" selfplan earlysevere severeback other 2700000 {977..992}
party_records severefront "$firs/selfplan" "$firs/earlysevere"
party_records severeback "$firs/selfplan" "$mirror/earlysevere"
python3 -I "$p/response_orders.py" --calls "$firs/earlysevere/"{977..992} \
    "$mirror/earlysevere/"{977..992} >"$work/severecalls.csv"

group_base 47154a0c78
exe=$bin/ee-sim-47154a0c78
for n in {993..1008}; do
    seat=$((1 + (n % 4) / 2))
    play_pressure "$reef" selfplan "$n" "$seat" 9000 2700000
    play_pressure "$reef" earlysevere "$n" "$seat" 9000
done
# Both folders exist, so alert_full will read the games already played.
alert_full "$reef" "$reef" selfplan earlysevere severereef first "" {993..1008}
party_records severereef "$reef/selfplan" "$reef/earlysevere"
python3 -I "$p/response_orders.py" --calls "$reef/earlysevere/"{993..1008} >"$work/reefcalls.csv"
for name in {severefront,severeback,severereef}{,_spend,_raid_parties,_returns} severecalls reefcalls; do
    cmp "$work/$name.csv" "docs/Ai/results/classic_pressure_$name.csv"
done
```
