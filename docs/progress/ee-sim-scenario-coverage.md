# Standalone campaign effect coverage

## Standalone dispatch through round 202

All 5,314 linked effects have a selector path across the 26 files below.
The final 71 entries comprise 38 cinematic starts, seven immediate spells
and 26 object tasks. Five area leprosy actions, one object leprosy and
one object plague use installed spell classes. Object orders include
24 normal tasks, one load and one location spell aimed at an object.
That last case prepares the group and skips the cast, matching live play.

This measures dispatch before validation. It cannot establish campaign
completion. An eligible selector can still require unavailable unit state,
terrain, placement, ownership or spell data. The tables below retain the
original audit for comparison. Recount the static candidates separately
from executing the live scenarios.

All 26 scenarios reference **unit creation**. Ownership transfer has
references in 19 scenarios. These actions need roster registration,
placement and lifecycle changes in the installed world so subsequent
triggers see the right units.

## Creation since the audit

The [standalone executor](../../crates/ee_sim/src/scenario/create.rs) now
recognizes the selector shapes of **598 linked effects** across the
26 scenarios. Of these, 591 can request a spawn, six select the built-in
None object and one searches an empty set of tiles. The recount below
checks scenario records and class
definitions. Whether a spawn succeeds depends on the installed world.

| Search and owner | Linked effects | Required inputs |
| --- | ---: | --- |
| Fixed seat in a rectangle, single-tile units and ambient markers | 517 | Includes ten spacecraft and 113 flags or flares |
| Fixed seat in a rectangle, blocking buildings | 17 | Supported class, footprint, technology, terrain and path state |
| Fixed seat in a rectangle, exact Range+ | 4 | Catapults in Crossing the Rubicon |
| Nature in a rectangle | 2 | Tigers with a registered seat 0 |
| Nature resources in a rectangle | 6 | Three stone mines, one gold mine and two forage bush effects |
| Stored selection in a rectangle | 2 | Single-owner land units in A New Dynasty |
| Random human in a rectangle | 1 | A flare with all potential human owners ready |
| Fixed seat on a continent | 25 | Installed or supplied continent grid and sparse area |
| Fixed seat within sight of an object | 7 | Saved selection with a live source and sight radius |
| Fixed seat adjacent to an object | 9 | Four saved selections and five rebuilt selections |
| Fixed seat in Off Map | 1 | Five howitzers in Operation Watchtower |
| No area or proximity filter | 1 | Horde Flare in Soldiers for Rome, no placement candidates |
| Built-in None object | 6 | Empty selection, no count draw |

Registration checks the player, upgrades, citizen technology, pending list
and saved IDs before the count draw. A random owner must have capacity
for the full count at every eligible seat. A placed unit with an exact
Range+ value still draws its amount. The live unit change leaves this
class attribute unchanged.

A space-map aircraft needs a non-space region for a planet search near
land. Airplanes and planet fighters also require a valid air traffic
controller. The construction checks include the terrain fringe probed
before the far corner of a building. The Temple of Zeus requires its
wonder technology and healing set. Blocking construction supports plain
terrain or a complete session-owned path graph with valid sector bounds,
next path ID, continent grid and subsector grid. Graph repair runs in the
usual deferred path-manager phase.

Near-object searches use the same candidate shuffle and open-corner rules
as live placement. They check the possible source tiles before drawing a
count. A rebuilt selection can anchor a single spawn. Multiple spawns
require a fixed selection so the first creation cannot expand the search.
Missing or dead members retain the previous source's tile list.

Mines and bushes use the simple unit constructor. All three stone
placements set an exact amount of 2,000 after the initial resource copy.
Trees and other resources remain outside this path.

Both copy selections list the same 68 saved IDs for player 2. Static
counts check the owner and rectangle. At execution, each live member
must be a single-tile land unit with its class and owner installed.
The executor skips dead members and retired IDs, rejects unissued IDs
that a spawn might allocate mid-loop and requires at least one live
member. Copies leave the original selection intact.

