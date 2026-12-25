//! The player's selection: what it covers, its copies, and its outlines on the ground.

use super::*;

/// Resolve players, groups and formation references in one generation.
/// Unit callbacks and path restoration run outside this edit.
pub(super) enum GroupSetup<'a> {
    Enqueue { player: PlayerHandle, list: GroupList, group: GroupId },
    Order { player: PlayerHandle, order: FormationOrder },
    Assign { group: GroupId, source: FormationSource },
    Copy { group: GroupId, other: GroupId, count: usize },
    Fill { group: GroupId, selection: GroupId },
    Restore { group: GroupId, saved: &'a SavedGroup },
}

impl PlayerMutation for GroupSetup<'_> {
    type Output = ();

    fn apply_in(self, world: &mut World) {
        match self {
            Self::Enqueue { player, list, group } => group_lists_mut(world, player).get_mut(list).push(group),
            Self::Order { player, order } => {
                let objects = &world.player_by_handle(player).expect("formation player").objects;
                let (group, source) = match order {
                    FormationOrder::Menu(formation) => (objects.selected_group, FormationSource::Menu(formation)),
                    FormationOrder::Network { kind, b5c } => {
                        (objects.active_group, FormationSource::Selection { kind, b5c })
                    }
                };
                if let Some(group) = group {
                    formations::replace_group_in(world, group, source);
                }
            }
            Self::Assign { group, source } => {
                formations::replace_group_in(world, group, source);
            }
            Self::Copy { group, other, count } => {
                let formation = world.groups().get(other).expect("live source group").formation;
                formations::replace_group_in(world, group, FormationSource::Shared(formation));
                world.groups_mut().get_mut(group).unwrap().units.reserve(count);
            }
            Self::Fill { group, selection } => {
                let gr = world.groups_mut().get_mut(group).expect("live active group");
                gr.fields.action = EEUnitActionID::kActionIdle;
                gr.goal = None;
                let formation = world.groups().get(selection).expect("live selection").formation;
                formations::replace_group_in(world, group, FormationSource::Shared(formation));
            }
            Self::Restore { group, saved: s } => {
                let source = FormationSource::Saved(s.formation);
                formations::replace_group_in(world, group, source);
                let gr = world.groups_mut().get_mut(group).unwrap();
                gr.type_counts = s.type_counts.iter().map(|&(k, v)| (k, v.into())).collect();
                gr.kind_flags = s.kind_flags;
                gr.fields.action = s.action;
                for &(id, p) in &s.destinations {
                    gr.destinations.insert(id, p);
                }
                gr.u48 = s.u48.clone();
                gr.u58 = s.u58.clone();
                gr.fields.set_values(&s.values);
                gr.fields.is_finished = s.flags[0];
                gr.fields.is_queued = s.flags[1];
                gr.fields.moves_together = s.flags[2];
                gr.fields.is_special_attack = s.flags[3];
            }
        }
    }
}

/// `GetBounds(out)`: `out` (bottom, left, right, top) set to the first unit on the map's point and extended by the
/// others'; untouched when none is on the map.
pub fn selected_bounds(world: &World, player: PlayerHandle, out: &mut [f32; 4]) {
    selected_bounds_in(world, world, player, out);
}

pub(in crate::units) fn selected_bounds_in(
    world: &World,
    records: &impl GroupRecords,
    player: PlayerHandle,
    out: &mut [f32; 4],
) {
    let selected = records.selection_pair(player).selected;
    let Some(group) = selected.and_then(|id| world.groups().get(id)) else { return };
    let mut first = false;
    for &handle in &group.units {
        let u = records.snapshot(handle);
        let (x, y) = (u.location[0], u.location[1]);
        if !u.has_tile || u.tile.is_none() {
            continue;
        }
        if first {
            out[1] = if out[1] < x { out[1] } else { x };
            out[2] = if out[2] > x { out[2] } else { x };
            out[3] = if out[3] < y { out[3] } else { y };
            out[0] = if out[0] > y { out[0] } else { y };
        } else {
            first = true;
            out[0] = y;
            out[2] = x;
            out[3] = y;
            out[1] = x;
        }
    }
}

/// `GetFlags()`: the terrain flags every unit shares (from the last unit).
pub fn flags(world: &World, g: GroupId) -> [u8; 17] {
    let mut result = [1u8; 17];
    let Some(group) = world.groups().get(g) else {
        return result;
    };
    for &unit in group.units.iter().rev() {
        let flags = world.terrain_flags(unit);
        for k in (0..17).rev() {
            result[k] = u8::from(result[k] != 0 && flags[k] != 0);
        }
    }
    result
}

/// The category of a member, None for one that is gone. Category scans need no stats, player or terrain snapshot.
fn member_category(world: &World, unit: UnitHandle) -> Option<EEUnitCategory> {
    world.units().get_by_handle(unit).and_then(|u| world.class(u.unit.unit_class?)).map(|class| class.fields.category)
}

