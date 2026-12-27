# Game 6 and the first shared Classic dispatch policy

The human played against Red and Yellow on Continental, medium size,
seed 472394349. The game log spans 11,187 game seconds. It records specific
orders and hits. A name at the head of a multi-unit order identifies one
participant. Proximity or a roster hash by itself cannot establish that
all nearby casualties were obeying that order. Keep the raw log and chat private.

## Where Classic got stuck

* Red and Yellow lost 116 and 407 land citizens to the human at positive map
  coordinates. Yellow issued **34 accepted individual gathers** to mine 34
  at (74,61) in 133 seconds starting at 8,795.6 s. For 32 workers killed
  by the human over the next three minutes, this mine was the last named
  gather. Several mine reports showed zero assigned there. In the simulator
  a trip with a temporary move goal hid the underlying assignment. Six
  workers walking to the same resource could look like zero. The
  [worker fixture](../../tools/classic_ai/battles/worker_dispatch.py)
  checks six reservations through eight traveling observations, then a
  transfer and a stop leaving four on gold and one on stone. Native
  counts follow the active gather goal. Classic reconciles accepted
  orders with a per-worker snapshot, including a change of job in the
  same decision step.
* Yellow tried to build 18 wall pieces from (97,79) through (114,79)
  beside a hostile tower at (96,82). The order went out at 5,264.2 s.
  The first builder died at 5,330.3 s. Eleven foundations still had one
  hit point at cleanup. Twelve citizens died building in the surrounding
  rectangle before 7,528.3 s. Three can be tied directly to this line.
  The new plan checks the **whole line**, including fallback placements.
  Every forward tile beyond the 16-tile core needs two armed soldiers
  at least half healthy within ten tiles, an acceptable approach and a
  safe work site. A queue or a transported unit supplies no cover.
  Classic gives up exposed plans after 60 seconds or any plan without
  construction progress for 180 seconds. It cancels only untouched,
  nonpending foundations, bounds refused cancellations and avoids
  retired tiles for three minutes. Started walls stay in place.
* A hit on a building could attract repeated repair, builder or
  garrison orders. At (106,51) all 62 observed single-unit entries
  came within 20 seconds of a hit. They involved 26 distinct workers.
  At (68,36) 17 distinct workers received 18 orders and all died.
  Classic now checks the approach and the destination, looks for an
  alternative and keeps a bounded memory of losses on a work trip.
  Nearby safe jobs remain available. It avoids duplicate garrison
  requests and will skip an exposed entrance without waiting for the
  building to take a hit.
* Red sent five defenders to (97,78) by the tower at (96,82).
  All five died. In 19 Yellow siege responses starting at 9,060 s,
  15 were single-unit sorties. Eight of the nine identified soldiers
  died to grenadiers and landed one hit between them. Small groups
  without siege now avoid remote towers. Against a screened battery
  Classic looks for a close shot or a mounted pair.
* From 8,850 through 9,200 s, 23 Yellow musketeers took 224 hits
  for 7,475 damage, returned four hits for 147 and all died. Another
  28 halberdiers died to grenadiers or musketeers without landing a
  hit. The guard checks immediate firing distance and support in reach
  before committing into a much larger firing line. The 40-on-19
  regression reduces the initial rush from 26 to two already in range.
  Cavalry retain a separate response.
* From 7,429 through 8,645 s Yellow trained 78 pikemen and zero
  arquebusiers. Ordinary replacements now consider available infantry
  of the current age. Specialized siege escorts can still prefer
  anti-cavalry units. Red spent the last of its food on an emissary
  with ordinary infantry unaffordable. Yellow made 12 priests and
  four prophets and cast no spells. The support budget keeps one
  converter for an established ground force, reserves food for workers
  and soldiers and avoids prophets without a usable spell plan.
* The shoreline case at (93,84) had a single exit at (94,84).
  A diagonal could request a blocked route past it. The corrected
  search recovered 18 of 21 recorded destinations on the reconstructed
  terrain. Three straight routes had no alternative when the sole exit
  was occupied. The adjacent airports around (104,58) and (104,56)
  exposed an interior seam that could count as a work position.
  Builders now search the full external perimeter. The placement tests
  cover four orientations, 64 interior positions and 96 openings.
  See also [the fishing boat retry](GAME_6_FISHING.md). These are
  reproductions of specific conditions. The human commands and
  transient blockers of the original game cannot be replayed from
  this log alone.

