# What armies wait for after an advance

Classic can remove an obsolete training order and still hold
soldiers for ten minutes waiting for that precise class to join
the group. The [production ledger](CLASSIC_QUEUE_ACCOUNTING.md)
and the army's open positions are separate.

## Following two groups on map 702

The [observation run](results/classic_pressure_slotcase.csv) sampled the
open positions at roughly 30-second intervals. `stale` counts
positions already requested that the technology tree marks
obsolete. `pending` counts positions of a class for which some
training or order was found. It cannot establish that enough
units will arrive to fill every position.

* Group 30 had seven soldiers and 15 openings at 69:58. Nine
  openings were obsolete. At 76:31 the group had nine soldiers
  and 13 openings, the same nine still obsolete. Removing just
  those nine leaves four other openings. The first task still
  came at 76:40 in both games.
* Group 27 had two ships. All 12 remaining positions were
  obsolete. Removing them advanced its first task from 75:11
  to 70:00, more than five minutes earlier.

This explains why the ship totals and the land attack can
respond differently to the same rule.

## Trials

`closeslots` looked for an obsolete class with no soldier left
in the free list before filling each group. `currentclass` first
gives each available soldier to exactly one position, then asks
about the remaining classes once each per pass. Both start
at Copper. An unknown record does not establish that a class
is obsolete. The rule leaves supported classes alone regardless
of cost, available trainers or resources. If a position already
placed a request, dropping it asks the production queue to
cancel at most one remaining order of that class.

The [first four continuations](results/classic_pressure_slotcase_ship.csv)
used the same maps as the [naval demand checks](CLASSIC_FLEET_REQUESTS.md).
`retireclass` combines `currentclass` with `clearbook`. In
[the same four windows](results/classic_pressure_retire.csv) its ticks
matched `closeslots` in every case. Against ordinary Classic,
land deaths moved from 61 to 60, civilian boat deaths from
15 to 11 and military deaths from 203 to 181. Workers ended
at 514 against 503. The army comparison moved from 191 to 209
on our side and from 122 to 128 on theirs. Both reached Bronze
on all four maps. [Six naval groups](results/classic_pressure_retire_ship.csv)
received their first task, up from five.

## Whole games on 713–728

In the [first 16 games](results/classic_pressure_obsolete.csv),
11 tick histories changed. The candidate won 727. Both
versions lost twice. Each pair stops at the earlier common
sample when totaling losses, income and surviving units.

| Selected seat | Classic | retireclass |
| --- | ---: | ---: |
| Bronze / Dark / Middle reached | 13 / 11 / 11 | 12 / 11 / 11 |
| Land citizens lost | 1,229 | 1,297 |
| Boats lost | 157 | 132 |
| Soldiers lost | 2,940 | 2,902 |
| Buildings lost | 575 | 729 |
| Enemy land citizens lost | 1,107 | 1,300 |
| Workers | 1,880 | 1,847 |
| Our army / enemy army | 677 / 888 | 825 / 857 |
| Deliveries | 1,527,948 | 1,556,042 |
| Fishing | 105,759 | 112,308 |
| Military exchange | −10,025 | −18,590 |
| Net advantage | −82,532 | −2,334 |

[First naval tasks](results/classic_pressure_obsolete_ship.csv) rose
from 35 to 37. On 717 two ships got a task about seven seconds
earlier. That game ended with 122 extra land citizen deaths
and no Bronze. The timing difference identifies where the
game changed. It does not explain all the subsequent losses.
On 722 there were 41 extra land deaths. On 719 there were
109 more military units at the cutoff. A second set of games
tests the rule independently of the accounting change.

## Isolating the effect on 729–744

We changed just the army script on top of the newer production
and hospital fixes. Both sides started at Prehistoric in
[16 games](results/classic_pressure_ageforces.csv). The candidate
removed 729 obsolete positions in 63 reports across 14 seats.

| When positions were removed | Reports | Positions |
| --- | ---: | ---: |
| Empty naval group, no openings left | 38 | 318 |
| Ship present, no openings left | 6 | 36 |
| Soldier present, other openings left | 17 | 350 |
| Empty land group, other openings left | 2 | 25 |

Twelve games changed ticks. Only six reports immediately cleared
the final openings for a group with soldiers or ships present.
All six involved ships. In the [naval orders](results/classic_pressure_ageforces_ship.csv),
groups receiving a first task rose from 42 to 43. Those receiving
one within three minutes rose from five to nine. Training orders
rose from 150 to 178.

