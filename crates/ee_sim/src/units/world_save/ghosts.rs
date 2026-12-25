//! The units that only a saved game remembers.

use super::*;

/// `LoadGhosts`: the record layout depends on the version of the save.
pub(super) fn load_ghosts<H: WorldHost + ?Sized>(
    h: &mut H,
    has_resources: bool,
    has_kinds: bool,
    sim_world: &mut crate::World,
) -> i32 {
    let has_scale = h.has(SaveFeature::GhostScale);
    match read_ghosts(h, has_resources, has_kinds, has_scale) {
        Ok(records) => {
            h.install_ghosts(records, sim_world);
            OK
        }
        Err(code) => code,
    }
}

pub(super) fn read_ghosts(
    h: &mut (impl SaveIo + ?Sized),
    has_resources: bool,
    has_kinds: bool,
    has_scale: bool,
) -> Result<Vec<EeUnitsWorldGhost>, i32> {
    let mut records = Vec::new();
    let mut count: u32 = 0;
    let mut result = h.read_ulong(&mut count);
    let mut i: u32 = 0;
    while i < count && result == OK {
        let mut g = EeUnitsWorldGhost::default();
        result = h.read_ulong(&mut g.id);
        if result == OK {
            let mut unit_type = 0;
            result = h.read_ulong(&mut unit_type);
            g.unit_type = ClassId::from_record(unit_type as i32);
        }
        if result == OK {
            result = h.read_ulong(&mut g.player);
        }
        if result == OK {
            result = h.read_long(&mut g.hit_points);
        }
        if result == OK {
            result = h.read_long(&mut g.tile_x);
        }
        if result == OK {
            result = h.read_long(&mut g.tile_y);
        }
        if result == OK {
            result = h.read_bool(&mut g.is_built);
        }
        for r in 0..4 {
            for c in 0..4 {
                if result == OK {
                    result = h.read_float(&mut g.placement[r][c]);
                }
            }
        }
        g.resource_type = u32::MAX;
        if has_resources && result == OK {
            result = h.read_ulong(&mut g.resource_type);
            if result == OK {
                result = h.read_long(&mut g.resource_amount);
            }
        }
        g.is_complex = true;
        if has_kinds && result == OK {
            result = h.read_bool(&mut g.is_complex);
        }
        if has_scale && g.is_complex && result == OK {
            let mut scale = 0.;
            result = h.read_float(&mut scale);
            g.model_scale = Some(scale);
        }
        records.push(g);
        i += 1;
    }
    if result == OK {
        Ok(records)
    } else {
        Err(result)
    }
}

/// `SaveGhosts`: each unit's record (a simple unit: no placement, not built); the writes' results ignored.
pub(super) fn save_ghosts<H: WorldHost + ?Sized>(h: &mut H, sim_world: &crate::World) {
    let has_scale = h.has(SaveFeature::GhostScale);
    let (units, complex) = h.ghosts(sim_world);
    h.write_ulong(units.len() as u32);
    for (i, &unit) in units.iter().enumerate() {
        let is_complex = i < complex;
        let g = h.ghost_fields(unit, is_complex, sim_world);
        h.write_ulong(g.id);
        h.write_ulong(g.unit_type.map_or(u32::MAX, |unit_type| unit_type.raw().into()));
        h.write_ulong(g.player);
        h.write_long(g.hit_points);
        h.write_long(g.tile_x);
        h.write_long(g.tile_y);
        h.write_bool(is_complex && g.is_built);
        for v in g.placement.into_iter().flatten() {
            h.write_float(if is_complex { v } else { 0.0 });
        }
        h.write_ulong(g.resource_type);
        h.write_long(g.resource_amount);
        h.write_bool(is_complex);
        if has_scale && is_complex {
            h.write_float(g.model_scale.expect("complex ghost model scale"));
        }
    }
}

/// Only discard the records after all previous references have been released.
pub fn clear_ghost_records(world: &mut crate::World) {
    world.world_save_ghosts.records.clear();
}

/// Classify the initialized object, not the saved format's complex flag.
/// Old saves may encode a simple resource as a complex ghost.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct GhostHandle {
    pub unit: Option<UnitHandle>,
    pub complex: Option<UnitHandle>,
}

impl GhostHandle {
    pub(super) fn new(unit: UnitHandle, u: &crate::world::Unit) -> Self {
        let complex = u.rts.object_kind.is_complex();
        Self { unit: Some(unit), complex: complex.then_some(unit) }
    }
}