The [manager reset](../../crates/ee_sim/src/scenario/lists.rs) restores
object 0 (None) and area 0 (Off Map) before loading file entries. An
off-map land spawn retains its roster ID and chain node without occupying
a map tile. The flare
with neither search filter still makes the normal count and class
choices. Missing records remain errors.

## Ownership transfer

Of the 187 linked owner changes, 168 use a stored selection with a fixed
destination player. The executor also checks every possible member of
a rebuilt selection before shuffling. Unit types and transfer eligibility
depend on runtime state. The standalone executor accepts single-part land units
(category 5) that keep their class, are on the map, have no passengers,
and have the required player groups, roster and upgrade data.

Nonblocking stationary ambient markers can also transfer. The initial
unit lists identify 51 linked transfers selecting only flares 476 and
477. Tooth and Nail accounts for 36, Operation Watchtower and The Breaking
Point seven each, and Eye of God one. Eight transfers return the flares to
their initial owners and depend on an earlier transfer. The recount below
uses trigger records only. These marker counts require joining saved unit
IDs to the scenario unit headers.

Transfer creates a replacement and scales health against the two player
upgrades. The original saved ID remains in the scenario until the physics
flush. A standalone tick supplies the round's manager to that flush so only
its objects receive the replacement ID. Callers executing isolated effects
must finish the same phase with `app::active::flush_scenario`.

## Chat, flares and fades

All 359 linked chat actions target player 1 and have a positive duration.
The executor expands tokens before choosing recipients. Only the local
recipient gets a chat log line or an immediate display request. Dialogue
still needs a speaker object and queues messages separately.

Of 123 linked player flares in 19 scenarios, 74 use an area center and
49 use the first surviving unit of a selected object. A carried unit uses
its container's location. Each recipient needs a player event list and
an installed map. Only the local player gets the sound and ping outputs.
These events are separate from unit creation for flare markers.

The 31 linked player fades use a three-second transition. Fade-out only
applies during a cinematic. An exit restores visibility immediately.
The standalone driver emits these requests for the caller to present.

## Scripted camera

All 26 scenarios reference scripted camera actions. Among 307 linked
actions, 287 use object selectors at both ends, 19 specify one area and
one object, and one specifies two areas. Of the object pairs, 192 select
the same nonzero object at both ends. The evaluated members determine
whether those actions start a key path or perform a regular camera move.

The standalone driver emits ordered camera commands only for the local
recipient. A move supplies saved unit IDs for tracked targets and points
at the center of area tiles with the installed terrain height. A path
supplies saved IDs and durations in selection order. The game reads the
camera offset and unit transforms when presenting each key. The game consumes synchronous camera save and restore requests
and supplies path progress when recording a capture.

## Scripted graphics

The 80 linked graphics actions in 13 scenarios use 25 rows of
`data/db/dbgfxeffects.csv`. Of the 31 rectangle placements, 17 request
rain or snow and consume the original tile order. The other 14 shuffle
the tiles before picking a placement. The 49 object placements evaluate
a scenario selection before projecting effects on individual units.

Standalone runs need the graphic effect catalog to choose the correct
path, even when no presentation sink is connected. An absent row in an
installed catalog skips the action. A missing catalog, unavailable map
for an active area, missing continent manager for a continent area, or
unsupported selection rejects the action before loading media or drawing.
The standalone store keeps the same tile cache and random stream as a
connected run. Session-local graphic and unit handles are delivered only
to a synchronous sink.

## Area patrols

Of 47 linked area tasks missing from the baseline, 41 send a group on
patrol. All 41 use rectangular destinations across six scenarios. Of
these, 39 use a stored map selection. The other two need object evaluation.

The installed path uses the ordinary group planner. Before the area draw,
it checks the leader candidates and each seat's capacity for two new
PathPoint units, including the roster, technology tree, class 223 and
its upgrade. The route joins the leader's starting tile to the selected
destination and uses the existing player patrol list. A destination on
the starting tile can close the loop without creating a second point.
Patrol toward an object requires a separate target validation path and
has no linked examples in this sample.