## One decision across the player

[Dispatch](../../data/ai/classic_lua/dispatch.lua) observes the step
before the army and worker systems issue orders. A hostile hit on a
citizen or building within 25 tiles, a fight in the inner 16 tiles,
or two visible hostile land combatants inside that core can raise an
alert. It expires 24 seconds after the last qualifying observation.
A soldier attacking a distant tower cannot keep the town in lockdown.

The same state gates raids, timing attacks, pushes, landings, allied
attack calls, wonder attacks and retaliations. New groups can defend,
departing land columns close to town can turn back, and a force already
fighting abroad can finish its engagement. Defensive aid is still
possible. Home crews keep working safe sites during an alarm. Classic
checks the straight approach against observed firing ranges and vetoes
unsafe final orders, including replacement crews. A move away from
the shooter is possible. A path around terrain may differ from that
straight segment.

A land group needs two tiles of progress toward its objective or
observed damage to its target within two minutes. Repeated orders and
moving back and forth do not count. A stalled attack releases its
troops and temporarily excludes the objective within six tiles for
three minutes. The list holds eight recent sites. The policy leaves
the forward wall unbuilt until the military secures it. It does not
raise an army solely to finish a wall.

## First paired games

[Raw paired measurements](results/classic_dispatch_game6.csv) use Classic
versus Classic from Prehistoric, Small Continental, Medium difficulty,
balanced personality, identical civilization settings within each pair,
no cheats, rate 44, up to 10,800 seconds. Test seat 1 on even seeds and
seat 2 on odd seeds. A pair is scored at its last common 30-second
sample. A result describes its actual ending. A cap means play was
still going at the time limit. Both seats run the same PGO simulator
with the native corrections in each comparison. These panels measure
Lua changes. They cannot isolate the native fixes.

Each entry is **mean / median** of four paired changes. Positive
military exchange means a better difference between enemy and own
military losses at list prices. Net advantage is the difference
between players in delivered resources less military, worker and
support losses. Citizen deaths here count enemy kills on land.
Standing army, buildings, age, workers and income are separate measures.
They can disagree with exchange.

| Candidate and comparator | Own citizen deaths | Enemy citizen deaths | Military exchange | Deposits | Net advantage | Standing army |
|---|---:|---:|---:|---:|---:|---:|
| Full change vs earlier Classic, high | −15 / −1 | +8.5 / +7.5 | −2,875 / +558 | −28,731 / −27,541 | −14,732 / −17,253 | −4 / −3 |
| Shared dispatch vs local fixes alone, high | −44 / +3 | +47 / +46.5 | +6,595 / +6,825 | +1,064 / −5,286 | +31,542 / +25,831 | +47 / +41 |
| Full change with wall timeout vs earlier Classic, low | −20.5 / −20 | +74.75 / +46.5 | +4,091 / +4,208 | −2,399 / −625 | −1,000 / −6,725 | +39 / +43 |
| Separate crews on nearby plots vs shared dispatch, high | +27 / +21.5 | +9.75 / −20.5 | −3,639 / −813 | +6,700 / +6,741 | −5,977 / −5,832 | −14 / +2 |
| Parallel plots only in a quiet core vs shared dispatch, high | +43.75 / +41 | −39.5 / −41.5 | −10,019 / −10,020 | −4,587 / −5,759 | −35,615 / −38,807 | −53.5 / −58.5 |

* On 2932–2935 the complete change reduced deposits on all four maps.
  Food and wood accounted for most of the difference. Ending stock
  fell by 22,632 on average. The stock difference accounts for part of
  the gap in resources used. It cannot establish why production fell.
  Seed 2935 alone lost three ages and 11 raids against earlier Classic.
  It was under alert for 71.6 minutes. Assess threats at the resource,
  army availability and how often the AI actually gets back to work.
