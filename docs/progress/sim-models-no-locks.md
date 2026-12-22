# The simulation's models without locks

`crates/ee_sim/src/geom/{collision,graphic_store,model_library}.rs` hold the last locks of `ee_sim`: the models load on
demand from other threads, so every read of one takes a lock. The plan: a catalog of every model the graphic table
names, built once when the table loads and never changed, which the `World` holds behind an `Arc`.

## Slice 1: a farm's meshes belong to the farm

A farm's ground and crops were the only models made during a game, so they alone kept the collision store changing.
They are now one immutable `geom::farm::FieldMesh`, replaced whole at each sway and held by the farm's unit
(`UnitPhysicalModel::built`).

- The simulation decides when the field ends. `FarmGeometry::end` clears the unit's link under `&mut World`: when the
  effect's last reference goes, and when a farm is rebuilt. The unit keeps its volumes and has no triangles.
- The link is not a `Weak`. The picker keeps the mesh of its frame, and a weak link would then upgrade for as long as
  that frame lives: what a shot hits would depend on frame timing.
- Fixed with it: an effect retired while still queued for drawing kept its field in the simulation until the renderer
  cleared the queue.

## Slice 2: the catalog

`geom::catalog::ModelCatalog` holds each model the graphic table names, once per name and list of shared frames, and
each row's models, tag points and scan points.

- It is built from the models the table load decodes anyway, through the renderer's lookup
  (`openformats::find::GraphicDefinitions`), so a mod's model wins in both.
- Its ids come from the sorted keys, not from the order of decoding: a test builds it twice, with the rows decoded in a
  different order, and compares.
- Within one row a model takes the frames of the first animation that names it, as the media load does.
- Tests compare it with what each row's first use loads. With `EE_DATA_ROOT` set, one does so for the installed table:
  991 rows, 1,150 models.

## Slice 3: the simulation reads the catalog

- **Each row has its own shared frames.** A model file can be named by several rows, each with its own list of the
  frames that animations share. The caches knew a model by its name alone, so the list of the row loaded first counted
  for all of them. A model is now keyed by its name and list (`ModelKey`), in the renderer and in the simulation, so
  what is drawn and what is hit are the same frames.
- **The simulation's models are always there.** Before, a row had tag points, radii and triangles only while its media
  was loaded, so a rule could depend on what the renderer happened to hold.
- **`GraphicTable` is immutable.** A row holds its definition, its geometry and its models, and `ee_sim` takes no lock
  to read them. The textures, meshes and use counts belong to the renderer (`ee_render::gfx::gobj_media::GraphicMedia`).
  They travel with the row as `Box<dyn RowMedia>`, which the simulation never opens.
- **One table per tick.** The `World` holds the `Arc<GraphicTable>` its ticks read. A load appends its table to the
  session's `GraphicLibrary` and gives it to the `World` (`World::install_graphics`), which asserts that the `World` has
  neither a map nor a unit. Tests: `a_table_is_added_only_while_no_match_is_in_the_world`,
  `the_keys_of_a_table_follow_every_earlier_one`.
- The renderer reads the library's newest table. A queued drawing keeps its own row, and a row's media is released when
  only the library still holds the row.
- Appended tables stay until the session ends. A session loads its table at the start and empties it at the end.

`tools/port/sim_locks.py`: from 30 names in 6 files to 11 in 3. None of the model files has a lock.