/// `FindUnitOfCategory(category)`: the first such unit, or 0.
pub fn find_unit_of_category(world: &World, g: GroupId, category: EEUnitCategory) -> Option<UnitHandle> {
    members(world, g).iter().copied().find(|&unit| member_category(world, unit) == Some(category))
}

/// The first unit whose class is one of `kinds` (none unless the group's own kinds have one).
pub fn first_of_kinds(world: &World, g: GroupId, kinds: UnitKinds) -> Option<UnitHandle> {
    let group = group_in(world, g);
    if !group.kind_flags.has_any(kinds) {
        return None;
    }
    group.units.iter().copied().find(|&u| world.snapshot(u).kind_flags.has_any(kinds))
}

/// `CountUnitsOfKind(category)`.
pub fn count_units_of_kind(world: &World, g: GroupId, category: EEUnitCategory) -> i32 {
    members(world, g).iter().filter(|&&unit| member_category(world, unit) == Some(category)).count() as i32
}

#[test]
fn borrowed_categories_follow_the_group_generation_and_preserve_duplicates() {
    let mut world = World::new();
    let cid = crate::ids::ClassId::new(2);
    let mut class = crate::world::UnitClass::new();
    class.fields.category = EEUnitCategory::kUnitCategoryNaval;
    world.unit_classes_mut().insert(cid, class);
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    unit.unit.unit_class = Some(cid);
    let id = world.units_mut().insert(unit, false).0;
    let handle = world.units().key_of(id).unwrap();
    let g =
        world.groups_mut().alloc(Group { units: vec![UnitHandle::fixture(999), handle, handle], ..Default::default() });
    let group = g;
    assert_eq!(find_unit_of_category(&world, group, EEUnitCategory::kUnitCategoryNaval), Some(handle));
    assert_eq!(count_units_of_kind(&world, group, EEUnitCategory::kUnitCategoryNaval), 2);
    // the member that is gone has no category
    assert_eq!(count_units_of_kind(&world, group, EEUnitCategory::kUnitCategoryAmbient), 0);
    world.groups_mut().remove(g);
    assert_eq!(find_unit_of_category(&world, group, EEUnitCategory::kUnitCategoryNaval), None);
    assert_eq!(count_units_of_kind(&world, group, EEUnitCategory::kUnitCategoryNaval), 0);
    assert_eq!(flags(&world, group), [1; 17]);
}

pub(in crate::units) fn install_selection(world: &mut World, target: GroupId, source: GroupId) {
    let source = group_in(world, source);
    let (counts, units, flags) = (source.type_counts.clone(), source.units.clone(), source.kind_flags);
    let (sort, saved) = (source.needs_sort, source.saved_group);
    for &handle in &units {
        super::super::step::UnitStep::for_tick(world, handle).retain();
    }
    let time = world.shared.clock.presentation_ms() as i32;
    let group = live_group(world, target);
    group.type_counts = counts;
    group.units = units;
    group.kind_flags = flags;
    group.needs_sort = sort;
    group.saved_group = saved;
    group.change_time = time;
}

#[derive(Clone, Copy)]
pub enum SelectionSource {
    Groups { target: GroupId, source: GroupId },
    Player(PlayerHandle),
}

impl SelectionSource {
    pub(in crate::units) fn prepare(
        self,
        world: &World,
        records: &impl GroupRecords,
    ) -> (Option<SelectionCopy>, Option<UnitHandle>) {
        match self {
            Self::Groups { target, source } => (Some(SelectionCopy::prepare(world, target, source)), None),
            Self::Player(player) => (SelectionCopy::for_player(world, records, player), records.viewed_unit(player)),
        }
    }
}

/// Only the previous selection is frozen. Releasing an old reference can
/// reenter gameplay and change the source membership before the copy.
pub(crate) struct SelectionCopy {
    pub(in crate::units) target: GroupId,
    pub(in crate::units) source: GroupId,
    pub(in crate::units) previous: std::vec::IntoIter<UnitHandle>,
}

impl SelectionCopy {
    pub(crate) fn prepare(world: &World, target: GroupId, source: GroupId) -> Self {
        Self { target, source, previous: units(world, target).into_iter() }
    }

    pub(in crate::units) fn for_player(
        world: &World,
        records: &impl GroupRecords,
        player: PlayerHandle,
    ) -> Option<Self> {
        let groups = records.selection_pair(player);
        Some(Self::prepare(world, groups.selected?, groups.active?))
    }

    pub(crate) fn advance(&mut self, world: &mut World) -> Option<super::super::cu_records::FinalRelease> {
        for old in self.previous.by_ref() {
            if let Some(last) = super::super::cu_records::FinalRelease::take(world, Some(old)) {
                return Some(last);
            }
        }
        install_selection(world, self.target, self.source);
        None
    }
}

