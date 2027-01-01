# Should a siege column pass a one-hit farm?

Leave the existing targeting rule in place. Fewer shots at one-hit
buildings did not reliably put more fire on completed buildings. In
one replay the first attack by six Trebuchets became a move order
for the entire group of 30. Other replays saved soldiers early while
losing damage over the next ten minutes.

## Which targets are we counting?

Start with attack groups carrying guns in two release comparisons.
Count only departures on the newer side with ten full minutes of
follow-up. Attribute a lost building to a column member through
upgrades. Two departures can include the same gun. For the site
totals count a loss only once per map, seat, time and target.

| Maps | Departures | Unfinished losses | One HP, excluding towers, walls and gates | Farms in that subset | Last hit from a gun |
| --- | ---: | ---: | ---: | ---: | ---: |
| 61001–61032 except 61010 | 250 | 252 | 222 | 175 | 50 |
| 61701–61718 | 138 | 107 | 95 | 79 | 19 |

In all 69 gun finishes the log records just one point of damage
to that target. That makes the shot look cheap to eliminate. It
doesn't tell us the value of cancelling a construction project or
which shot would replace it. An unbuilt farm can still be waiting
for payment. One HP alone cannot tell us how much the owner paid.

[Departures](results/classic_pace_foundation_departures.csv) ·
[Unfinished buildings and recorded hits](results/classic_pace_foundation_sites.csv)

## Change the target and follow the original units

Use the same opposing script and same starting conditions as the
source game. In the 610 series change `3098eb7f38` against
`2b8e411853`. In the 617 series change `a2c3e6b0c6` against
`3098eb7f38`. These are exploratory replays selected for an
opportunity to change a target. They share maps within a series.

Start at the first different command or sample. Keep the same
departure roster on both sides and follow member IDs through
upgrades. Count only the original group's damage, losses and
credited kills. Building counts below require completion. Exchange
is enemy military cost destroyed less the party's own military cost
lost. Keep worker kills separate.

| Rule | Changed / tested | Gun damage at 2 min | Gun damage at 10 min | Buildings at 10 min | Towers at 10 min | Guns lost at 10 min | Exchange at 10 min |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Bypass | 8 / 8 | 9,751 → 10,445 | 74,904 → 74,222 | 48 → 45 | 9 → 14 | 26 → 20 | −3,225 → +3,105 |
| Farm | 6 / 8 | 8,877 → 8,691 | 48,928 → 41,720 | 35 → 36 | 5 → 7 | 18 → 18 | +375 → +20 |
| Land | 8 / 8 | 7,101 → 7,968 | 34,622 → 20,325 | 23 → 19 | 3 → 1 | 15 → 16 | −3,965 → −8,555 |
| Repeat | 12 / 12 | 25,858 → 26,372 | 162,193 → 113,862 | 116 → 81 | 18 → 14 | 22 → 24 | +8,045 → +2,410 |
| Escort | 12 / 12 | 25,858 → 28,122 | 162,193 → 125,018 | 116 → 74 | 18 → 11 | 22 → 22 | +8,045 → +5,145 |
| Spare | 1 / 12 | 3,524 → 3,594 | 28,574 → 12,705 | 24 → 3 | 3 → 1 | 3 → 1 | −2,440 → −1,300 |

Totals cover changed pairs with a full window. Different first orders
give different start times. The first and second rules use the same
eight selected starts in the 610 series. Land uses eight other maps
from that series. The last three use twelve starts from the 617 series.

* **Bypass** dropped unarmed, one-HP foundations from a town assault.
  Seat one on 61021 accounted for 6,060 of the 6,330 exchange gain
  and 38 extra worker kills. The total increase was 37 worker kills.
* **Farm** skipped fresh farm plots and left other eligible
  foundations as low-priority targets.
* **Land** restricted the bypass to land assaults and used explicit
  construction state and HP. It kept guard towers, walls and gates.
  Party deaths fell from 80 to 55 in two minutes. The group destroyed
  twelve completed buildings against eight. That advantage faded.
* **Repeat** took the land rule to a later release. Nine parties did
  less artillery damage over ten minutes, two did more and one tied.
* **Escort** allowed one non-gun to target each foundation when guns
  were present. On 61711 P2 the first difference at 5,628,581 ms
  replaced the six-gun attack with the move order. Through ten minutes
  party deaths rose from 151 to 202 across the twelve groups.
* **Spare** kept the first shot and only redirected a duplicate gun
  shot when a completed building was already in range. On 61713 P2
  the party killed 37 citizens against 28 and lost two fewer guns.
  It destroyed 21 fewer completed buildings. The remaining eleven
  replays matched throughout their common runs.

See [the checked prefixes](results/classic_pace_foundation_prefix.csv),
[the first commands](results/classic_pace_foundation_first.csv) and
[the party outcomes](results/classic_pace_foundation_party.csv).
Times are milliseconds unless labelled in minutes. The party file
uses `empty` for one-HP unfinished kills with the exclusions above.
A 10-minute result can also reflect changes to later orders and
opposing forces. Use [the raid traces](CLASSIC_RAID_COLUMNS.md) to
distinguish target choice from an approach that never gets guns
into range.
