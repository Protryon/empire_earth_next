# Can the raiders escape?

When a raid meets too much opposition, the party heads
home. We compared the usual route around known defenses
with short moves straight toward home, a single distant
destination, and one short move followed by normal routing.
These are raids against workers and buildings. The
[town attack commander](CLASSIC_STALLED_RETURNS.md)
has a separate rule for deciding when to withdraw.

## Replaying the same recall

We selected [four costly withdrawals](results/classic_pressure_backstart_returns.csv)
and [three more](results/classic_pressure_backagain_returns.csv).
Use the first raid in each window. Two separate attacks on
936 are included. The launch time, number sent and elapsed
time before the order to flee match across all four rules.
In each case 172 soldiers left across the seven raids.

| Return orders | Survivors when released | Soldiers lost after recall | Enemy soldiers killed after recall | Own cost | Enemy cost |
|---|---:|---:|---:|---:|---:|
| Avoid known defenses | 105 | 45 | 13 | 2,770 | 780 |
| Short moves toward home | 133 | 17 | 3 | 1,020 | 180 |
| Give the engine the destination | 135 | 15 | 0 | 900 | 0 |
| Short move, then resume routing | 135 | 15 | 2 | 900 | 120 |

The last rule bypasses waypoints until ten seconds after
the commander notices the escape. It saved 30 soldiers.
It also gave up 11 kills. The cost exchange improved by
1,210. This is the part of each attack after the recall.
The [first four windows](results/classic_pressure_backstart.csv)
and [last three](results/classic_pressure_backagain.csv) also cover
the economy, reinforcements and other fighting.

## The same six maps from Prehistoric

Only one seat changes. Both parties use Classic and the
selected seat has the full guard search. All games reached
150 minutes. The two alternatives use the short first move.
One allows it from the first raid. The other requires a raid
launched in Copper or later outside deathmatch.

| Matched totals | Existing | All raids | Copper onward |
|---|---:|---:|---:|
| Citizen combat deaths | 162 | 176 | 231 |
| Boats lost | 58 | 25 | 19 |
| Workers at end | 839 | 920 | 833 |
| Soldiers lost | 1,380 | 1,293 | 1,155 |
| Soldiers at end | 266 | 286 | 352 |
| Enemy land citizens lost | 662 | 625 | 682 |
| Enemy soldiers lost | 1,359 | 1,271 | 1,178 |
| Enemy workers at end | 696 | 718 | 755 |
| Enemy soldiers at end | 195 | 85 | 186 |
| Deposits | 745,291 | 703,011 | 723,601 |
| Enemy deposits | 607,893 | 596,152 | 613,598 |
| Military exchange | −3,430 | 4,715 | −2,730 |
| Net advantage after losses | 152,893 | 131,049 | 125,273 |

The unrestricted version [started with two maps](results/classic_pressure_fallflight.csv)
and [continued on four](results/classic_pressure_fortflight.csv).
It [spent](results/classic_pressure_fallflight_spend.csv)
[25,080 more on epochs](results/classic_pressure_fortflight_spend.csv)
and finished four advances further along. Its
[recorded raids](results/classic_pressure_fallflight_returns.csv)
[lost 36 soldiers after recall](results/classic_pressure_fortflight_returns.csv),
down from 67. Across the whole raid, deaths rose from 156
to 202. We only have membership records for raids launched
from Copper.

The Copper rule [on the first two](results/classic_pressure_fallbreak.csv)
and [the other four](results/classic_pressure_fortbreak.csv)
lost 225 fewer soldiers overall. It [spent](results/classic_pressure_fallbreak_spend.csv)
[11,973 less on soldiers](results/classic_pressure_fortbreak_spend.csv)
and finished with the same total epoch count. Its
[recorded raids](results/classic_pressure_fallbreak_returns.csv)
[killed 226 citizens](results/classic_pressure_fortbreak_returns.csv)
against 120 before, and lost 38 soldiers on the way back.
These gains are interesting even though we kept normal
routing. Fewer losses during withdrawal do not settle
whether to change the whole game.

## What went wrong on 941?

The Copper rule cost 69 extra citizen deaths. On 941 alone
they went from nine to 80. Over the other five games they
fell by two. Of the 21,690 missing deposits, 19,996 were
on 941. The [orders before each loss](results/classic_pressure_horse.csv)
point to a defense problem. The final raid by the tested
side ended before minute 59. Its first citizen combat
death came after minute 79. We cannot tell from the
death count alone how the changed raid affected the
later attacks on the base.

* Of 80 casualties, 51 were moving at the first recorded
  hit and 55 were moving at death. Four of the first 51
  were fighting at death.
* Of the 55 moving at death, 50 had no friendly soldier
  within ten tiles. The last order before contact for
  48 was a withdrawal.
* Of the 54 with a withdrawal order before contact,
  27 were hit within five seconds of the order and five
  died within eight tiles of the destination. The last
  order changed after contact for 44.
* War elephants killed 36 citizens and cataphracts 16.