/// `CopyUnits(other)`: emptied (its kind's Clear), the other's formation, then each of the other's valid units on
/// the map added (its kind's Add).
pub fn copy_units<H: GroupHost>(h: &mut H, g: GroupId, other: GroupId, sim_world: &mut crate::World) {
    copy_members(h, g, other, CopyEnd::Plain, sim_world);
}

pub(super) fn copy_members(
    h: &mut impl GroupHost,
    g: GroupId,
    source: GroupId,
    end: CopyEnd,
    sim_world: &mut crate::World,
) {
    h.add_members(GroupSource::Known(g), MemberBatch::Copy { source, end }, sim_world);
}

/// `CopySelection(other)`: its units, sort flag and saved group; the time stamped.
pub fn copy_selection<H: GroupHost>(h: &mut H, g: GroupId, other: GroupId, sim_world: &mut crate::World) {
    h.transfer_selection(SelectionSource::Groups { target: g, source: other }, sim_world);
}

/// The viewed unit belongs to the player at the start of the copy. Keep
/// its handle for the network selection even when releasing the old group
/// changes the player's current view.
pub fn copy_player_selection(
    h: &mut impl GroupHost,
    player: PlayerHandle,
    sim_world: &mut crate::World,
) -> Option<UnitHandle> {
    h.transfer_selection(SelectionSource::Player(player), sim_world)
}

/// `SelectSavedGroup(group, remember)`: the saved group's units; the group remembered when asked; the time stamped.
pub fn select_saved_group<H: GroupHost>(
    h: &mut H,
    g: GroupId,
    group: GroupId,
    remember: bool,
    sim_world: &mut crate::World,
) {
    copy_members(h, g, group, CopyEnd::Select { remember }, sim_world);
}

/// `SortUnits()`: sorted by `EESGUnitSorter` (MSVC's `std::sort`) when a change asked for it.
#[cfg(test)]
pub fn sort_units<H: GroupHost>(h: &mut H, g: GroupId, sim_world: &mut crate::World) {
    h.order_members(g, MemberOrder::Selection, sim_world);
}

/// `EESGUnitSorter::Compare`: same class healthy before wounded (10% or less of the hit points), then by id; else
/// shorter range first, then (both ranged) smaller scale, then unit type; else stronger attack, then unit type.
pub fn selection_less(a: &GroupUnit, b: &GroupUnit) -> bool {
    let second_health = b.hit_points as i32 as f32 / b.max_hit_points as i32 as f32;
    let first_health = a.hit_points as i32 as f32 / a.max_hit_points as i32 as f32;
    let first_wounded = first_health <= WOUNDED;
    let second_wounded = second_health <= WOUNDED;
    if a.class == b.class {
        if !first_wounded && second_wounded {
            true
        } else if first_wounded && !second_wounded {
            false
        } else {
            a.id < b.id
        }
    } else if a.range < b.range {
        true
    } else if a.range > b.range {
        false
    } else if !a.melee && !b.melee {
        if a.scale < b.scale {
            true
        } else if a.scale > b.scale {
            false
        } else {
            (a.unit_type) < (b.unit_type)
        }
    } else if a.attack > b.attack {
        true
    } else if a.attack < b.attack {
        false
    } else {
        (a.unit_type) < (b.unit_type)
    }
}

/// `EEAGIncreasingVelocityUnitSorter`: slower first; the same stats by fewer hit points.
pub fn velocity_less(a: &GroupUnit, b: &GroupUnit) -> bool {
    if a.stats == b.stats {
        a.hit_points < b.hit_points
    } else {
        a.max_velocity < b.max_velocity
    }
}

/// `ShowSelectionAreas()`: for the current player's selection, the area-effect range and continent of every built
/// building of the type of the selection's first built building (not an airport) with an area effect; else the
/// outlines cleared (once).
pub fn show_selection_areas<H: GroupHost>(h: &mut H, g: GroupId, sim_world: &mut crate::World) {
    h.refresh_outlines(g, SelectionRefresh::Show, sim_world);
}

#[derive(Clone, Copy)]
pub enum SelectionRefresh {
    Show,
    Restore,
    Added(UnitHandle),
    Removed { unit: UnitHandle, player: Option<PlayerHandle> },
    Cleared,
}