/// A used-up resource needs its tile for terrain queries. A dead attacker
/// held by a surviving unit needs it for sight checks. Neither rejoins the
/// tile's unit list.
impl RecordUpdate for EeUnitsWorldGhost {
    type Output = GhostHandle;
    fn apply(self, world: &mut crate::World, unit: UnitHandle) -> GhostHandle {
        let g = self;
        let tile = world.map().map(|map| {
            map.tile(i64::from(g.tile_x), i64::from(g.tile_y))
                .map(|_| crate::ids::TilePos::new(g.tile_x as u16, g.tile_y as u16))
        });
        let u = world.units_mut().get_by_handle_mut(unit).expect("new ghost unit");
        if g.is_complex {
            u.complex.is_built = g.is_built;
            u.physical_model.location.m = g.placement;
            if let Some(scale) = g.model_scale {
                u.physical_model.scale = scale;
            }
        }
        if let Some(tile) = tile {
            u.rts.tile = tile;
        }
        u.rts.unit_id = g.id;
        u.unit.hit_points = g.hit_points;
        u.rts.tile_xy = crate::world::unit_fields::EeUnitsRtsUnitFields::tile_from_numbers(g.tile_x, g.tile_y);
        if g.resource_type != u32::MAX {
            u.unit.resource_type = ResourceType::from_saved(g.resource_type);
            u.unit.resource_amount = g.resource_amount;
        }
        u.rts.is_valid = false;
        let restored = GhostHandle::new(unit, u);
        if g.id != u32::MAX {
            world.unit_ids.register(g.id, unit);
        }
        world.world_save_ghosts.made.push(unit);
        restored
    }
}

pub(crate) struct GhostInit {
    pub record: EeUnitsWorldGhost,
    pub(super) class: Option<UnitClassHandle>,
    pub(super) player: PlayerHandle,
}

impl GhostInit {
    /// Resolve against the loading roster, including players pending installation.
    pub(super) fn lookup(w: &crate::World, id: u32) -> Option<Self> {
        let ghost = w.world_save_ghosts.records.iter().find(|r| r.id == id)?;
        let class = w.class(ghost.unit_type?)?.as_handle();
        let view = crate::world::WorldView::from_world(w)?;
        if u64::from(ghost.player) >= view.num_players() {
            return None;
        }
        let player = *view.rts().get().players.get(ghost.player as usize)?;
        Self::new(*ghost, Some(class), player)
    }

    pub(in crate::units) fn new(
        record: EeUnitsWorldGhost,
        class: Option<UnitClassHandle>,
        player: Option<PlayerHandle>,
    ) -> Option<Self> {
        class.is_some().then_some(Self { record, class, player: player? })
    }

    /// Only complex constructors can reenter. Complete a simple resource
    /// ghost and register its ID while still resolving the missing link.
    pub(super) fn begin(self, world: &mut crate::World) -> GhostRequest {
        if self.record.is_complex {
            return GhostRequest::Create(self);
        }
        let unit = super::super::eu_more::create_simple(world, self.class, None, Some(self.player));
        GhostRequest::Ready(self.record.apply(world, unit))
    }
}

impl RecordUpdate for GhostInit {
    type Output = GhostHandle;
    fn apply(self, world: &mut crate::World, unit: UnitHandle) -> GhostHandle {
        super::super::eu_more::init_complex(world, unit, self.class, Some(self.player));
        self.record.apply(world, unit)
    }
}

pub(crate) enum GhostRequest {
    Ready(GhostHandle),
    Create(GhostInit),
}

pub(in crate::units) fn made_ghost(world: &crate::World, id: u32) -> Option<GhostHandle> {
    world.world_save_ghosts.made.iter().find_map(|&handle| {
        let unit = world.units().get_by_handle(handle)?;
        (unit.rts.unit_id == id).then(|| GhostHandle::new(handle, unit))
    })
}

pub(in crate::units) fn request_ghost(world: &mut crate::World, id: u32) -> GhostRequest {
    if let Some(ghost) = made_ghost(world, id) {
        return GhostRequest::Ready(ghost);
    }
    match GhostInit::lookup(world, id) {
        Some(init) => init.begin(world),
        None => GhostRequest::Ready(GhostHandle::default()),
    }
}

