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
