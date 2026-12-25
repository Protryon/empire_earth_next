//! A player's links after a load, step by step.

use super::*;
use crate::save_versions::{SaveFeature, SaveVersion};

/// Pre-0xd7 saves have no off-map list. Adding a record only retains its
/// unit, so the list and holder counts can be restored in the same edit.
pub(super) fn restore_old_off_map(world: &mut crate::World, player: PlayerHandle) {
    use super::super::player_lists::{ListReference, RefChange};
    let Some(view) = crate::world::WorldView::from_world(world) else { return };
    let time = view.game_time() as u32;
    let mut previous = None;
    let mut changes = Vec::new();
    while let Some(unit) = super::super::player_units::next_unit_in(world, player, previous) {
        let Some(u) = world.units().get_by_handle(unit) else { break };
        previous = Some(unit);
        if u.rts.tile_xy.is_some() {
            continue;
        }
        let Some(lists) = world.player_by_handle_mut(player).and_then(|p| p.lists.as_deref_mut()) else { return };
        lists.off_map_add(&mut changes, unit, OFF_MAP, OFF_MAP, time);
        for change in changes.drain(..) {
            let RefChange::Retain(ListReference::Unit(handle)) = change else { unreachable!("off-map retain") };
            if let Some(id) = world.units().id_of_handle(handle) {
                world.units_mut().add_holder(id);
            }
        }
    }
}

pub struct TrafficRepair {
    pub(in crate::units) status: i32,
    pub(in crate::units) restore_towns: bool,
}

fn repair_traffic(world: &mut crate::World, player: PlayerHandle) -> TrafficRepair {
    super::super::atc::repair_player(world, player);
    let pl = world.player_by_handle_mut(player).expect("air traffic owner");
    pl.lists.as_deref_mut().expect("live player for mLists").loaded_ids.clear();
    TrafficRepair { status: OK, restore_towns: pl.raw_id() >= 1 }
}

/// Site and wonder IDs are resolved in save order. Both lists only retain
/// units, so population can be recounted before releasing the world.
fn restore_placements(world: &mut crate::World, player: PlayerHandle) {
    use super::super::player::PlayerMutation;
    type Ids = fn(&mut EeUnitsPlayerLists) -> (&mut Vec<u32>, &mut Vec<UnitHandle>);
    let kinds: [Ids; 2] = [|l| (&mut l.site_ids, &mut l.sites), |l| (&mut l.wonder_ids, &mut l.wonders)];
    for select in kinds {
        let lists =
            world.player_by_handle_mut(player).and_then(|pl| pl.lists.as_deref_mut()).expect("live player for mLists");
        let ids = std::mem::take(select(lists).0);
        let placed: Vec<_> = ids
            .iter()
            .filter_map(|&id| {
                let unit = world.member_by_id(id);
                let entry = world.snapshot(unit?);
                entry.complex.filter(|_| entry.has_tile_node)
            })
            .collect();
        for &handle in &placed {
            if let Some(id) = world.units().id_of_handle(handle) {
                world.units_mut().add_holder(id);
            }
        }
        let lists =
            world.player_by_handle_mut(player).and_then(|pl| pl.lists.as_deref_mut()).expect("live player for mLists");
        select(lists).1.extend(placed);
    }
    super::super::player_units::RecountRoster(&[player]).apply_in(world);
}

fn finish_unit_repair(world: &mut crate::World, player: PlayerHandle, legacy: bool) {
    use super::super::player::PlayerMutation;
    if legacy {
        restore_old_off_map(world, player);
    } else {
        super::super::player_lists::repair_off_map(world, player);
    }
    super::super::player_units::RecountHeroes(player).apply_in(world);
}

/// Patrol repair can reenter when a point was already owned by a different route.
/// Retain the original group and prefix until that callback returns.
#[derive(Default)]
pub(in crate::units) struct Routes {
    pub(super) index: usize,
    pub(super) active: Option<(PatrolGroupId, super::super::patrol_group::Repair, Option<UnitHandle>)>,
}

impl Routes {
    pub(super) fn next(
        &mut self,
        world: &mut crate::World,
        player: PlayerHandle,
    ) -> Option<(UnitHandle, PatrolGroupId)> {
        loop {
            if self.active.is_none() {
                let lists = world.player_by_handle(player)?.lists.as_deref()?;
                let &group = lists.patrols.get(self.index)?;
                self.index += 1;
                self.active = Some((group, Default::default(), None));
            }
            let (group, repair, relinked) = self.active.as_mut()?;
            if let Ok(Some(unit)) = repair.advance(world, *group, relinked.take()) {
                *relinked = Some(unit);
                return Some((unit, *group));
            }
            // As in the original walk, a bad ID stops only its route.
            self.active = None;
        }
    }
}

