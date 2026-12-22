//! Live world and placement callbacks for shared scenario editor actions.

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
        let _placement = preview.world.ghost_section.clone().lock_arc();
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
        crate::editor::editor_selt_ffi::run_localization(job, self.world(), sim_world);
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
            let map = crate::gamecpp::records::world_rts(&sim_world.shared).mMap;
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

use crate::editor::editor_whole::SewKind;
use crate::gamecpp::ghost_preview::PlacementOwner;

impl SewActionRef {
    pub(crate) fn new(owner: usize, kind: SewKind, world: &mut ee_sim::World) -> Self {
        Self::from_action(SewAction::new(&mut Host::default(), owner, kind, world))
    }

    /// Run only after the queue can resolve the action's owner.
    pub(crate) fn begin(&self, world: &mut ee_sim::World) {
        self.with(|a| a.begin(&mut Host::default(), world));
    }

    pub(crate) fn run(&self, owner: &crate::sim_world::WorldCell, world: &mut ee_sim::World) {
        self.with(|a| a.run(&mut Host(self.placement(), Some(owner)), world));
    }

    pub(crate) fn free(&self, world: &mut ee_sim::World) {
        if let Some(action) = self.take() {
            action.free(&mut Host::default(), world);
        }
    }

    pub(crate) fn rotate(&self, yaw: f32, world: &mut ee_sim::World) {
        self.with(|a| a.rotate(&mut Host::default(), yaw, world));
    }
    pub(crate) fn area_corner(&self, [x, y]: [i32; 2], world: &mut ee_sim::World) {
        self.with(|a| a.area_corner(&mut Host::default(), x, y, world));
    }
    pub(crate) fn place_wall(&self, wall: SewWall, world: &mut ee_sim::World) {
        self.with(|a| a.place_wall(&mut Host::default(), wall, world));
    }
    pub(crate) fn place_gate(&self, gate: SewGate, placement: PlacementOwner, world: &mut ee_sim::World) -> bool {
        self.with(|a| a.place_gate(&mut Host(Some(placement), None), gate, world)).unwrap_or(false)
    }
    pub(crate) fn place_unit(&self, player: i32, placement: PlacementOwner, world: &mut ee_sim::World) -> bool {
        self.with(|a| a.place_unit(&mut Host(Some(placement), None), player, world)).unwrap_or(false)
    }
    /// Keep the same preview section available when the queued move runs later.
    pub(crate) fn pick_up(&self, id: u32, placement: PlacementOwner, world: &mut ee_sim::World) {
        self.with(|a| {
            self.retain_placement(&placement);
            a.pick_up(&mut Host(Some(placement), None), id, world);
        });
    }
    pub(crate) fn put_down(&self, placement: PlacementOwner, world: &mut ee_sim::World) {
        self.with(|a| {
            self.retain_placement(&placement);
            a.put_down(&mut Host(Some(placement), None), world);
        });
    }
    pub(crate) fn cancel(&self, world: &mut ee_sim::World) {
        self.with(|a| a.cancel(&mut Host(self.placement(), None), world));
    }
    pub(crate) fn moving(&self) -> bool {
        self.with_ref(SewAction::moving).unwrap_or(false)
    }
    pub(crate) fn place_push(&self, entry: crate::editor::editor_place::SepPlaced) {
        self.with(|a| a.place_push(entry));
    }
}
