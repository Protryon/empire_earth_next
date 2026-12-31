# When a waiting army can defend a crew

A formation that is waiting to fill its open training slots already
has soldiers. On 57920 seat 2 a 25-unit army was still waiting by
town during an attack on workers about 20 tiles away. A patrol
rule that checked only groups on active assignments missed it.

## Dispatch rule

Let one nearby army respond to a worker hit, including a fatal
first strike. Start in Copper. Require the actual shooter to be
visible, close to the worker and outside the normal 12-tile home
guard radius. Leave home threats, escorts, crossings, Wonders and
existing fights alone. Skip approaches and goals exposed to an
armed ship or building. Respect an existing guard covering the
shooter. Require six members and at least as many members as visible
local ground opponents. These are headcounts, not combat odds.

Active patrols may respond within 16 tiles. A waiting formation at
home may respond within 25. Use a defense order at the victim's
location. Keep the formation, paid units and empty slots together.
Restore the old rally location when the alert ends, the threat moves
away or a more central danger takes priority. A responder remains
assigned to that alert until it clears or the group is gone. Watch
for a second raid during an uninterrupted alert.

## Selected cases

Keep the patrol rule `8704801e6e` and add waiting formations in
`96693b9e84`. Replay six selected cases with the same reference
opponent until minute 140. Check the first dispatch of a **waiting**
formation against the first different command. All six matched.
Counting from the first dispatch of any kind would start 57908 seat 2
over 16 minutes early because both players had already sent a patrol.

| Time from dispatch | Citizen combat deaths | Within ten tiles | Matched to the shooter |
| --- | ---: | ---: | ---: |
| One minute | 22 → 17 | 17 → 14 | 4 → 2 |
| Five minutes | 28 → 18 | 17 → 14 | 4 → 2 |
| Through minute 140 | 414 → 305 | 142 → 168 | 4 → 2 |

The six seats had 16.8 more troops on average at twenty minutes,
median 17.5. Metal deliveries rose 91 per seat. Of 999 extra
resources delivered, 984 were wood. At the shared finish, deposits
less stock growth rose 2,296 per seat and raw military exchange
rose 278 on average but fell 1,258 at the median. On 57916 the
first damage to the shooter came after 14.6 seconds instead of
60.9, yet losses near that site by the finish rose from 42 to 85.
Measure both the immediate defense and what happened after the
army went home.

See the [windows](results/classic_pace_worker_relief_pilot_windows.csv),
[matched finishes](results/classic_pace_worker_relief_pilot_effects.csv)
and [economic samples](results/classic_pace_worker_relief_pilot_economy.csv).

## Registration for 58101–58124

Compare `230ea4f357` with `e04fb1f5dd`. Both use the paid Hafts and
local hunting rules. The comparison includes the patrol and waiting
rules together and excludes a group assigned to defend a Wonder.
Play Small Continental from Prehistoric on the pinned PGO build, both
seats and one reference mirror per map, through victory or minute 300.

1. At the first different order identify the first responder and the
   incoming attack. Check whether a dispatch actually changed an order.
   Count deaths to that shooter, within ten tiles, and elsewhere in
   the next minute, at five minutes and through the common finish.
   Keep cases with less follow-up separate.
2. Primary measures are citizen combat deaths near the first incident
   through five minutes and across the town through twenty. Check
   military losses, remaining soldiers, economic activity, iron and
   gold at the same horizons. Count returns to rally separately from
   dispatches. Check whether other work was displaced.
3. Give equal weight to every map, including unchanged pairs. Report
   150, 210 and 300-minute results, means, medians, uncertainty and
   sensitivity to either extreme. Separate raw military cost from
   exchange adjusted for relative production.