/// All methods operate on an already borrowed roster. Only the actions
/// returned by advance_links are allowed to call back into the simulation.
pub(in crate::units) trait RepairRecords: GroupRecords {
    type Patrol;
    fn next_repair(
        &mut self,
        player: PlayerHandle,
        previous: Option<UnitHandle>,
        version: (u32, u32),
    ) -> Option<super::super::dop_repair::PendingRepair>;
    fn restore_placements(&mut self, player: PlayerHandle);
    fn patrols(&mut self, player: PlayerHandle, routes: &mut Routes) -> Option<(UnitHandle, PatrolGroupId)>;
    fn repair_traffic(&mut self, player: PlayerHandle) -> TrafficRepair;
    fn saved_towns(&mut self, player: PlayerHandle, apply: bool) -> (bool, Option<String>);
    fn next_player_unit(&mut self, player: PlayerHandle, previous: Option<UnitHandle>) -> Option<UnitHandle>;
    fn has_civ_points(&mut self, player: PlayerHandle) -> bool;
    fn restore_town_techs(&mut self, player: PlayerHandle);
    fn next_refresh(
        &mut self,
        player: PlayerHandle,
        adopt: bool,
        scan: &mut super::super::player_rest::PatrolScan,
    ) -> Option<Self::Patrol>;
    fn finish_unit_repair(&mut self, player: PlayerHandle, legacy: bool);
}

impl RepairRecords for crate::World {
    type Patrol = crate::cp::town_world::PatrolPoints;
    fn next_repair(
        &mut self,
        player: PlayerHandle,
        mut previous: Option<UnitHandle>,
        version: (u32, u32),
    ) -> Option<super::super::dop_repair::PendingRepair> {
        use super::super::dop_records::RecordUpdate;
        while let Some(unit) = super::super::player_units::next_unit_in(self, player, previous) {
            if let Some(repair) = super::super::dop_repair::BeginRepair(version).apply(self, unit) {
                return Some(repair);
            }
            previous = Some(unit);
        }
        None
    }

    fn restore_placements(&mut self, player: PlayerHandle) {
        restore_placements(self, player);
    }
    fn patrols(&mut self, player: PlayerHandle, routes: &mut Routes) -> Option<(UnitHandle, PatrolGroupId)> {
        routes.next(self, player)
    }
    fn repair_traffic(&mut self, player: PlayerHandle) -> TrafficRepair {
        repair_traffic(self, player)
    }
    fn saved_towns(&mut self, player: PlayerHandle, apply: bool) -> (bool, Option<String>) {
        super::super::town_save::repair_in(self, player, apply)
    }
    fn next_player_unit(&mut self, player: PlayerHandle, previous: Option<UnitHandle>) -> Option<UnitHandle> {
        super::super::player_units::next_unit_in(self, player, previous)
    }
    fn has_civ_points(&mut self, player: PlayerHandle) -> bool {
        self.player_by_handle(player)
            .is_some_and(|pl| !pl.civilization.no_points_added && pl.civilization.available_points != 0)
    }
    fn restore_town_techs(&mut self, player: PlayerHandle) {
        restore_town_techs(self, player)
    }
    fn next_refresh(
        &mut self,
        player: PlayerHandle,
        adopt: bool,
        scan: &mut super::super::player_rest::PatrolScan,
    ) -> Option<Self::Patrol> {
        scan.advance(self, player, super::super::player_rest::TownRefresh::Repair { adopt })
    }
    fn finish_unit_repair(&mut self, player: PlayerHandle, legacy: bool) {
        finish_unit_repair(self, player, legacy)
    }
}

/// Saved computer tasks can refer to towns owned by later seats. From save
/// 0.260, restore them in seat order after the last town has been rebuilt.
/// Replacing a controller can destroy it before then, so any replacement
/// makes the entire roster use the original per-player order.
#[must_use]
pub struct RosterRepair {
    pub(super) version: (u32, u32),
    pub(super) deferred: Option<Vec<(crate::ids::PlayerHandle, i32)>>,
}

impl RosterRepair {
    /// Assign a scenario slot while its player can still be staged.
    pub fn claim_slot(world: &mut crate::World, player: PlayerHandle, name: &[u8]) {
        let seat = world.player_by_handle_mut(player).expect("loaded scenario player");
        seat.names.name.assign_bytes(name);
        if !seat.is_human() {
            seat.computer_mut().expect("loaded computer player").fields.replace_on_load = true;
        }
    }

    /// Check again after the player's own repair, just before replacing it.
    pub fn needs_replacement(world: &crate::World, player: PlayerHandle) -> bool {
        let seat = world.player_by_handle(player).expect("loaded roster player");
        seat.objects.computer_player.is_some()
            && seat.computer().expect("linked computer player").fields.replace_on_load
    }

    pub fn new(world: &crate::World, version: (u32, u32), players: &[PlayerHandle]) -> Self {
        let defer = SaveVersion::from(version).has(SaveFeature::Towns)
            && !players.iter().any(|&player| Self::needs_replacement(world, player));
        Self { version, deferred: defer.then(Vec::new) }
    }

    /// A replacement copy or closed player has no subsequent roster pass.
    pub fn individual(version: (u32, u32)) -> Self {
        Self { version, deferred: None }
    }
}

pub(super) enum LinkPhase {
    Units(Option<UnitHandle>),
    Routes(Routes),
    Buildings(Option<UnitHandle>),
    Blink,
    Placements,
    Technologies,
    Patrols(super::super::player_rest::PatrolScan),
    Done,
}

