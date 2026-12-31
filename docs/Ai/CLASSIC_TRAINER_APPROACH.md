# Keep paid training sites within reach

## Fresh comparison

Freeze `e3abb09719` against `3709edcd0f` on 31 December 2026 before
starting maps 60501–60524. The only changes in gameplay are checks
on the first builder and an alternative town site when an exposed
job has no eligible worker. Use the same paid PGO simulator, data
and ordinary permissions as the [release comparison](CLASSIC_RELEASE_CLAIMS.md).
Start in Prehistoric on 12 Low and 12 High maps with random
civilizations. Play the earlier policy in both seats and substitute
the trial in each seat in turn. Stop at a natural end or minute 300.

The first question is how many land training sites lose their original
builder to a recall within five seconds of the accepted order. Keep all
starts with five seconds of observation. Report counts per game as
well as per foundation. Avoiding a recall simply by never opening a
replacement is a failure. Check how many sites take a paid order for
a unit within ten minutes, how many are lost unfinished, and the size
of the army. Use a common horizon for the paired games. Report all
maps, changed games, means, medians and the effect of the largest map.
Track workers, their combat losses, metal, production after storage,
military exchange and results over both seats separately. A fix to
dispatch can stand on its own. A broader claim of strength requires
independent results.

The seven selected games from the earlier release panel and the three
instrumented replays below are for diagnosis only.

## Why a worker immediately turned back

On map 59632, seat one paid for a barracks at (68,42) at 81:43.712.
Its first builder was at (71,53), with enemy troops already near
the site. At 81:46.790 the worker had moved one tile and turned back.
The sole change that mattered to the safety test was that the order
now had a foundation ID. Before payment, the limit on travel to a
dangerous foundation did not apply. After payment, the worker had to
be within eight tiles.

The three [instrumented replays](results/classic_pace_approach_replays.csv)
matched 20,265 checksums and 31,644 commands and samples through
minute 96 on 59601, 59613 and 59632. We [checked both decisions](results/classic_pace_approach_probes.csv)
at every barracks. In six cases, enemy troops were nearby before
payment and the builder was still too far away 3.078 seconds later.
Two others had enough time to get within eight tiles. Applying the
check earlier can also prevent an order that would have worked.

Across the 64 games of `2b8e411853` against `5303cb261f`, the
[placement records](results/classic_pace_approach_foundations.csv)
show 1,562 land military buildings started. Of 1,561 observable for
five seconds, 244 had their original builder recalled within that time,
spread over 50 games. Every one of those sites was more than 16 tiles
from home. For the next table keep only the 1,511 sites with at least
ten minutes of follow-up. A recall can occur later than five seconds.

| Building | First builder recalled | Enemy destroyed unfinished | Canceled unfinished | Ever took a training order |
| --- | ---: | ---: | ---: | ---: |
| Barracks | 97 | 45 | 3 | 36 |
| Archery range | 52 | 32 | 2 | 8 |
| Stable | 67 | 36 | 2 | 11 |
| Siege factory | 24 | 12 | 1 | 2 |
| Total with recall | 240 | 125 | 8 | 57 |
| All without recall | 1,271 | 46 | 7 | 988 |

Within ten minutes of payment, only 17 of 232 sites with immediate
recalls took a training order. This association includes differences
in distance and pressure. The first builder can return to a safe job
and a different worker can finish the building. The [reader](../../tools/classic_ai/pilots/recovery/factory_sites.py)
matches an accepted build to the `trainer.site` receipt by ID, time,
class and worker. It then checks the worker, type and tile for the
recall. It identifies a cancellation from a successful single-ID
delete at the time of loss. A paid train is evidence of a usable
building. An idle building can also be complete.

## The new rule

From Copper on, [apply the existing approach test](../../data/ai/classic_lua/resource.lua)
to a proposed barracks, range, stable or siege factory before taking
the money. A local worker can still open an exposed site. Preserve
existing work, fixed plots and the normal rules for the town core.

If the regular search chose a site with a restricted approach and
no suitable worker, [try another site inside town](../../data/ai/classic_lua/build.lua).
Check up to twelve anchors per attempt between four and twelve
tiles from the center, remembering where to resume. Require a clear
footprint, a land route and a safe site that leaves the cutters a
way out. [Purchasing](../../data/ai/classic_lua/purchasing.lua)
rechecks the site and finds a builder for it. A full town can leave
the order waiting. The same worker, resources and order priority
rules apply to both choices.

## Seven pressure cases

Use the first barracks recalls on the older panel, including the
example above and both seats on 59632. The seven games use six
maps. They deliberately overrepresent this problem. Replay to
minute 124 with only the new check, then with the alternative site
enabled as well. The [first change](results/classic_pace_approach_changes.csv)
in each case was the purchase of a barracks or stable. Each
comparison matched 36,752 checksums and 40,600 commands and samples
before its first difference, summed across the seven games.

| Ten minutes after the first change | Released policy | Check only | Check and relocate |
| --- | ---: | ---: | ---: |
| New military production buildings | 33 | 20 | 30 |
| First builder back within five seconds | 15 | 0 | 0 |
| Destroyed unfinished | 7 | 0 | 0 |
| New sites taking a paid train | 5 | 8 | 13 |
| Army at the end | 345 | 406 | 378 |
| Workers killed | 32 | 27 | 30 |
| Military exchange | +1,915 | +2,600 | +3,670 |

The [construction table](results/classic_pace_approach_sites.csv)
counts buildings started since the first difference. The
[army and economy table](results/classic_pace_approach_battles.csv)
uses common samples. The rows marked 300 are the common end of
the replay, minute 124. Beginning at the same first difference
in each game, the results at that point were as follows.

| Through minute 124 | Released policy | Check only | Check and relocate |
| --- | ---: | ---: | ---: |
| New sites taking a paid train | 40 | 29 | 48 |
| Of those, still standing | 31 | 27 | 39 |
| Destroyed unfinished | 20 | 3 | 1 |
| Army at the end | 553 | 481 | 577 |
| Land workers at the end | 1,011 | 1,059 | 1,062 |
| Workers killed | 195 | 176 | 159 |
| Buildings lost, all types | 117 | 78 | 118 |
| Military exchange | −1,380 | +16,410 | +5,855 |

The check alone saved resources in fights but could stall replacement
production. On 59632 seat one, it left 59 troops against the original
149. Moving the barracks to (68,86) on the original purchase tick left
162. Across all seven, the combined change added 3.4 troops per game
on average, median 13, with four increases and three decreases.
Worker deaths fell by 5.1 per game, median 13, with five improvements.
Total building losses rose by one. Keep the relocation because more
sites produced troops and more survived. The seven games are too
closely selected to estimate ordinary victories.

For a final [repeatability check](results/classic_pace_approach_clean.csv),
apply the two production changes to the earlier comparison base. The
seven replays matched the relocation pilot on all 61,040 checksums,
97,866 commands and samples and 104 placement receipts from both
seats. The new-map test uses the same two changes on the later release
with the raid log. Two earlier attempts to log the travel limit failed
in the diagnostic code on an empty optional return. They were discarded
and repeated with a corrected logger before comparing any cases.