| Selected seat | Classic | ageforce |
| --- | ---: | ---: |
| Won / lost / at time cap | 5 / 3 / 8 | 3 / 3 / 10 |
| Bronze / Dark / Middle reached | 14 / 11 / 9 | 14 / 11 / 8 |
| Land citizens lost | 1,332 | 1,331 |
| Boats lost | 192 | 195 |
| Soldiers lost | 2,466 | 2,540 |
| Buildings lost | 592 | 758 |
| Enemy land citizens lost | 1,783 | 1,523 |
| Workers | 1,940 | 1,865 |
| Our army / enemy army | 845 / 728 | 723 / 846 |
| Deliveries | 1,411,231 | 1,391,300 |
| Military exchange | +1,025 | −12,180 |
| Net advantage | +94,965 | +29,784 |

736 and 737 went from wins to hitting the cap. On 744 the
opponent lost 287 fewer citizens. Conversely on 731 the opponent
lost 86 more and the selected seat lost 13 fewer citizens.
Neither 736 nor 737 had a retirement that immediately completed
a staffed group. An empty group can affect plans because it
stops occupying a place in the army.

We [split the rule](results/classic_pressure_parts.csv) after loading
at minute 45. `landclass` left air and naval groups alone.
Three of the four windows matched ordinary Classic. On 737
it saved two land citizens but the opposing side lost 26 fewer.
`seaempty` changed just empty naval groups. All four windows
changed. The selected seats had 26 more workers and 26 more
soldiers, but lost 12 more soldiers. Opposing citizen deaths
increased by 53, all of the net increase on 737. The
[naval orders](results/classic_pressure_parts_ship.csv) and short results
leave open whether discarding an empty plan is useful by itself.

We also tried [groups with members](results/classic_pressure_readyunits.csv)
on 730, 733, 739 and 741. `readyclass` checked a position only
after the group had a soldier, including someone added earlier
in that pass. Across the four windows the opponent lost 54 more
land citizens and we lost nine more. Our civilian boat losses
rose from three to twelve, eight of the nine extra losses on
741. We lost the same 533 soldiers either way, with 2,243 fewer
deliveries. The [ship orders](results/classic_pressure_readyunits_ship.csv)
are separate from the land effects.

**Keep the existing group deadlines.** The obsolete requests in
production should still be closed. Shortening a group's wait makes
some ships available sooner, but also frees up new plans and
changes both sides' subsequent attacks. The second 16 and the
split tests do not show a stable gain to offset the risk of
losing a decisive army. These pilots leave the door open to
replacing retired positions with trainable successors.

## Reproduction

Use `four_games` and `whole_games` with the first
[fleet setup](CLASSIC_FLEET_REQUESTS.md#reproduction), keeping
the release simulator at `d5087a365e`. The observation pilot
checks the control ticks before scoring the shorter windows.

```bash
four_games slotcase slotswatch closeslots
four_games retire retireclass
for seed in 674 698 702 1323416794; do
    cmp "$work/slotcase/closeslots/$seed/ticks" "$work/retire/retireclass/$seed/ticks"
done
grep -h 'army.waiting ' "$work/slotcase/slotswatch/702/game.log"
seeds=({713..728})
whole_games plot retireclass obsolete --module build.lua --module units.lua --audit-army retire
lua "$p/obsolete_slots_tests.lua" "$work/scripts/retireclass"
```

Use `d2a10c3159` with `1bf0016232` scripts and the second
[raid runner](CLASSIC_RAID_TARGETS.md#reproduction). Use the
`results` function from the same page.

```bash
seeds=({729..744})
whole_games saves ageforce ageforces --audit-army retire
grep -h 'army.retire ' "$work/saves/ageforce/"*/game.log
games=()
for spec in "731 2 88" "737 2 87" "742 1 90" "744 1 90"; do
    read -r seed seat end <<< "$spec"
    play_window parts "$seed" "$seat" 45 "$end" landclass seaempty
done
results parts
python3 -I "$p/ship_orders.py" "${games[@]}" >"$work/parts_ship.csv"
games=()
for spec in "730 1 121" "733 2 141" "739 2 121" "741 2 95"; do
    read -r seed seat end <<< "$spec"
    play_window readyunits "$seed" "$seat" 45 "$end" readyclass
done
results readyunits
python3 -I "$p/ship_orders.py" "${games[@]}" >"$work/readyunits_ship.csv"
lua "$p/obsolete_slots_tests.lua" "$work/scripts/ageforce"
```