pub(in crate::units) enum RepairCallback<T = crate::cp::town_world::PatrolPoints> {
    Unit(super::super::dop_repair::PendingRepair),
    Blink,
    Groups,
    Relink { unit: UnitHandle, group: PatrolGroupId },
    AddBuilding(UnitHandle),
    Diagnostic(String),
    Refresh(T),
    Done,
}

/// The load pass performs the HUD operation between restoring towns and sites.
/// No player or world borrow crosses that boundary.
#[must_use = "finish restoring the player's sites, groups, events and technologies"]
pub(in crate::units) struct PlayerRepair {
    pub(super) player: PlayerHandle,
    pub(super) version: (u32, u32),
    pub(super) air_traffic: i32,
    pub(super) phase: LinkPhase,
}

/// Rebuild the base player, patrols, air traffic and towns after applying civilization effects.
pub(in crate::units) fn begin_repair(player: PlayerHandle, version: (u32, u32)) -> PlayerRepair {
    PlayerRepair { player, version, air_traffic: OK, phase: LinkPhase::Units(None) }
}

impl PlayerRepair {
    /// Resume after the last game callback. A silent HUD check can
    /// restore sites and wonders immediately in the same roster borrow.
    pub(in crate::units) fn advance(&mut self, world: &mut crate::World) -> RepairCallback {
        self.advance_links(world)
    }

    pub(in crate::units) fn advance_links<R: RepairRecords>(&mut self, records: &mut R) -> RepairCallback<R::Patrol> {
        let p = self.player;
        let (major, minor) = self.version;
        let live = SaveVersion::new(major, minor).has(SaveFeature::LiveState);
        loop {
            match &mut self.phase {
                LinkPhase::Units(previous) => {
                    // A repair callback may replace the next link.
                    if let Some(repair) = records.next_repair(p, *previous, self.version) {
                        *previous = Some(repair.unit);
                        return RepairCallback::Unit(repair);
                    }
                    self.phase = LinkPhase::Routes(Routes::default());
                }
                LinkPhase::Routes(routes) => {
                    if let Some((unit, group)) = records.patrols(p, routes) {
                        return RepairCallback::Relink { unit, group };
                    }
                    let traffic = records.repair_traffic(p);
                    self.air_traffic = traffic.status;
                    self.phase = LinkPhase::Blink;
                    if traffic.restore_towns {
                        let (made, diagnostic) = records.saved_towns(p, false);
                        if !made {
                            self.phase = LinkPhase::Buildings(None);
                        }
                        if let Some(text) = diagnostic {
                            return RepairCallback::Diagnostic(text);
                        }
                    }
                }
                LinkPhase::Buildings(previous) => {
                    // Re-read next only after the previous building joined its town.
                    let Some(unit) = records.next_player_unit(p, *previous) else {
                        self.phase = LinkPhase::Blink;
                        continue;
                    };
                    *previous = Some(unit);
                    let v = records.snapshot(unit);
                    if let Some(complex) = v
                        .complex
                        .filter(|_| !(live && v.land_building && !v.built && v.unit_type != known::unit::B_FARM))
                    {
                        return RepairCallback::AddBuilding(complex);
                    }
                }
                LinkPhase::Blink => {
                    self.phase = LinkPhase::Placements;
                    if records.has_civ_points(p) {
                        // The legacy blink routine always returned OK, even
                        // without a HUD. Its success supersedes traffic status.
                        self.air_traffic = OK;
                        return RepairCallback::Blink;
                    }
                }
                LinkPhase::Placements => {
                    records.restore_placements(p);
                    self.phase = LinkPhase::Technologies;
                    return RepairCallback::Groups;
                }
                LinkPhase::Technologies => {
                    records.restore_town_techs(p);
                    let (_, diagnostic) = records.saved_towns(p, true);
                    self.phase = LinkPhase::Patrols(Default::default());
                    if let Some(text) = diagnostic {
                        return RepairCallback::Diagnostic(text);
                    }
                }
                LinkPhase::Patrols(scan) => {
                    if let Some(route) = records.next_refresh(p, live, scan) {
                        return RepairCallback::Refresh(route);
                    }
                    records.finish_unit_repair(p, major == 0 && minor < 0xd7);
                    self.phase = LinkPhase::Done;
                }
                LinkPhase::Done => return RepairCallback::Done,
            }
        }
    }

    pub(in crate::units) fn repair_groups<H: PlayerBodyHost>(&self, h: &mut H, sim_world: &mut crate::World) -> i32 {
        let p = self.player;
        let version = self.version;
        if self.air_traffic == OK {
            go::repair_pointers(h, go::GroupSource::Active(p), sim_world);
        }
        for index in 0..20 {
            go::repair_pointers(h, go::GroupSource::Saved { player: p, index }, sim_world);
        }
        visit_areas(h, p, AreaKind::Herd, Some(version), sim_world);
        h.register_herds(p, sim_world);
        h.repair_events_and_selection(p, version, sim_world)
    }
}
