# Keep control while raiders are still under fire

When Classic calls off a raid, its forced move can be a short
part of the route home. Disbanding the party after a minute
lets a second raid take the survivors while they are still in
contact. On 60614 that affected 22 deaths within two minutes.
The change in `31a417aa13` is the Hold rule from
[the ten original cases](CLASSIC_RELEASED_RAIDS.md#breaking-contact-on-other-maps).

## What the game does

After the ordinary minute of retreat, check for an armed enemy
within twelve tiles while the group is more than fourteen tiles
from its retreat destination. If both conditions hold, send the
actual destination and retain the party through contact. Stop
when the group is close, contact breaks or the original retreat
is three minutes old. Keep the cooldown measured from the
retreat order. There is no second cooldown when the raid is
released. This applies to a group that is already retreating.
It leaves the choice to retreat and the size of the next raid
unchanged. See the [strategy tests](../../tools/classic_ai/strategy_tests.lua).

## First 18 maps of the mixed run

This is an **interim** report on 60601–60618 from the
[independent test](CLASSIC_RELEASED_RAIDS.md#independent-test).
The first run used both resource settings. The registered Low
comparison is separate. Retain the two assignments on every
map except [interrupted 60603](CLASSIC_TURN_BUDGET.md#replaying-the-four-interrupted-maps).
Of the other 34 seats, 25 reached a hold and nine kept their
original orders. Across all 34 the new policy won 15 and lost
16. Three games reached the time limit. Only one result changed
from the mirror. On 60601 seat two a game still open at minute
300 turned into a loss. The tactical improvement below is the
reason to keep control through contact. A win-rate gain is
still unproven.

### Which troops did we count?

Use the first `raid.hold` in each seat. In all 25
[comparisons](results/classic_pace_hold_checks.csv) the original
commander released the group on the same step. The first
different order or population sample came on that step in 23
games and about five seconds later in the other two. Track
the 219 IDs recorded at that release in both versions. Count
enemy kills of those troops and follow their upgrades and
assignments to other raids. A unit that joins another party
can still die during this observation.

Reconstructing the roster by taking departures and subtracting
known deaths gave four extra IDs on 60609, 60611 and 60618.
Use the recorded lists. On those cases `11b63aec81` logged
the members held by the new commander. Their 30 IDs matched
the control releases exactly and [all 24,872 checks and
31,309 commands and samples matched](results/classic_pace_hold_replays.csv).
The four extra IDs did not affect the casualty totals.

| Original groups | Before, 2 min | Hold, 2 min | Before, 10 min | Hold, 10 min |
| --- | ---: | ---: | ---: | ---: |
| Lost to enemy action | 86 | 29 | 132 | 94 |
| Lost before a new raid | 28 | 21 | 39 | 42 |
| Lost after joining a new raid | 58 | 8 | 93 | 52 |
| Joined a new raid | 129 | 113 | 161 | 152 |
| Replacement cost lost | 5,160 | 1,740 | 7,980 | 5,720 |
| Damage dealt | 12,634 | 5,332 | 29,571 | 34,180 |
| Enemy workers killed | 18 | 1 | 35 | 51 |

The [group results](results/classic_pace_hold_party.csv) show
the trade. Holding the survivors cut casualties at two minutes
in 14 cases and increased them in two. Damage and kills were
lower then. The extra time under command ranged from 5.1 to
66.4 seconds with a median of 15.4. In 23 pairs with both
follow-up raids inside ten minutes, the next launch was a mean
20.6 seconds and median 10.2 seconds later. At ten minutes
original-party deaths fell in nine cases and rose in seven.
The main gain was avoiding deaths during another raid.

[All troops on both sides](results/classic_pace_hold_town.csv)
show a ten-minute military exchange gain of 11,680 total,
467 per affected seat and 180 at the median. Seventeen
improved, eight worsened. Production-adjusted exchange gained
465 per seat and 101 at the median, improving in 15. Worker
deaths rose by ten on our side and 15 on the enemy side.
Across the 25 pairs the army gained 79 troops at ten minutes.

At the common ends worker deaths rose by a mean 23.3 while
the median fell by two. In four especially costly losses
(60601 P2, 60611 P1, 60612 P2, 60616 P2) the army fell to zero
by the common end. Three were also losses in the mirror.
These four need a closer look at defensive purchasing and
replacement hires. [The distributions](results/classic_pace_hold_summary.csv)
include the cases. The 300 rows use the earlier end,
including for games that finished before the limit.

### Reading a playtest

`3216be991d` adds `cover.sent` to `raid.hold`. The
[reader](../../tools/classic_ai/pilots/recovery/released_raids.py)
counts enemy kills while still under orders, after release and
after a new raid separately for two minutes. It uses recorded
lists only. Older logs without them produce no rows for this
option. A release outside the observation or a party wiped out
before a release can leave the release column empty.

```sh
python3 -IB tools/classic_ai/pilots/recovery/released_raids.py game.log 2 --holds
```

[Four recorded holds](results/classic_pace_hold_recorded.csv)
from the diagnostic runs include one on 60611 where one soldier
died before release and one after.

## Reaching the last destination is a different decision

Keep the [last-target experiment](CLASSIC_RELEASED_RAIDS.md#first-test)
out of the default. A group can still do useful damage near the
enemy after exhausting its destinations. In `leave1522`, a single
replay of 59608 on top of the contact rule, starting a retreat saved
24 of 28 in two minutes. After ten minutes eight had died,
and the group had killed eight workers against five. It is a strong
example of the upside.

Try the idea on eight other seats from the earlier selection,
through minute 90. Start from the same `2b8e411853` reference for
each variant and keep the original opponent. In `leg1524`
(`55b0a1081f`) seven changed. In `close1541` (`7135ffdea5`),
requiring both a local armed building and no citizen within six
tiles changed no orders. In `empty1550` (`8878830ab8`), checking
only for no nearby citizen changed five.

| First ten minutes | Leg control | Leg | Empty control | Empty |
| --- | ---: | ---: | ---: | ---: |
| Original group deaths | 71 | 40 | 47 | 32 |
| Original group kills | 51 | 50 | 35 | 38 |
| Original group worker kills | 32 | 22 | 29 | 26 |
| All own worker deaths | 23 | 38 | 12 | 28 |
| All enemy worker deaths | 45 | 32 | 34 | 33 |
| Military exchange | +2,495 | +1,550 | −1,910 | −460 |

For Leg, exchange gained a median 660 in five improving pairs
out of seven but fell by a mean 135. Seat two of 59606 lost
3,525 in exchange. The extra 15 worker losses on 59603 equaled
the entire increase. These comparisons use each rule's own
first intervention and can include different parties on the
same map. The action on arrival still needs an alternative
that can exploit nearby workers without dispersing the group.

[Cases and first orders](results/classic_pace_hold_contact.csv) ·
[Party outcomes](results/classic_pace_hold_last.csv) ·
[Town outcomes](results/classic_pace_hold_ending.csv)
