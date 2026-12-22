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
each row's models, tag points and scan points. Nothing in the game reads it yet.

- It is built from the models the table load decodes anyway, through the renderer's lookup
  (`openformats::find::GraphicDefinitions`), so a mod's model wins in both.
- Its ids come from the sorted keys, not from the order of decoding: a test builds it twice, with the rows decoded in a
  different order, and compares.
- Within one row a model takes the frames of the first animation that names it, as the media load does.
- Tests compare it with what each row's first use loads. With `EE_DATA_ROOT` set, one does so for the installed table:
  991 rows, 1,150 models.
