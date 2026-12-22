# Lane rust-paths1: typed handles in the path search and combat

Goal: in `ee_sim`'s `astar/`, `combat/`, `formations/`, `geom/` (without `collision.rs`, `graphic_store.rs` and `model_library.rs`), `terrain/` and `rmap/`, units, players, groups, classes and areas are named by the typed handles and ids of `ids.rs`, with `Option` for none, instead of `u64` or `usize` where 0 or -1 means none. The form and the recipe are in [typed-handles.md](typed-handles.md), "Units: `UnitHandle`".

Base: `d4fec742cd`.

## Counts

Run from the repository root. The first pattern is every name that can be one of these objects, the second only units:

```
P='\b(\w+_)?(unit|player|goal|group|class|target|attacker|victim|walker|patient|healer|shooter|launcher|caster|source|handle|contact|owner|area|sector|sub|town|herd|forest|continent)s?\d?: *&?(mut )?(\[|Vec<|Option<|&\[)*(u64|usize)\b'
U='\b(\w+_)?(unit|walker|target|attacker|victim|contact)s?\d?: *&?(mut )?(\[|Vec<|Option<|&\[)*(u64|usize)\b'
git grep -hP "$P" <commit> -- crates/ee_sim/src/astar | wc -l
```

| Directory | All before | All now | Units before | Units now |
| --- | ---: | ---: | ---: | ---: |
| `astar` | 249 | 12 | 122 | 0 |
| `combat` | 362 | 1 | 326 | 0 |
| `formations` | 6 | 6 | 6 | 6 |
| `geom` | 16 | 17 | 1 | 1 |
| `rmap` | 9 | 9 | 2 | 2 |
| `terrain` | 0 | 0 | 0 | 0 |

The one left in `combat` is a test helper's player number. What is left in `astar` is the keys of searches and requests, which are none of these objects, and two test helpers that make a handle from a number.

## Done

1. The path search names units by `UnitHandle` and active groups by `GroupId`. The callers in `units/`, `cp/`, `tech/`, `ai/` and `app/` still hold `u64` and convert in the call.

2. The path search names areas by `AreaHandle`, `HerdHandle` and `TownHandle`, and by `AreaRef` where it can be any of the three. The tables, the neighbour lists and the graph search hold `Option<AreaHandle>`. The callers in `units/`, `cp/`, `scenario/` and `app/` convert in the call, except where a whole function only handles pathing areas (the storm's terrain, the terrain archive, the AI's area reader): those are typed.

3. `combat/` names units by `UnitHandle`, players by `PlayerHandle` and upgrades by `StatsHandle`. `EeCombatHandle` (a `u64` that could be any of these) is gone. An attack or heal goal used to hold the saved ids of its units in the handle fields between the load and `RepairPointers`. The ids are now in a field of their own, `saved`, and the handles are `None` until the repair. Where a missing record and a record that names no unit are two different answers (`stored_complex`, the player of `is_seen_by`), the type is `Option<Option<_>>`. The callers in `units/`, `cp/`, `scenario/`, `tech/`, `ai/` and `ee_game` convert in the call.

## Next

4. `formations/`, `rmap/`, `geom/`.