## Area unload orders

The remaining six linked area tasks request unloading in four scenarios.
Four destinations use rectangles and two use continents. A loaded land
transport needs an installed path manager to check that its destination
shares its continent. Missing terrain is rejected before the area draw.
The transport receives the normal unload goal if the tile is suitable and
the normal forced movement fallback otherwise. Loaded ships, aircraft,
space transports and fortresses still require separate validation.

## Linked conditions and action gaps at `a385564bf0`

The 26 scenarios reference **1,427 distinct nonzero condition indices**
when counted separately in each file. All use selectors shared with the
live evaluator. These comprise 995 object tests, 286 trigger checks, 138
player attribute checks, four technology checks and four game checks.
All 26 files also reference the built-in Always True condition at index zero.

Of the object tests, 158 reference an object with proximity checks, 72
reference a continent area, 20 specify a parent and 11 test visibility.
These groups overlap. They measure direct references, excluding further
dependencies through parent or nearby objects. One player attribute check
references the population limit. Missing terrain, population rules or
cyclic object dependencies can still make a condition unavailable.

Scenario geography reads explicit round inputs first. An installed
standalone path manager can supply continent data when the caller omits
that input. This requires standalone physics to be configured, so staging
a map during a game load does not activate this path.

After adding area orders, the baseline gaps with no standalone selector
path account for 78 linked effects. These are 38 cinematic starts, 26
object tasks, seven immediate calamities, six instant turns and one
invalid attribute. The other 5,236 have a dispatch path before validation.
Many creation, conversion and transport cases still depend on specific
class data or placement modes. This count cannot predict campaign success.

## Timed cinematic starts

All 38 linked Game 4 effects in the snapshot above now have a standalone
dispatch path. The first start records the scenario time and previous
speed. It clears the viewed unit, active selection and replicated selection
for each non-Gaia player, leaving saved groups intact. Empty uninitialized
seats require no group mutation. A partial pair of selection groups is
rejected before entry. Camera save, latency, sound, message, control and
letterbox cues are outputs. A renderer is optional.

Each start sets speed by multiplying the script's hour field by 0.1 and
then adding 0.1 in single precision. Repeated starts preserve the first
start time and original speed. Linked requests range from 0.1 to 2.7.
An immediate call outside a round requires an initialized standalone clock.
The scheduler keeps the current tick's original duration while filtering
later effects in the same scan using the new cinematic state.

The existing end path delays non-cinematic timers by elapsed scene time
plus three seconds. The round restores speed when it consumes the exit,
after processing the last cinematic tick. Standalone checkpoints with
a saved speed use EERN version 3 to retain that speed, the start time
and any pending exit alongside the dialog sequence. When a timer has
already run or been canceled and awaits removal at the next trigger scan,
EERN version 4 records the consumed flags in queue order. This preserves
an interrupted scene without replaying canceled effects. Other rounds
retain the prior version 1 or 2 encoding. The game save format is unchanged.

## Turns and unset attributes at round 201

Six linked instant turns in four scenarios now use terrain placement.
The standalone executor checks the terrain and rejects cross-tile changes
before mutating the unit. Carrier Strike effect 42 sends action 8 with
attribute 0xffffffff, mode 2 and amount 200 to selection 10, the six
88 mm AA guns. The live unsigned comparison sends the unset attribute
through the class path. It leaves health unchanged and records one pending
change per selected player and class. The [object test](../../crates/ee_sim/tests/standalone_object_effects.rs)
checks both consequences. These seven handlers bring the round 201
snapshot to 5,243 of 5,314 linked effects before validation.

## Dispatch snapshot at `21fd7d6a66`

The tables and recount script below preserve the 2026-12-17 baseline,
before the changes described above. They count those actions as missing.

