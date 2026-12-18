//! `extern "C"` for the scenario editor's actions whole in Rust (`editor_whole.rs`): the record an `EESEARust`
//! (`ee/EESEARust.h`) holds, made, begun, run and freed by it, and the calls of the actions' users (the rotation,
//! the trigger area's corner, the wall and gate placements). The host is `ee_screenscpp_sew` (`Scenario Editor
//! Actions/EESEARust.cpp`), its sequences composed in `editor_seax.rs`.

use ee_base::math::types::GeTransformation;

use crate::editor::editor_place::SepHost;
use crate::editor::editor_seax;
use crate::editor::editor_seax_ffi::Seax;
use crate::editor::editor_whole::{SewAction, SewActionRef, SewElevation, SewGate, SewHost, SewWall};

#[derive(Default)]
struct Host<'a>(Option<crate::gamecpp::ghost_preview::PlacementOwner>, Option<&'a crate::sim_world::WorldCell>);

impl Host<'_> {
    fn world(&self) -> Option<&crate::sim_world::WorldCell> {
        self.0.as_ref().map(|placement| placement.world).or(self.1)
    }
}

impl SepHost for Host<'_> {
    fn with_placement<R: Default>(&mut self, work: impl FnOnce(&mut Self) -> R) -> R {
        let Some(preview) = &self.0 else { return R::default() };
        let _placement = preview.preview.section.clone().lock_arc();
        work(self)
    }

    fn parts(&mut self, id: i32, out: &mut [i32], sim_world: &mut ee_sim::World) -> usize {
        editor_seax::parts(&mut Seax(self.world()), id, out, sim_world)
    }
    fn sep(
        &mut self,
        op: u32,
        p: usize,
        t: &mut GeTransformation,
        i: &mut [i32; 8],
        f: &mut [f32; 4],
        sim_world: &mut ee_sim::World,
    ) -> i32 {
        if op == crate::editor::editor_place::EE_SCREENS_SEP_GHOST_COUNT {
            return self.0.as_ref().map_or(0, |_placement| ee_sim::app::ghosts::count_in(sim_world) as i32);
        }
        if op == crate::editor::editor_place::EE_SCREENS_SEP_CLEAR_GHOSTS {
            if let Some(placement) = &self.0 {
                crate::gamecpp::world::clear_ghosts(placement.world, sim_world);
            }
            return 0;
        }
        if op == crate::editor::editor_place::EE_SCREENS_SEP_GHOST_FOR {
            let Some(preview) = &self.0 else { return 0 };
            let source = (|w: &ee_sim::World| {
                let unit = ee_sim::units::ffi::resolve_unit_in(w, i[0] as u32)?;
                let player = unit.rts.mPlayer.map_or(0, |id| w.player_handle(id));
                Some((player, w.class(unit.unit.mUnitClass?)?.fields.mUnitType))
            })(sim_world);
            if let Some((player, kind)) = source {
                ee_sim::units::ghost_make::create(
                    &mut crate::gamecpp::ghost_preview::footprint(preview.world, &preview.preview),
                    i64::from(kind),
                    player,
                    f[0],
                    true,
                    sim_world,
                );
            }
            return 0;
        }
        if let Some(r) = editor_seax::sep(&mut Seax(self.world()), op, t, i, f, sim_world) {
            return r;
        }
        crate::editor::editor_seax_ffi::host(
            self.world(),
            editor_seax::EE_SCREENS_SEAX_SEP + op,
            p,
            0,
            Some(t),
            i,
            f,
            sim_world,
        ) as i32
    }
}

impl SewHost for Host<'_> {
    fn localize(&mut self, job: &crate::editor::editor_selt::Localization, sim_world: &mut ee_sim::World) {
        crate::editor::editor_selt_ffi::run_localization(job, sim_world);
    }
    fn random_map(
        &mut self,
        players: &[i32],
        local: i32,
        style: i32,
        epoch: i32,
        size: i32,
        sim_world: &mut ee_sim::World,
    ) -> [f32; 3] {
        editor_seax::random_map(&mut Seax(self.world()), players, local, style, epoch, size, sim_world)
    }
    fn op(&mut self, op: u32, p: usize, i: &mut [i32; 8], f: &mut [f32; 4], sim_world: &mut ee_sim::World) -> i32 {
        use crate::editor::editor_whole::{EE_SCREENS_SEW_OP_CONTINENTS_BUILD, EE_SCREENS_SEW_OP_CONTINENTS_CLEAR};
        if matches!(op, EE_SCREENS_SEW_OP_CONTINENTS_CLEAR | EE_SCREENS_SEW_OP_CONTINENTS_BUILD) {
            let owner = self.1.expect("map creation runs in a world");
            let map = crate::gamecpp::records::world_rts(&sim_world.shared).mMap as usize;
            if op == EE_SCREENS_SEW_OP_CONTINENTS_CLEAR {
                crate::gamecpp::app_direct::continents_clear(owner, map, sim_world);
            } else {
                crate::gamecpp::app_direct::continents_build_regions(owner, map, sim_world);
            }
            return 0;
        }
        if let Some(r) = editor_seax::sew(&mut Seax(self.world()), op, p, i, f, sim_world) {
            return r;
        }
        crate::editor::editor_seax_ffi::host(
            self.world(),
            editor_seax::EE_SCREENS_SEAX_SEW + op,
            p,
            0,
            None,
            i,
            f,
            sim_world,
        ) as i32
    }
    fn delete(&mut self, what: crate::editor::editor_actions::SeuDelete, sim_world: &mut ee_sim::World) {
        crate::editor::editor_actions::delete_units(
            &mut crate::editor::editor_actions_ffi::Selection(self.world().expect("editor deletion requires a world")),
            what,
            sim_world,
        );
    }
    fn elevation(&mut self) -> Option<SewElevation> {
        editor_seax::elevation(&mut Seax(self.world()), crate::editor::editor_map_ffi::elevation_input())
    }
}

