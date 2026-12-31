# Which gun should move under tower fire?

Classic now checks the exchange between a tower and the gun it keeps
hitting. With several guns firing, keep shooting if the tower is falling
fast enough. Otherwise let just the exposed gun move. The infantry and
the rest of the guns stay on task. This is a small tactical change. The
strongest result here was learning when **not** to interrupt the attack.

## The decision

`e09c8e0a20` in `data/ai/classic_lua/siege.lua` keeps the single-gun
rule intact. For each gun in a battery, remember the gun and target HP
on the first observed hit from that armed target. Restart the measurement
after a gap over 8.5 seconds or a change of target. A gun needs repeated
hits and at most half its maximum HP before it can step back.

Compare the damage the whole force has dealt to the tower with the HP
this one gun lost in the same interval. If finishing the tower at those
rates would cost less than half the gun's remaining HP, stay. This uses
observed changes, including repairs and fire from other units. It has no
knowledge of future attacks. On a losing exchange, use the existing short
step away from the target onto reachable explored ground. Let the next
attack bring the gun back to range. A successful move has a 30-second
cooldown. The `fort.adjust` log now includes `guns` so a playtest can
distinguish a solo gun from a battery.

## Why a health threshold alone failed

We first extended the existing half-health rule to all guns. We used the
release-column games with Classic `1a739fec0e` against `b3e1a46c8b`.
Four cases ran through minute 133. We added eleven more through minute
128 where an earlier column had at least two guns fire, lost a gun and
either took tower fire or destroyed a tower. Selection used the controls
before minute 115. These were deliberately hard cases.

Four of the fifteen games changed. Over ten minutes from dispatch of the
affected formation, that first rule got eight towers instead of six.
It also lost nine guns instead of seven and 90 soldiers including guns
instead of 66. On 60713 seat 2 a gun moved away from a tower with about
three hits left. The tower fell seconds later but both guns were lost.
All 30 in the column died, up from 14. That case motivated the damage
comparison above.

We repeated all four changed games with the comparison through minute
128. The controls and the revision matched throughout on 60713 and
60714. Here is what happened to the two remaining formations in the
same ten-minute window. Left numbers are the original control.

| Game and seat | Troops / guns | Gun damage | Towers destroyed | All buildings destroyed | Gun losses | All troop losses | Enemy workers killed | Military exchange |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 60705 P1 | 34 / 2 | 9,802 → 9,642 | 2 → 2 | 5 → 3 | 1 → 1 | 2 → 2 | 4 → 5 | −250 → −250 |
| 60708 P2 | 30 / 4 | 8,011 → 9,980 | 1 → 2 | 1 → 3 | 4 → 4 | 28 → 27 | 2 → 2 | −2,590 → −1,040 |

The extra tower on 60708 came from buying time. Gun 33555810 lived
about 151 seconds longer. All four guns still died. The economy and army
results later in these games were mixed. By minute 128 the revised side
had more workers in both games but smaller armies and a worse overall
military exchange. The short tactical improvement was the reason to keep
this rule. These selected, reused cases cannot establish a win-rate gain.

## Controlled engagements

We held positions, commands to defenders, seed and orientation fixed
within each pair. The simulation ran for up to 365 seconds. The first
three rows compare the original rule with moving at half health. The
last row replays only the 19 pairs where the first rule actually moved a
gun. It compares the original control with the final damage test. Do not
add that row to the other three.

| Set | Pairs | Changed | Guns lost | Towers destroyed | Rear target killed | Net value |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Bronze range | 48 | 0 | 26 → 26 | 118 → 118 | 0 → 0 | 31,630 → 31,630 |
| Middle, two towers | 48 | 13 | 3 → 1 | 96 → 96 | 42 → 43 | 37,700 → 38,515 |
| Middle, three guarded towers | 96 | 6 | 311 → 310 | 121 → 121 | 23 → 23 | −149,520 → −149,210 |
| Revised, previously changed cases | 19 | 12 | 17 → 14 | 42 → 42 | 12 → 13 | 6,890 → 8,015 |

Only one of the three saved guns in that last row came from a defended
fight. There were eight unguarded pairs and eleven guarded pairs. The
large losses attacking three guarded towers are a separate problem.
Upgrading weapons and escorts deserves its own comparison.

## Reproduce and audit

The battle runner and control came from `9f218afc12`. Use
`tools/classic_ai/battles/run.py` with a common executable and data,
`--seconds 365` and `--trial-siege` pointing to the trial copy of
`siege.lua`. The Bronze panel uses `--suite tower-range --seeds 731
--both-seats`. For the two Middle panels generate the cases and use
`--replay` with each file. To reproduce the first rule omit the
`if count > 1` damage comparison in `pull_gun`. The final rule can be
run across every case without selecting the changed ones.

```sh
python3 tools/classic_ai/battles/tower_batteries.py mixed mixed.json
python3 tools/classic_ai/battles/tower_batteries.py guarded guarded.json
```

The generator also accepts `upgrades` for separate equipment trials.
The mixed panel uses 30 Phalanxes with two, four or six Catapults. The
guarded panel uses 35 Phalanxes and four or six Catapults against 15
defenders ordered to hold or hunt. Both vary walls, seat and direction.
The release replay of all 38 runs in the last row matched 42,990 timed
AI and game records after removing the diagnostic `fort.rotate` row and
the added `guns` field from `fort.adjust`. The starting hashes and
original control replays also matched.

* [Paired battles](results/classic_pace_exposure_battles.csv) and
  [release verification](results/classic_pace_exposure_verification.csv)
* [First differences and observation limits](results/classic_pace_exposure_checks.csv),
  [orders](results/classic_pace_exposure_moves.csv) and
  [gun histories](results/classic_pace_exposure_guns.csv)
* [Dispatch cohorts at two, five and ten minutes](results/classic_pace_exposure_columns.csv)
  and [whole towns from the first intervention](results/classic_pace_exposure_towns.csv)