The sample contains six scenarios each from AOCPacific, AOCRoman and AOCAsian
and eight from EELearningCampaign. These are the original scenarios extracted
by [scenario_check.py](../../tools/scenario_check.py). The corrupt fixture and
repeat launches are excluded. Every scenario manager parsed to the end of
its chunk.

* **Defined** counts every entry in the saved effects list. The engine adds a
  built-in no-op at index zero when loading.
* **Linked** counts distinct, nonzero effect indices referenced by triggers
  within each file. A loop, a second trigger or a later invocation adds no
  weight. Disabled and unreachable triggers still contribute their references.
* **Recognized** means the action and its numeric selectors have a path through
  [offline_effect.rs](../../crates/ee_sim/src/scenario/offline_effect.rs).
  This is an upper bound before checking actual roster, unit, map, technology,
  population, media and trigger dependencies. It includes deliberate no-ops.

| Effect family | Defined | Recognized | Linked | Recognized among linked |
| --- | ---: | ---: | ---: | ---: |
| Object | 2,925 | 1,777 | 2,377 | 1,512 |
| Player | 1,142 | 545 | 921 | 460 |
| Trigger | 715 | 715 | 588 | 588 |
| Media | 1,291 | 877 | 1,160 | 801 |
| Game | 199 | 65 | 183 | 58 |
| AI | 105 | 105 | 85 | 85 |
| **Total** | **6,377** | **4,084** | **5,314** | **3,504** |

These counts measure dispatch coverage. They cannot establish that a campaign
will run to completion, that every referenced action executes, or that the
standalone result matches the game. The game-hosted scenario check uses a
different environment. No standalone campaign completion is claimed here.

## Missing action forms

| Family and selector | Defined | Linked | Scenarios with a link |
| --- | ---: | ---: | ---: |
| Object 0, create units | 834 | 598 | 26 |
| Object 9, change ownership | 214 | 187 | 19 |
| Object 6, patrol or unload at an area | 49 | 47 | 10 |
| Object 5, tasks other than attack-move toward an object | 42 | 26 | 11 |
| Game 4, begin cinematic and change speed | 41 | 38 | 26 |
| Game 2, immediate calamity | 8 | 7 | 3 |
| Object 11, turn immediately and settle on terrain | 8 | 6 | 4 |
| Object 8, attribute 0xffffffff | 1 | 1 | 1 |
| Player 1, 7, 8 or 11, camera, fades or flare | 597 | 461 | 26 |
| Media 3, chat | 414 | 359 | 26 |
| Game 3, graphic effect | 85 | 80 | 13 |

The invalid attribute is in Carrier Strike, in the effect named
`Decrease HP 88mm AA guns1`. Investigate its live behavior before assigning
a meaning to the sentinel. Starting a cinematic also changes simulation
state and speed. Camera movements and screen fades can remain presentation
outputs, but the scenario still needs deterministic timing and any required
acknowledgments.

## Existing paths and limitations

* Of the task definitions, 365 move to an area, 218 attack-move to an area
  and 294 attack-move toward an object. Together these account for 741
  linked effects. The [task executor](../../crates/ee_sim/src/scenario/task.rs)
  uses the ordinary group planner. It requires an installed map, live
  on-map movers with class, stats, owner, group lists and a primary goal
  queue, and supported selections. Continent areas require continent data.
  Aircraft, carried sources and off-map placement remain outside this path.
* Explore, stop, town patrol and gradual facing add 44 definitions, 40 linked.
  Town patrol follows an existing route and needs the owner's town lists.
  It does not construct new patrol points. Gradual facing creates a turn goal
  using the current position after old goals have cleared.
* The [AI military target and group effects](../../crates/ee_sim/src/scenario/effect_ai.rs)
  are inert in both executors. They account for 53 definitions, 42 linked.
  Lua AI receives no new military orders from those actions.
* Object evaluation may require terrain, parent selections or installed
  upgrades. Dialogue expansion may evaluate objects and population conditions.
  A recognized media action does not imply audio playback or a rendered UI.
