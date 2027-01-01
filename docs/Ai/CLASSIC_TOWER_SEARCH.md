# Let the tower search reach the far end of the list

## New comparison registered on 1 January 2027

On maps 63401–63424 run paid Classic at `d4a4611fdd` against
`305e01182e` on the same PGO executable. Begin in Prehistoric
with random civilizations. Alternate pairs of Low and High.
Play the previous version against itself, then switch one seat
at a time. Keep all starts through defeat or minute 300. Report
errors and exclude both seats from a map with an interruption.
Keep unchanged games. Average the seat differences per map.

Check that a search which ran out of calls can reach a later ring.
Count queued tower runs with the listed stone price on hand and
no starts for ten minutes, and the time spent waiting. Follow
sites from the first resumed search to an accepted order, a
completed tower and actual fire. Record locations which failed
the builder checks. Compare active towers, the stone used and
citizen losses in the next ten and twenty minutes, then age,
army, economy after stock growth, military exchange and outcomes
at the shared end. Count wins, losses and open games, map signs,
means, medians and the largest reversals. Use the
[release protocol](CLASSIC_RELEASE_COLUMNS.md).

A town can legitimately run out of safe sites. The change is meant
to make every eligible location reachable by the search. It
doesn't require a town to spend all its stone.

## Follow-up registered before running the combined change

Test the full search with local threat checks at `d6e6ba9e52`
against `5aed4ddf30` on maps 63801–63824. Use the same three games
per map, resource rotation, opening, program and cutoff as above.
Count the long waits, starts, armed towers and citizen losses on all
maps. Also count unfinished towers destroyed by the opponent and
returns to the same tile after such a loss. Deduplicate first builders
by town and ID. Report those killed within two minutes of a lost
order separately from all citizen deaths. Keep the original search
test on 63401–63424 separate.

One town on map 63405 suffered heavy losses after an earlier search
succeeded. On the two versions repeat its twenty-minute window with
one through four extra random draws, once, on the next decision
after the first change. Keep all four and report repeated outcomes.
This checks sensitivity on one selected town.

## What was stuck

A town could queue a guard tower and have more than enough stone,
yet never look past the first four deposits. The placement budget
allows sixteen calls in a decision. A deposit can use four. Each retry
started with the same deposits. The gate and the choke point at
the end of the list could stay out of reach indefinitely.

In standard land games from Copper, `d4a4611fdd` remembers how many
rings it finished. It retries the first search call beyond that limit on
the next pass, subject to the same budget. It reads the map again,
including occupied sites, the tower class and the town location.
A new deposit earlier on the list might wait for the next complete
pass. No proposed site or builder is carried forward. The usual
checks still control placement, dispatch, price and payment.

### Earlier towns and a first look at nine new maps

Screen 167 earlier positions through minute 160 for continuous
samples from Copper with a queued tower and its price in stone.
Break the run at a start, drop, class change, loss of funding,
empty queue or a gap over 32 seconds. Replay all 18 with at least
one run of 20 minutes or longer. Apply just the search change to
the same seat on its original revision. Keep the other side and
the opening fixed. The new column below is the first nine complete
maps in the registered search comparison, 63401–63409. It includes
both trial seats. The two columns measure different populations.

| Measure | Earlier 18 | New 18 |
| --- | ---: | ---: |
| Different command or game event | 16 | 15 |
| First difference coincided with a paid tower from a resumed search | 13 | 14 |
| Funded waits of at least ten minutes | 41 → 32 | 33 → 15 |
| Total minutes in those waits | 767 → 549 | 473 → 199 |
| All accepted guard tower orders | 319 → 379 | 343 → 352 |
| Observed armed or firing | 281 → 330 | 313 → 322 |
| Towers that hit an enemy | 96 → 114 | 112 → 109 |
| Accepted from a resumed search | 58 | 49 |
| Of these, armed or firing | 48 | 38 |
| Of these, hit an enemy | 22 | 14 |
| Of these, covered a staffed resource patch | 28 | 25 |
| Of these, provided the only tower in range at least once | 9 | 5 |

Use the shared end of each pair. The ten-minute measure allows
separate queued requests for the same type in consecutive samples.
Break at a tower start or a gap over 32 seconds, or whenever the
queue or the funding disappears. A resumed search returned a site
225 times in the earlier games and 185 times on the new maps. Count
at most one site per step, with the last one logged. In the latter
set the log reports 28 holds at the site, 17 on approach and eight
at home. Another 82 have no reason recorded. One step includes
another accepted build without a guard tower start. A site alone
doesn't establish that the town spent stone. A hit confirms that a
tower fired even if the next half-minute sample missed it.

