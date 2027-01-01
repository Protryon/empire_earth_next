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