* Focused regression suites include
  [object effects](../../crates/ee_sim/tests/standalone_object_effects.rs),
  [scenario actions](../../crates/ee_sim/tests/standalone_scenario_actions.rs)
  and [triggers and map queries](../../crates/ee_sim/tests/standalone_scenario.rs).

## Recounting

Use the campaign directories under `build/scenario_check/scenarios` after
extraction. The sample fingerprint is
`7e6d635847e110c100169d8b02bdee6242f944e8b8a77f5e62a44f2a38c21509`.
It is SHA-256 over the concatenated binary SHA-256 digests of the files in
sorted relative path order. The following script counts from the repository
root with the same parser as the scenario harness. Review the selector rules
against the executor whenever coverage changes. The separate candidate
counts use the original object and area index offsets and the unit table.

```python
from collections import Counter
from pathlib import Path
import csv
import sys

sys.path.insert(0, "tools/harness")
import synth_scenario as scenario

def gap(e):
    kind = e["mType"]
    if kind == 1:
        action = e["mObjectAction"]
        if action in (0, 9):
            return "create" if action == 0 else "owner"
        if action == 5 and e["mTaskAction"] != 2:
            return "object task"
        if action == 6 and e["mTaskAction"] not in (0, 2):
            return "area task"
        if action == 11 and e["mUsesPercent"]:
            return "instant turn"
        if action == 8 and e["mAttribute"] == 0xffffffff:
            return "invalid attribute"
    if kind == 2 and e["mPlayerAction"] in (1, 7, 8, 11):
        return "camera/fade/flare"
    if kind == 4 and e["mMediaAction"] == 3:
        return "chat"
    if kind == 5 and e["mGameAction"] in (2, 3, 4):
        return ("calamity", "graphic", "cinematic")[e["mGameAction"] - 2]
    return "recognized"

with open("data/db/dbobjects.csv") as table:
    classes = {int(row["row"]): row for row in csv.DictReader(line for line in table if not line.startswith("#"))}

with open("data/db/dbgfxeffects.csv") as table:
    graphic_kinds = {int(r["row"]): int(r["mKind"]) for r in csv.DictReader(line for line in table if not line.startswith("#"))}

def creation_candidate(sm, index):
    if index == 0:
        return "none"
    if not 1 <= index <= len(sm["objects"]):
        return "missing object"
    obj = sm["objects"][index - 1]
    if obj["mIsSelectOnMap"] or (obj["mUnits"] and not obj["mIsDynamic"]):
        owners = {unit >> 24 for unit in obj["mUnits"]}
        area = obj["mArea"] - 2
        if (obj["mIsSelectOnMap"] and not obj["mParent"] and not obj["mHasAttributeCheck"]
                and obj["mInAreaCheck"] == 1 and not obj["mNearCheck"] and len(owners) == 1
                and 0 <= area < len(sm["areas"]) and not sm["areas"][area]["mSelectMode"]):
            return "rectangle copies"
        return "other copy"
    if not obj["mClass"] or obj["mParent"] or obj["mMinCount"] > obj["mMaxCount"]:
        return "other selector"
    row = classes[obj["mClass"]]
    category, size = int(row["mCategory"]), int(row["mTileSize"])
    land = category in (5, 6, 13, 16, 23) and size == 1
    owner = obj["mOwner"]
    nature = owner == 0 and land and row["mFamily"] == "animal"
    human = owner == 1 and category == 2 and row["mFamily"] == "ambient" and size == 1
    resource = (owner == 0 and category == 1 and size == 1 and row["mFamily"] == "resource"
                and obj["mClass"] in (38, 50, 55))
    if owner < 7 and not (nature or human or resource):
        return "other owner"
    exact = (obj["mHasAttributeCheck"] == 1 and not obj["mIsAttributePercent"]
             and obj["mAttributeMin"] == obj["mAttributeMax"] <= 0x7fffffff)
    exact_range = exact and obj["mAttribute"] == 36 and not resource
    exact_stone = exact and obj["mAttribute"] == 2 and resource and obj["mClass"] == 38
    if obj["mHasAttributeCheck"] and not (exact_range or exact_stone):
        return "attribute"
    if obj["mNearCheck"]:
        near = obj["mNearObject"]
        if land and obj["mNearCheck"] == 1 and not obj["mInAreaCheck"] and 1 <= near <= len(sm["objects"]):
            anchor = sm["objects"][near - 1]
            if not (anchor["mParent"] or anchor["mNearCheck"]) and (anchor["mIsSelectOnMap"] or obj["mMaxCount"] <= 1):
                return {0: "near sight", 2: "near adjacent"}.get(obj["mNearMode"], "other near")
        return "other near"
    if obj["mArea"] == 0:
        if obj["mInAreaCheck"] == 1 and land:
            return "off-map land"
        if not obj["mInAreaCheck"] and category == 2 and row["mFamily"] == "ambient":
            return "empty search"
    area = obj["mArea"] - 2
    if obj["mInAreaCheck"] != 1 or not 0 <= area < len(sm["areas"]):
        return "missing area"
    region = sm["areas"][area]
    if min(region["ax"], region["ay"]) < 0:
        return "off map"
    if region["mSelectMode"]:
        return "continent" if land and region["mSelectMode"] == 1 else "other area"
    if resource:
        return "rectangle resource"
    if category == 2 and row["mFamily"] != "ambient":
        footprints = {34: 2, 35: 2, 36: 2, 54: 2, 62: 2, 63: 2, 64: 2, 69: 2, 245: 4, 462: 1, 830: 1}
        return "rectangle building" if footprints.get(obj["mClass"]) == size else "other building"
    if size == 1 and category in (2, 3, 4, 5, 6, 7, 13, 16, 17, 18, 23, 31, 33, 34):
        if exact_range:
            return "rectangle range"
        if nature:
            return "rectangle nature"
        return "rectangle human" if human else "rectangle"
    return "other class"

graphic_rows = set()
def candidates(sm, linked):
    for e in linked:
        if e["mType"] == 1 and e["mObjectAction"] == 6 and e["mTaskAction"] == 4:
            assert 2 <= e["mTaskArea"] < len(sm["areas"]) + 2
            yield "area unload"
            yield "unload mode " + str(sm["areas"][e["mTaskArea"] - 2]["mSelectMode"])
        if e["mType"] == 1 and e["mObjectAction"] == 6 and e["mTaskAction"] == 1:
            assert 2 <= e["mTaskArea"] < len(sm["areas"]) + 2
            assert not sm["areas"][e["mTaskArea"] - 2]["mSelectMode"]
            yield "area patrol"
            if sm["objects"][e["mObject"] - 1]["mIsSelectOnMap"]:
                yield "stored area patrol"
        if e["mType"] == 5 and e["mGameAction"] == 3:
            graphic_rows.add(e["mPlacedEffect"])
            kind = graphic_kinds[e["mPlacedEffect"]]
            if e["mUsesPlaceArea"]:
                assert 2 <= e["mPlaceArea"] < len(sm["areas"]) + 2
                assert not sm["areas"][e["mPlaceArea"] - 2]["mSelectMode"]
                yield "weather graphic" if kind in (42, 61) else "placed graphic"
            else:
                yield "pair graphic" if kind in (0x21, 0x26, 0x16, 0x14, 0x2d) else "unit graphic"
        if e["mType"] == 2 and e["mPlayerAction"] == 1:
            yield "camera"
            areas = int(e["mUsesLocationArea"]) + int(e["mUsesTargetArea"])
            yield f"camera with {areas} area endpoints"
            if not areas and e["mLocationObject"] and e["mLocationObject"] == e["mTargetObject"]:
                yield "same object camera"
        if e["mType"] == 2 and e["mPlayerAction"] == 11:
            yield "flare"
            yield "area flare" if e["mUsesLocationArea"] else "object flare"
        if e["mType"] == 2 and e["mPlayerAction"] in (7, 8):
            yield "fade"
        if e["mType"] == 4 and e["mMediaAction"] == 3:
            yield "timed seat 1 chat" if e["mMessagePlayer"] == 7 and e["mDuration"] else "other chat"
        action = gap(e)
        if action == "owner" and 1 <= e["mObject"] <= len(sm["objects"]):
            obj = sm["objects"][e["mObject"] - 1]
            stored = obj["mIsSelectOnMap"] or (obj["mUnits"] and not obj["mIsDynamic"])
            if stored and e["mNewOwner"] >= 7:
                yield "stored transfer"
        if action == "create":
            shape = creation_candidate(sm, e["mObject"])
            yield "creation " + shape
            if shape in ("none", "empty search"):
                yield "no spawn"
            if shape.startswith("rectangle") or shape in ("continent", "near sight", "near adjacent", "off-map land"):
                yield "spawn candidate"
                if shape.startswith("rectangle"):
                    yield "rectangle"
                    if shape == "rectangle copies":
                        continue
                    row = classes[sm["objects"][e["mObject"] - 1]["mClass"]]
                    yield "category " + row["mCategory"]

cinematic_hours = Counter()
condition_kinds = Counter()
dependencies = Counter()
gaps_at_a385564bf0 = Counter()
eligible = Counter()
scenarios = Counter()
counts = Counter()
files = Counter()
root = Path("build/scenario_check/scenarios")
for campaign in ("AOCPacific", "AOCRoman", "AOCAsian", "EELearningCampaign"):
    for path in (root / campaign).glob("*.scn"):
        chunk = next(c[3] for c in scenario.split_file(path.read_bytes())[1] if c[2] == 6)
        data = scenario.savefile.explode(chunk[12:]) if chunk[:4] == b"PK01" else chunk
        sm = scenario.parse_sm(data)
        assert sm["_end"] == len(data)
        definitions = sm["effects"]
        refs = {i for t in sm["triggers"] for _, _, i in t["effs"] if i}
        linked = [definitions[i - 1] for i in refs]
        cinematic_hours.update(e["mDaylightHour"] for e in linked if gap(e) == "cinematic")
        gaps_at_a385564bf0.update(gap(e) for e in linked if gap(e) in {
            "cinematic", "object task", "calamity", "instant turn", "invalid attribute"
        })
        checks = {i for t in sm["triggers"] for _, _, i in t["conds"]}
        assert 0 in checks
        for i in checks - {0}:
            c = sm["conditions"][i - 1]
            condition_kinds[c["mType"]] += 1
            if c["mType"] == 1:
                assert c["mObjectIndex"] > 0
                o = sm["objects"][c["mObjectIndex"] - 1]
                dependencies["near"] += bool(o["mNearCheck"])
                dependencies["parent"] += bool(o["mParent"])
                dependencies["visible"] += bool(o["mVisibleByCheck"])
                dependencies["continent"] += bool(o["mInAreaCheck"] and o["mArea"] >= 2
                    and sm["areas"][o["mArea"] - 2]["mSelectMode"] == 1)
            if c["mType"] == 2:
                dependencies["population"] += bool(c["mAttribute"] == 8
                    or (c["mUsesPlayerAttribute"] and c["mOtherAttribute"] == 8))
        selected = Counter(candidates(sm, linked))
        eligible.update(selected)
        scenarios.update(selected.keys())
        files.update(set(map(gap, linked)))
        for label, records in (("defined", definitions), ("linked", linked)):
            counts.update((label, e["mType"], gap(e)) for e in records)
print("linked", sum(v for (label, _, _), v in counts.items() if label == "linked"))
print(sorted(counts.items()), files)
print(eligible, scenarios, len(graphic_rows))
print(condition_kinds, dependencies, gaps_at_a385564bf0, cinematic_hours)
```