* With all other changes fixed, turning on shared dispatch improved
  net advantage, army size, strength and epoch on **each** of the four
  maps. The difference in citizen deaths is heavily influenced by 2935,
  where the local-only policy lost at 121.7 minutes. On that pair the
  shared policy survived to the limit. The other three changes in
  own deaths were +16, −1 and +7. The overall package still needs
  economic work. Parallel farm crews alone did not solve it.
* The first four shared games had 118 alerts, 24 military releases
  for home, 13 for stalls and four abandoned wall lines. None of 103
  recorded sorties or 67 scheduled offensive groups started under an
  alert. A held check can repeat and does not count as a lost attack.
  The log audit distinguishes a group that still needs recruits from
  a launch. It cannot tell whether every launched unit ever made contact.
* On low stock 2936–2939, both policies lost 2936. The new policy won
  2937 before the cap, where the earlier policy was still playing.
  Both other pairs ran to time. These small panels share maps across
  variants. They are diagnostic and do not estimate a general win rate.

### Map check with three computer players

On the original medium map seed and high stock, three Classic players
ran for 11,200 seconds without a script error. All were still playing.
They started 36, 7 and 35 recorded sorties, respectively. There were
69 alerts and no recorded new attack during one. Red spent 77.5
minutes under alert, far longer than either opponent. The three
players released 24 stalled military jobs and three wall lines.
This run used different orders and players from the playtest.

## Reproduction

Use a checkout with the shared modules, the matching PGO `ee-sim`
and a staged retail data root. Run from the project root. For
comparison with the first high-stock policy use `0549a47e1a`.
The low-stock policy used `a174067664`. The final same-step wall
cache fix is `b0f0bf97ee`. Each run needs a new output directory.
`dispatch_panel.py` checks both script sets, configuration, map,
starting positions, civilizations, trace errors and sample clocks.

```bash
work=$(mktemp -d)
for rev in a45d2e32fc 0549a47e1a a174067664; do
    mkdir -p "$work/$rev/lib"
    git archive "$rev" 'data/ai/classic_lua/*.lua' | tar -x -C "$work/$rev" --strip-components=3
    git show "$rev:data/ai/lib/groups.lua" > "$work/$rev/lib/groups.lua"
done
cp -r "$work/0549a47e1a" "$work/local"
sed -i '/^    Dispatch.observe(view, memory, list)$/d' "$work/local/main.lua"
for variant in plots homeplots; do
    cp -r "$work/0549a47e1a" "$work/$variant"
    patch -s -p2 -d "$work/$variant" < "tools/classic_ai/pilots/recovery/dispatch_$variant.patch"
done
run_dispatch_pair() {
    python3 tools/classic_ai/dispatch_panel.py "$work/$1" "$work/$1.csv" \
        --common "$work/a45d2e32fc" --exe "$SIM" --data "$DATA" --jobs 4 \
        --resources "$2" --labels "$3" "$4" --candidate "$work/$5" "${@:6}"
}
run_dispatch_pair complete high ref central 0549a47e1a --seeds 2932 2933 2934 2935
run_dispatch_pair dispatch high local central 0549a47e1a --control "$work/local" --seeds 2932 2933 2934 2935
run_dispatch_pair low low ref fresh a174067664 --seeds 2936 2937 2938 2939
run_dispatch_pair plots high central plots plots --control "$work/0549a47e1a" --seeds 2932 2933 2934 2935
run_dispatch_pair homeplots high central homeplots homeplots --control "$work/0549a47e1a" --seeds 2932 2933 2934 2935
```

To rescore an existing run use `--report-only` with its labels,
seeds and a fresh CSV path. Use `--at-seconds` for an earlier
paired cutoff. Separate deterministic regressions cover threats,
releases, travel, the work queue, approaches, combat support and
fallback behavior. The seed 2935 smoke game reloaded at 1,310.114
and 3,230.561 seconds. Both continuations matched the uninterrupted
simulation through 3,900.495 seconds.

See [the 16-map follow-up](CLASSIC_DISPATCH.md) for order audits,
reproduction details and the changes to stalled objectives.