/// The dead unit that a saved cast or citizen still holds (0: the save has no record of it). Their links are repaired in
/// a world that does not run yet, so a new unit has no action to end.
pub(crate) fn held_ghost(world: &mut crate::World, id: u32) -> Option<UnitHandle> {
    match request_ghost(world, id) {
        GhostRequest::Ready(ghost) => ghost.unit,
        GhostRequest::Create(init) => {
            let unit = super::super::eu_more::publish_complex(world);
            init.apply(world, unit).unit
        }
    }
}

/// Whether the save has a record of a dead unit with this id.
pub(crate) fn has_ghost_record(world: &crate::World, id: u32) -> bool {
    world.world_save_ghosts.records.iter().any(|ghost| ghost.id == id)
}

/// A live bucket entry wins if it satisfies the requested object kind.
/// In particular a simple resource cannot stand in for complex storage.
pub(super) fn saved_goal_target(
    world: &mut crate::World,
    id: u32,
    live: Option<UnitHandle>,
    complex: bool,
) -> GhostRequest {
    if let Some((live, unit)) = live.and_then(|live| Some((live, world.units().get_by_handle(live)?))) {
        let handle = GhostHandle::new(live, unit);
        if !complex || handle.complex.is_some() {
            return GhostRequest::Ready(handle);
        }
    }
    request_ghost(world, id)
}

impl GhostInit {
    /// The attack goal retains the restored target in this same borrow.
    pub(crate) fn finish_attack(self, world: &mut crate::World, unit: UnitHandle) -> Option<UnitHandle> {
        self.apply(world, unit).unit
    }
}

/// Only a complex ghost needs to leave the current attack-goal borrow.
pub(crate) fn attack_target_in(world: &mut crate::World, id: u32) -> GhostRequest {
    #[cfg(not(test))]
    let live = super::super::uu_cases::world_unit_in(world, id);
    #[cfg(test)]
    let live = super::super::ffi::UnitLookup::Live.resolve_in(world, id);
    saved_goal_target(world, id, live, false)
}

/// Install just the selected gather link. A ghost constructor can reenter
/// the goal, so the other link and motion state must remain untouched.
#[derive(Clone, Copy)]
pub enum SavedTarget {
    Resource(u32),
    Storage(u32),
}

impl SavedTarget {
    pub(in crate::units) fn request(self) -> (u32, bool) {
        match self {
            Self::Resource(id) => (id, false),
            Self::Storage(id) => (id, true),
        }
    }

    pub(in crate::units) fn link(self, handle: Option<UnitHandle>) -> super::super::gather::Edit {
        let held = super::super::rust_goal::Held::of(handle);
        match self {
            Self::Resource(_) => super::super::gather::Edit::Resource(held),
            Self::Storage(_) => super::super::gather::Edit::Storage(held),
        }
    }
}

#[derive(Clone, Copy)]
pub(in crate::units) struct RestoreTarget {
    pub goal: Option<crate::ids::GoalId>,
    pub target: SavedTarget,
}

impl RestoreTarget {
    pub(super) fn install(self, world: &mut crate::World, ghost: GhostHandle) -> Option<UnitHandle> {
        let handle = match self.target {
            SavedTarget::Resource(_) => ghost.unit,
            SavedTarget::Storage(_) => ghost.complex,
        };
        self.target.link(handle).apply_in(world.goals_mut(), self.goal);
        handle
    }
}

pub(in crate::units) enum TargetRestore {
    Installed(Option<UnitHandle>),
    Create(GhostInit),
}

impl super::super::goal_obj::GoalMutation for RestoreTarget {
    type Pending = TargetRestore;
    fn prepare_in(self, world: &mut crate::World) -> Self::Pending {
        let (id, complex) = self.target.request();
        let live = super::super::uu_cases::world_unit_in(world, id);
        match saved_goal_target(world, id, live, complex) {
            GhostRequest::Ready(ghost) => TargetRestore::Installed(self.install(world, ghost)),
            GhostRequest::Create(init) => TargetRestore::Create(init),
        }
    }
}

#[cfg(not(test))]
impl RecordUpdate for (RestoreTarget, GhostInit) {
    type Output = Option<UnitHandle>;
    fn apply(self, world: &mut crate::World, unit: UnitHandle) -> Self::Output {
        let ghost = self.1.apply(world, unit);
        self.0.install(world, ghost)
    }
}