## How common is this?

We checked [both seats in 32 games](results/classic_pressure_escapes.csv)
on the full guard search without any of these route changes.
The [reader](../../tools/classic_ai/pilots/recovery/withdrawal_losses.py)
links the last command before the hit to an identified
citizen. It uses `doing` for the action at the recorded hit
and `now` for the action at death.

Of 4,179 land citizen combat deaths, 1,978 were moving at the
hit and 2,959 at death. Of the latter, 2,017 had no friendly
soldier within ten tiles at death. Among the 2,022 whose
last command before contact was a withdrawal, 1,363 were
hit within five seconds of that command. Only 388 died
within eight tiles of the destination. In 1,396 cases a
later order arrived before death. That can include another
order to the same place.

Among the same 2,022 cases, 1,425 had no soldier nearby and
1,287 had an armed tower at a reported distance of eight or
less. These counts overlap. The game rounds tower distances
down. The tower's actual reach, firing state, target and
line of sight are separate questions. This table describes
casualties. The number who survived each order is needed
before comparing the safety of different destinations.

## Reproduction

Use the [town attack runner](CLASSIC_ARMY_RETURNS.md#reproduction)
through the `attack_branch` and `save_parties` functions.
These games use `postcenter` on top of `cede6555d2`. The
sources used the same builds as `engine_for`. On the two
windows for 936 the second save is slightly after the whole
minute. The full-game controls are in `saves` and `fresh`
from the guard study.

```bash
set -eo pipefail
p=tools/classic_ai/pilots/recovery
export EE_AI_EXP=deposits,spending
group_base cede6555d2
capture_attack clearback 922 4260 3906000
capture_attack clearback 930 6120 5760000
capture_attack clearback 936 5220 4740000
capture_attack clearback 941 3660 3300000
capture_attack clearback 944 3540 3120000
capture_attack raidsteps 927 8100 7740000
capture_attack raidsteps 936 5220 4680000 4953600
for out in backstart backagain; do
    if [[ $out == backstart ]]; then
        cases=('clearback 922 3906000 4260' 'clearback 936 4740000 5220'
               'clearback 941 3300000 3660' 'clearback 944 3120000 3540')
    else
        cases=('raidsteps 927 7740000 8100' 'clearback 930 5760000 6120'
               'raidsteps 936 4953600 5220')
    fi
    branches=()
    for spec in "${cases[@]}"; do
        read -r src n at seconds <<<"$spec"
        for t in raidleg raidtown raidescape; do
            attack_branch "$src" "$out" "$n" "$at" "$seconds" "$t"
            branches+=(--trial "$t" "$work/$out/$t/$n")
        done
    done
    save_parties "$out"
done
```

To compare the first withdrawal on each branch, group each
`_returns.csv` independently by `seed` and `policy`. Keep
the first row in each group. Sum `after_lost`,
`after_killed` and the two corresponding value columns.
The anchor for the comparison is `at_ms + flee_ms`.

```bash
for bank in fall fort; do
    if [[ $bank == fall ]]; then
        dir=$work/saves
        maps=(922 927)
    else
        dir=$work/fresh
        maps=(930 936 941 944)
    fi
    engine_for "${maps[0]}"
    for rule in flight break; do
        t=raidescape
        modules=(--module trial_groups.lua)
        if [[ $rule == break ]]; then t=raidcopper; modules+=(--module army.lua); fi
        out=$work/$bank$rule
        args=(--label "$t" "${modules[@]}")
        for n in "${maps[@]}"; do
            play_pressure "$dir" "$t" "$n" "$((1+n%2))" 9000
            args+=(--pair "$dir/postcenter/$n" "$dir/$t/$n")
        done
        python3 -I "$p/granary_pairs.py" --balances "${args[@]}" --positions "$out.csv"
        python3 -I "$p/matched_spending.py" "${args[@]}" >"${out}_spend.csv"
        python3 -I "$p/raid_parties.py" --returns --scores "$out.csv" \
            "$dir/postcenter" "$dir/$t" >"${out}_returns.csv"
    done
done
python3 -I "$p/withdrawal_losses.py" "$work/fresh/"{postcenter,raidcopper}/941 >"$work/horse.csv"
python3 -I tools/classic_ai/worker_orders.py "$work/fresh/raidcopper/941/game.log" \
    --player 2 --per-death --evacuations >"$work/941.json"
python3 -I "$p/withdrawal_losses_tests.py"
```

For the 32 ordinary games both players use the Classic
scripts at `855379d01a`. The first 16 are the `live`
controls from the same town attack study. Run the next 16
with the `ba093cef04` release.

```bash
group_base 855379d01a
exe=$bin/ee-sim-ba093cef04
for n in {961..976}; do
    play_pressure "$work/pines" selfplan "$n" 1 9000 2700000
done
python3 -I "$p/withdrawal_losses.py" "$work/live/selfplan/"{945..960} \
    "$work/pines/selfplan/"{961..976} >"$work/escapes.csv"
```
