# Classic tower and land raid screen

This screen found three defects in the original AI. Miners kept crossing
tower fire, raids stopped while retreating and the target filter let
protected workers through. The [follow-up](CLASSIC_RAID_FIXES.md) tests
the fixes and a military response to a blocked mine. The four experiments
below are separate. One of 24 candidate games ended in a win. The rest
reached the 90-minute cap.

## What happened

| Trial | Direct observation | Raid worker kills, control → trial | Balance change | Without best seed |
| --- | --- | ---: | ---: | ---: |
| Worksite towers | 3 of 21 new worksite towers dealt damage | 149 → 45 | −2,126 | −5,303 |
| Avoid defended targets | Land soldiers killed by towers fell from 83 to 43 | 140 → 36 | −7,987 | −9,960 |
| Melee first | Rear unit closest at 9/13 → 4/9 mixed contacts | 149 → 72 | +10,407 | −1,859 |
| Finish escaping | Tower casualties within 30 s of fleeing fell from 21 to 7 | 149 → 82 | +11,223 | +3,121 |

The [summary](results/classic_raid_screen.csv) and [individual positions](results/classic_raid_screen.positions.csv)
compare a single changed seat with the same seat in the verified control.
Balance is income less list-price unit losses relative to the opponent.
The table sums both seats for each of three seeds. The last column drops
the largest seed contribution. Each pair uses the earlier game end for
combat, income and losses. The avoidance win shortened its comparison.
End-of-game fields beginning with `end_` retain each game's actual end.

| Balance change over both seats | Seed 22 | Seed 29 | Seed 30 |
| --- | ---: | ---: | ---: |
| Worksite towers | −2,645 | −2,658 | +3,177 |
| Avoid defended targets | −3,579 | −6,381 | +1,973 |
| Melee first | +7,224 | −9,083 | +12,266 |
| Finish escaping | +8,102 | −3,744 | +6,865 |

### A gold assignment that repeatedly exposed workers

In the unchanged seed 30 game, P2 accounted for 97 of 101 citizens killed
by towers across the six control positions. Of those 97, 87 died within
six tiles of (45,42) and 76 were assigned to gold at first hit.

The gold replay linked 73 of those 76 victims to an accepted gather order
after the checkpoint. All 73 last received orders for mine 184 at (26,50).
For **72**, the AI already remembered a tower, the destination and straight
line passed its risk check, and the worker died inside a radius remembered
when the order was issued. For example, worker 33554685 was sent from
(43,70) to (26,50) and died at (45,42) near the tower at (42,42).
The replay matched all 2,777 gameplay checksums.

The original [worker risk check](../../data/ai/classic_lua/resource.lua) estimated the
route with a straight segment. The trace captures the last order and the
death tile. It cannot distinguish every outbound, return or retargeted leg.
This one position drives large economic swings even when only raid
behavior changes.

### Raid orders

In the controls after Copper, 9 of 32 completed raids dealt zero damage.
Of 751 unit dispatches, 308 dealt damage before disband. Eight land soldiers
died to towers while assigned to a raid and 26 more died within 30 seconds
of release after fleeing. Nineteen of the latter came from seed 29 P3.

* **Escape.** [Group movement](../../data/ai/lib/groups.lua) orders a forced
  retreat. The original [army check](../../data/ai/classic_lua/army.lua) saw a
  changed task, disbanded the group and called `ai.stop` before release.
  All 30 control retreats ended within five seconds. Keeping the order
  until home or up to 30 more seconds reduced this to 2 of 32. The next
  raid cooldown still starts at the original check.
  Over complete 30-second windows starting at the flee order, tower deaths
  fell from 21 in 29 windows to 7 in 32. Worker kills by those groups
  fell from 27 to 1. Seed 29 P3 supplied 11 of the 14 fewer tower deaths
  in those windows. Its overall balance worsened. None of the four first
  changed retreats had tower deaths in either branch during that window.
  The aggregate includes later battles. The follow-up checks for enemies
  near the group before releasing it.
* **Avoidance.** The original `candidates` tower check could fail while
  leaving target priority set. The unit was still added. The trial rejects
  targets in remembered weapon range plus two tiles, allows point-blank
  self-defense and samples eight reachable perimeter destinations when
  closing on a defended goal. It made nine detours. The broad rule lost
  too many attacks on workers. The sole win came on seed 30 P2 at 73:37,
  with 19 active-raid worker kills against 16 in the matched control. The
  follow-up isolates the priority defect from the detours.
