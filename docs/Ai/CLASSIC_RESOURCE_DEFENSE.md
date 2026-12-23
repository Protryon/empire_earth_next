# Classic AI under pressure at home

The [16 fresh maps](CLASSIC_PLAYTEST_TRIALS.md#fresh-maps-after-the-playtest-fixes)
showed that the AI could still collapse when attacks drove miners off
their patches. On one map the town spent most of its iron on
soldiers waiting in line. The [paired results](results/classic_resource_defense.positions.csv)
compare each individual experiment with `12ce4966ac` in seat one and the
same opponent at `09e9c10871` in seat two. The simulator includes the
armed-contact fix. The two rows for each map use the last common
half-minute sample, with a 150-minute limit. Outcomes and epoch times
come from the complete games.

The [next comparison](CLASSIC_IRON_STORAGE.md) checks a first retry
at another edge of a mine, a later dog on poorer starts, a delay
before sending troops away from home and limits on advance spending
when the miners flee.

## What happens when the last miner flees

On 266 the iron crew left during an attack in Stone. Classic normally
protects the full cost of the advance once ordered. A missing resource
with no gatherers releases that protection so the AI can keep playing
when no source is available. The same rule fired during a temporary
evacuation. Between 57:53 and 58:07 two barracks accepted 15 Spearman
orders. The town spent 450 iron before the units could take the field.

- `idle_training` allowed spending the missing metal on an immediately
  available training slot. It kept the rest out of a waiting list.
- `recent_deliveries` kept the reserve for up to one minute after the
  last deposit of the missing metal. If a different required resource
  was unavailable, the usual exception still applied.

The first three maps were selected because Classic lost while still in
Stone. Each experiment used the original control. All nine games ended
in defeat.

| Across 266, 268 and 270 | Current | Idle training | Recent deliveries |
| --- | ---: | ---: | ---: |
| Reached Copper / Bronze | 0 / 0 | 1 / 1 | 1 / 0 |
| Resources gathered | 85,370 | 105,826 | 107,750 |
| Citizens killed by opponents | 587 | 397 | 405 |
| Within 12 tiles of town | 259 | 141 | 118 |
| Fishing boats lost | 26 | 35 | 11 |
| Military units lost | 144 | 153 | 135 |
| Buildings lost | 102 | 120 | 112 |
| Military exchange | +5,985 | +6,360 | +3,495 |
| Net production advantage | −101,215 | −74,135 | −68,257 |

On 266 the shorter queue reached Copper at 59:18 and Bronze at 89:48.
By minute 108 the army had no fighting strength. Defeat came at 124:34,
compared with 93:57 in the control. Recent deliveries prolonged the game
to 145:05. On 268 neither experiment reached Copper. On 270 the checksums
were unchanged throughout.

On four other maps the shorter queue produced identical checksums on
267, 275 and 276. On 274 it cost 11,288 income, 25 extra citizens and
six more buildings. Recent deliveries also made 274 poorer and lost 19
extra citizens, though it saved 51 buildings. Neither variant changed the
result. Both remain experiments. Saving more for advances helped on the
two maps that exposed the problem, but the extra time failed to restore
the town's defenses.

## Choosing a different place to flee

When the town itself is attacked and no nearby tower qualifies, Classic
can direct workers to the farthest completed drop site. `local_retreat`
tried a reachable site 10 to 24 tiles away on the safer side of the
attack first. It excluded recent danger zones and sites near known
armed contacts. Both versions still sent up to four soldiers to cover
the evacuation.

The change kept 267 alive until the limit and turned 274 into a defeat
at 130:19. Both versions timed out on 264. Across the three maps, the
trial reduced military losses from 481 to 370 and improved military
exchange from +14,595 to +21,400. Citizen deaths rose from 755 to 945
and building losses from 323 to 465. Surviving land workers fell from
163 to 43. The existing rule stays in place.

## A late Trebuchet attack

The one map with recorded direct orders against long-range siege in
this group was 264. The `prior_siege` rows put the older `aa3071ec5e`
behavior in the candidate column to isolate the change from `12ce4966ac`.
The older rule redirected two defenders to a Trebuchet at 140:43.
Under the revised rule the first order against it came 28 seconds later.
Both games timed out.

Compared with the older rule, the revised response saved 22 buildings,
lost 20 more citizens, gathered 4,739 fewer resources and finished with
12,567 military strength compared with 3,825. Both versions were
outmatched by over a million strength. This result tempers the
[controlled siege results](CLASSIC_PLAYTEST_TRIALS.md#scripted-attacks).
It is one late attack on a town that was already losing.

## A scout on slower openings

Four of the original sixteen towns missed the dog. The opening stopped
trying after fourteen minutes. On these maps the first affordable order
after reserving food for the citizen batch came between 14:19 and 16:22.
The `late_scout` trial removed only the time limit. The opening still
requires Prehistoric, an available producer and enough food. A training
order or a dog that died during exploration does not prompt a second order.

| Map | Stone, current → trial | Copper, current → trial | Bronze, current → trial | Citizen deaths | Income change |
| --- | ---: | ---: | ---: | ---: | ---: |
| 264 | 24:33 → 25:32 | 52:49 → 80:16 | unreached → 101:30 | 225 → 28 | +64,442 |
| 268 | 23:28 → 24:04 | unreached in both | unreached in both | 185 → 64 | +7,529 |
| 277 | 26:24 → 25:23 | 64:09 → 68:39 | 132:33 → 89:57 | 160 → 75 | −5,250 |
| 278 | 23:40 → 23:13 | 51:33 → 51:15 | 70:07 → 70:58 | 16 → 58 | +4,997 |

The dog scouted in all four trials. Stone arrived 2.3 seconds later on
average, computed before rounding. Both versions lost 268, at 95:23 and
129:25 respectively. Every other game timed out. On 268 the comparison
of production and losses ends at minute 95.

Across the four maps, income rose from 311,846 to 383,564, citizen deaths
fell from 586 to 225, deaths within 12 tiles of town fell from 336 to 43
and building losses fell from 277 to 186. Fishing boat losses went from
74 to 17. The AI sent 31 raids compared with 11. Enemy citizen deaths
fell from 363 to 278. Military exchange slipped from −5,325 to −6,315,
while net production advantage improved from −202,592 to −131,547.

Map 264 accounts for most of the income gain. On 278 the AI lost 42
additional citizens and 11 more buildings. These maps were selected
because they missed the dog and used the earlier iron placement rule.

## Reproduce a trial

Use the [local duel setup](CLASSIC_LOCAL_DUEL.md) and the simulator with
the armed filter fix. The [patches](../../tools/classic_ai/pilots/second_playtest)
in this section apply independently to `12ce4966ac`. The example checks
the short training queues on all seven maps. Use the corresponding
trial name and seed list in the CSV for the other cases.

```sh
export EE_AI_EXP=deposits,spending
out=$(mktemp -d)
mkdir "$out/old" "$out/base"
git archive 09e9c10871 data/ai/classic_lua | tar -x -C "$out/old"
git archive 12ce4966ac data/ai/classic_lua | tar -x -C "$out/base"
cp -R "$out/base" "$out/trial"
patch="$PWD/tools/classic_ai/pilots/second_playtest/idle_training.patch"
(cd "$out/trial/data/ai" && git apply "$patch")
python3 -I tools/classic_ai/local_bank.py "$out/check" --random-civ \
    --incumbent "$out/old/data/ai/classic_lua" \
    --control "$out/base/data/ai/classic_lua" \
    --candidate "$out/trial/data/ai/classic_lua" --jobs 3 --seconds 9000 \
    --seeds 266 268 270 267 274 275 276
```