/// The action of `kind` (`EE_SCREENS_SEW_*`) for the `EESEARust` `owner`, with its object and arguments; `None` for
/// an unknown kind.
pub fn ee_screens_sew_new(
    owner: usize,
    kind: u32,
    object: usize,
    a: i32,
    b: i32,
    c: i32,
    d: i32,
    sim_world: &mut ee_sim::World,
) -> Option<SewActionRef> {
    SewAction::new(&mut Host::default(), owner, kind, object, a, b, c, d, sim_world).map(SewActionRef::from_action)
}

/// After the `EESEARust` holds it: the kinds made posted post.
pub fn ee_screens_sew_begin(action: &SewActionRef, sim_world: &mut ee_sim::World) {
    action.with(|a| a.begin(&mut Host::default(), sim_world));
}

/// `Virtual4`.
pub fn ee_screens_sew_run(action: &SewActionRef, owner: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) {
    action.with(|a| a.run(&mut Host(action.placement(), Some(owner)), sim_world));
}

/// The `EESEARust`'s destructor.
pub fn ee_screens_sew_free(action: &SewActionRef, sim_world: &mut ee_sim::World) {
    if let Some(action) = action.take() {
        action.free(&mut Host::default(), sim_world);
    }
}

/// The rotation's yaw kept and the action posted (`EESEARotateUnits::Rotate`).
pub fn ee_screens_sew_rotate(action: &SewActionRef, yaw: f32, sim_world: &mut ee_sim::World) {
    action.with(|a| a.rotate(&mut Host::default(), yaw, sim_world));
}

/// The trigger area's dragged corner (`EESEAPaintArea::SetCorner`).
pub fn ee_screens_sew_area_corner(action: &SewActionRef, x: i32, y: i32, sim_world: &mut ee_sim::World) {
    action.with(|a| a.area_corner(&mut Host::default(), x, y, sim_world));
}

/// `EESEAPlaceWall::Place`: a wall line queued and the action posted.
pub fn ee_screens_sew_wall(
    action: &SewActionRef,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    player: i32,
    technology: i32,
    sim_world: &mut ee_sim::World,
) {
    let wall = SewWall { start: (x0, y0), end: (x1, y1), player, technology };
    action.with(|a| a.place_wall(&mut Host::default(), wall, sim_world));
}

/// `EESEAPlaceGate::Place`: a gate queued and the action posted when every ghost can be placed; 1 when it was.
pub fn ee_screens_sew_gate(
    action: &SewActionRef,
    x: i32,
    y: i32,
    player: i32,
    technology: i32,
    direction: i32,
    placement: crate::gamecpp::ghost_preview::PlacementOwner,
    sim_world: &mut ee_sim::World,
) -> u8 {
    let gate = SewGate { x, y, player, technology, direction };
    action.with(|a| u8::from(a.place_gate(&mut Host(Some(placement), None), gate, sim_world))).unwrap_or(0)
}

/// `EESEAPlaceUnit::Place(player)`: 1 when any unit was queued (the action posted).
pub fn ee_screens_sew_place_unit(
    action: &SewActionRef,
    player: i32,
    placement: crate::gamecpp::ghost_preview::PlacementOwner,
    sim_world: &mut ee_sim::World,
) -> u8 {
    action.with(|a| u8::from(a.place_unit(&mut Host(Some(placement), None), player, sim_world))).unwrap_or(0)
}

/// `EESEAMoveUnit::PickUp(id)`.
pub fn ee_screens_sew_pick_up(
    action: &SewActionRef,
    id: u32,
    placement: crate::gamecpp::ghost_preview::PlacementOwner,
    sim_world: &mut ee_sim::World,
) {
    action.with(|a| {
        action.retain_placement(&placement);
        a.pick_up(&mut Host(Some(placement), None), id, sim_world);
    });
}

/// `EESEAMoveUnit::PutDown`.
pub fn ee_screens_sew_put_down(
    action: &SewActionRef,
    placement: crate::gamecpp::ghost_preview::PlacementOwner,
    sim_world: &mut ee_sim::World,
) {
    action.with(|a| {
        action.retain_placement(&placement);
        a.put_down(&mut Host(action.placement(), None), sim_world);
    });
}

/// `EESEAMoveUnit::Cancel`.
pub fn ee_screens_sew_cancel(action: &SewActionRef, sim_world: &mut ee_sim::World) {
    action.with(|a| a.cancel(&mut Host(action.placement(), None), sim_world));
}

/// The move's `mIsMoving`: 1 while a unit is picked up.
pub fn ee_screens_sew_moving(action: &SewActionRef) -> u8 {
    u8::from(action.with_ref(|a| a.moving()).unwrap_or(false))
}

/// A unit queued for the placement without a ghost (the original's `mUnits.push_back`: no transport, not posted);
/// `t` is the unit's row-major transformation.
pub fn ee_screens_sew_place_push(
    action: &SewActionRef,
    player: i32,
    unit_type: i32,
    t: &[[f32; 4]; 4],
    animation: i32,
) {
    let transformation = GeTransformation { m: *t };
    let entry =
        crate::editor::editor_place::SepPlaced { container: -1, t: transformation, player, unit_type, animation };
    action.with(|a| a.place_push(entry));
}