Use the first changed decision as time zero. Include only complete
windows in this table. The land worker and tower counts are end
levels. Losses and net stone use cover the interval. Net stone use
is deposits less growth of stock, across all orders. It does not
isolate tower charges.

| Window | Cases | Towers | Land workers | Citizen deaths | Net stone used | Military exchange |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Earlier, 10 min | 16 | 219 → 228 | 2,685 → 2,704 | 69 → 63 | 6,735 → 8,559 | +3,020 → +125 |
| Earlier, 20 min | 16 | 229 → 233 | 2,688 → 2,660 | 153 → 219 | 12,192 → 14,980 | −1,330 → −1,530 |
| New, 10 min | 13 | 166 → 170 | 2,083 → 2,067 | 98 → 105 | 7,022 → 8,166 | −11,200 → −4,180 |
| New, 20 min | 13 | 167 → 172 | 1,981 → 1,897 | 251 → 382 | 11,781 → 12,929 | −12,635 → −11,970 |

At twenty minutes the median change in citizen deaths was +2 in
the earlier set and zero in the new set. Map 63405 seat one accounts
for 110 of the 131 extra deaths in that new set. The median change
in army size was −14 and −2 respectively. These are reasons to
follow the matches beyond the first tower. Winning more games
remains an open question. The first nine maps have nine wins,
seven losses and two unfinished games against the prior version.

[Earlier towns](results/classic_pace_rings_entry.csv) ·
[Earlier waits](results/classic_pace_rings_stalls.csv) ·
[First differences and revisions](results/classic_pace_rings_trace.csv) ·
[Proposed sites](results/classic_pace_rings_cause.csv) ·
[Accepted starts and hits](results/classic_pace_rings_guard.csv) ·
[Both queues](results/classic_pace_rings_delays.csv) ·
[Repeated coverage samples](results/classic_pace_rings_cover.csv) ·
[Coverage by tower](results/classic_pace_rings_post.csv) ·
[Shared windows](results/classic_pace_rings_stones.csv)

## Losing a tower on the same tile

Ten of the 49 resumed orders on new maps were for choke points.
All ten fell to enemy action before completion. After an enemy
destroyed a foundation the tile became free and a replacement
crew could be sent straight back. The town on 63404 tried one
site three times and another twice. On 63409 it tried a single
site four times.

Compare three checks on eight selected positions. The first three
are the affected towns above. Add 62402 with a successful choke
tower and 62201 with a failed one. The last three are all towns
with a repeat loss on exactly the same tile in the earlier screen.
That screen ended at minute 150 or thirty seconds before the
match stopped, whichever came first. It found 53 unfinished towers
destroyed by enemies in 2,041 starts, including six repeat losses.
The three older cases test the check by itself. The other five
include the resumed search on both sides.

| Check | Starts | Armed | Lost unfinished | Repeat losses | First builders killed | Towers that hit | Hits |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Original choke placement | 139 | 112 | 21 | 11 | 7 | 53 | 673 |
| Same wide regions used to test mines | 120 | 109 | 6 | 1 | 2 | 48 | 649 |
| Recent hit or a visible armed enemy within ten tiles | 128 | 110 | 12 | 3 | 2 | 51 | 674 |
| Recent hit or a remembered armed enemy within ten tiles | 124 | 112 | 7 | 1 | 1 | 51 | 657 |

Stop all four versions thirty seconds before the earliest finish
on each map. Count the log's first named builder once per town if
an enemy killed that worker within two minutes of placing a tower
that fell unfinished. They could have been on another job by then.
Armed in this table requires a roster sample. Each repeat follows
an earlier enemy destruction at exactly the same coordinates.
Cases were chosen because they included losses. The resulting comparison tests those checks.
It cannot estimate how often players will see the problem.

The ten-tile memory check in `32e2398262` kept the tower at 30,39
on 62402 that hit the enemy five times. The broader check lost it.
An enemy leaving sight no longer makes a choke safe immediately.
The search can try another town, then revisit after the danger
clears. The one remaining repeat was at 60,69 on 62413, where
none of the choke checks changed the game.

[Towers screened](results/classic_pace_rings_counts.csv) ·
[Unfinished losses](results/classic_pace_rings_ruins.csv) ·
[Four versions at equal times](results/classic_pace_rings_sides.csv) ·
[Orders and first builders](results/classic_pace_rings_decisions.csv) ·
[Rejected sites](results/classic_pace_rings_blocks.csv) ·
[Direct and combined changes](results/classic_pace_rings_traces.csv) ·
[Combat and economy after each change](results/classic_pace_rings_events.csv)