pub(in crate::units) fn saved_selection(
    world: &World,
    records: &impl GroupRecords,
    group: GroupId,
) -> Option<HotKeyLink> {
    let gr = group_in(world, group);
    if gr.kind != GroupKind::Selected {
        return None;
    }
    let slot = match gr.saved_group {
        HotKeyLink::Slot(-1) => return Some(HotKeyLink::None),
        HotKeyLink::Slot(slot) => slot,
        // The members just added forgot the loaded slot: the first one is read, as in the original.
        HotKeyLink::None => 0,
        HotKeyLink::Group(_) => return Some(gr.saved_group),
    };
    Some(records.saved_group_at(gr.player, i64::from(slot)).map_or(HotKeyLink::None, HotKeyLink::Group))
}

pub(in crate::units) fn stamp_membership_change(world: &mut World, group: GroupId) {
    SelectionChange { group, saved: Some(HotKeyLink::None), stamp: true }.apply_in(world);
}

pub(super) struct RefreshSelection {
    pub(super) group: GroupId,
    pub(super) update: SelectionRefresh,
}

impl PlayerMutation for RefreshSelection {
    type Output = bool;
    fn apply_in(self, world: &mut World) -> Self::Output {
        self.update.apply_in(world, self.group)
    }
}

impl SelectionRefresh {
    pub(super) fn apply_in(self, world: &mut World, group: GroupId) -> bool {
        if let Self::Restore = self {
            let Some(saved) = saved_selection(world, world, group) else { return false };
            live_group(world, group).saved_group = saved;
        }
        super::super::group_host::refresh_outlines_in(world, group, self.changed());
        self.stamp(world, group);
        if let Self::Removed { player, .. } = self {
            return owns_selection(world, player);
        }
        false
    }

    pub(in crate::units) fn changed(self) -> Option<UnitHandle> {
        match self {
            Self::Added(unit) | Self::Removed { unit, .. } => Some(unit),
            _ => None,
        }
    }
    // Removals still have to post to the interface before stamping.
    pub(in crate::units) fn stamp(self, world: &mut World, group: GroupId) {
        match self {
            Self::Added(_) => stamp_membership_change(world, group),
            Self::Cleared => SelectionChange { group, saved: None, stamp: true }.apply_in(world),
            _ => {}
        }
    }
}

pub(in crate::units) enum Outlines {
    Keep,
    Clear,
    Draw { areas: Vec<[i64; 4]>, continents: Vec<u16> },
}

/// The selected buildings, owned units and continent grid all belong to the
/// same world. Only the computed coordinates survive into the map edit.
pub(in crate::units) fn selection_outlines(
    world: &World,
    records: &impl GroupRecords,
    g: GroupId,
    changed: Option<UnitHandle>,
) -> Outlines {
    if changed.is_some_and(|unit| records.snapshot(unit).category != Some(EEUnitCategory::kUnitCategoryBuilding)) {
        return Outlines::Keep;
    }
    let Some((player, selected)) = records.current_selection() else { return Outlines::Keep };
    if Some(g) != selected {
        return Outlines::Keep;
    }
    let building = world.groups().get(selected).and_then(|group| {
        group.units.iter().find_map(|&unit| {
            let u = records.snapshot(unit);
            if u.category != Some(EEUnitCategory::kUnitCategoryBuilding)
                || !u.built
                || u.unit_type == known::unit::B_AIRPORT
            {
                return None;
            }
            let radius = u.ae_templates.iter().find_map(|&t| records.area_effect_radius(t))?;
            Some((u.unit_type, u.ae_scale * radius))
        })
    });
    let Some((unit_type, radius)) = building else { return Outlines::Clear };
    let mut areas = Vec::new();
    let mut continents = Vec::new();
    for other in records.player_units(player) {
        let info = records.snapshot(other);
        if info.unit_type != unit_type {
            continue;
        }
        let c = if info.complex == Some(other) { info } else { records.snapshot(info.complex) };
        if !c.built {
            continue;
        }
        let (x, y) = (c.location[0], c.location[1]);
        areas.push([
            um_floor(x - radius) as i64,
            um_floor(x + radius) as i64,
            um_floor(y - radius) as i64,
            um_floor(y + radius) as i64,
        ]);
        continents.push(if c.unit_type == known::unit::B_SPACE_DOCK {
            0
        } else {
            records.continent_at(um_floor(x) as i64, um_floor(y) as i64)
        });
    }
    Outlines::Draw { areas, continents }
}

/// `GetContinent()`: the continent most units are on (the lowest id on a tie).
pub(in crate::units) fn continent_in(world: &World, records: &impl GroupRecords, g: GroupId) -> u16 {
    let mut counts: BTreeMap<u16, u32> = BTreeMap::new();
    if let Some(group) = world.groups().get(g) {
        for &unit in &group.units {
            *counts.entry(records.continent_of(unit)).or_insert(0) += 1;
        }
    }
    let mut best: Option<(u16, u32)> = None;
    for (&k, &n) in &counts {
        if best.is_none_or(|(_, b)| n > b) {
            best = Some((k, n));
        }
    }
    best.map_or(0, |(k, _)| k)
}