* **Organization.** Over 106 mixed march orders, melee used the normal
  waypoint, ranged units aimed three tiles behind and siege up to five.
  Unreachable rear waypoints fall back to the normal goal. Compare the
  nearest available front and rear unit to the first priority target at
  first contact. Skip sightings when everyone is committed elsewhere.
  Four of the 13 control mixed contacts had only one melee unit available.
  Four additional contacts had only rear units. No live contact contained
  siege. The Lua check covers a ram classified as a soldier. Seed 30 alone
  accounts for more than the total balance gain. Raid count fell from
  32 to 19. Check raid composition before tuning gaps.

### Tower placement

The worksite rule keeps coastal priority and spends existing tower requests
near clusters of at least four uncovered gatherers. It checks older and
unfinished towers too. Own citizen deaths fell from 475 to 353, while
enemy citizen deaths fell from 475 to 312. Enemy land soldiers killed by
all towers increased from 111 to 156. Matching build IDs to actual hits
attributes 2,969 damage and 13 land kills to the 21 worksite starts.
Starts include unfinished buildings. Deterrence remains unmeasured.
Prefer screening approaches to repeatedly attacked sites over worker
density alone.

## Reproduction

Revision `55f365228e`, Hard Small Continental, two Classic Lua players,
no cheats. These three seeds were selected for raid and tower activity.
They are a diagnostic sample. Each opening starts in Prehistoric, branches
at first Copper and keeps the same 5,400-second game cap. Each change starts
at the candidate's own Copper. The verified replays and the passive roster
probe matched uninterrupted play for all 7,086 resumed ticks. Two of the
six positions had no outgoing raids. The candidate's private groups module
leaves the opponent on the original code.

Run from the repository root with fresh output directories. The recorded
Windows executable SHA-256 was
`9552aace147115fb1b03400f771425c91d20d0dab16691404955826add65d50d`.

```powershell
$bank = "build/sim/tower-raid"
$variants = "build/raid-variants"
$exe = "build/rust/release/ee-sim.exe"
$common = @($bank, "--seconds", "5400", "--data", "open", "--exe", $exe, "--jobs", "3",
            "--incumbent", "$variants/incumbent/classic_lua", "--seeds", "22", "29", "30")
python -I tools/classic_ai/raids/prepare.py $variants
lua tools/classic_ai/raids/screen_tests.lua $variants
python -m unittest discover -s tools/classic_ai -p '*_tests.py'
python -I tools/classic_ai/copper.py @common
python -I tools/classic_ai/copper.py @common --verify
python -I tools/classic_ai/raids/probe.py $bank $variants --exe $exe
foreach ($arm in "worksite","avoid","ranks","escape") {
    python -I tools/classic_ai/copper.py @common --name $arm --candidate "$variants/$arm/classic_lua"
    python -I tools/classic_ai/exchange.py "$bank/verified" "$bank/$arm"
    python -I tools/classic_ai/raids/metrics.py $bank $arm | Set-Content -Encoding ASCII "$bank/$arm.csv"
}
python -I tools/classic_ai/overnight/report.py "$bank/screen" "$bank/worksite.csv" "$bank/avoid.csv" "$bank/ranks.csv" "$bank/escape.csv"
python -I tools/classic_ai/raids/probe.py $bank $variants --exe $exe --gold 30 2
python -I tools/classic_ai/raids/gold.py "$bank/gold-30-p2/30/trace" 2
```

Damage uses settled enemy HP loss credited to the firing unit. Rosters
use current IDs after selection drops dead units. Swaps carry credit for
upgrading soldiers and towers forward. The corrected observer matched the
original tick traces. A dispatch counts once per raid. A death is linked
to a unit only when the immediately preceding hit
agrees on time, tile, victim owner and killer owner. Land tower deaths use
the campaign infantry, archer and cavalry classes. Escape timing changes
the active raid interval, so use the fixed flee windows for that comparison.
The passive probe and diagnostic patches are in
[tools/classic_ai/raids](../../tools/classic_ai/raids).
