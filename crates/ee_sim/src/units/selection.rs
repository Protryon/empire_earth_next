//! A player's selection (the groups lane, round 1): `EEPlayer`'s selection members (EEPlayer.cpp: UpdateSelection,
//! TrySelectUnit, SelectUnit, SelectUnits, AddUnitToSelectedGroup, AddUnitsToSelectedGroup,
//! AddAndRemoveUnitsFromSelectedGroup, RemoveUnitFromSelectedGroup, DeselectUnit, PlayAcknowledgement) over the
//! group objects (group_obj.rs) and [`SelectionHost`]: the player's units by id, the class's selectable test, the
//! doppelgangers, the selection's sounds, the viewed unit and the acknowledgement's timing. The player's "active"
//! selection (`mActiveGroup`, an `EESelectedGroup`) is the one these members change; `mSelectedGroup` is the network
//! selection.

use crate::ids::{PlayerHandle, PlayerKey, UnitHandle, UnitHandleKey};
use crate::units::group_obj::{self as go, GroupHost, GroupRecords};

/// Selection decisions use the same generation for the unit, fog of war and player.
pub trait SelectionRecords: GroupRecords {
    fn selection_candidate(&self, unit: impl UnitHandleKey) -> Option<go::GroupUnit>;
    fn has_doppelganger(&self, player: PlayerHandle, unit: UnitHandle) -> bool;
    fn sees_all(&self, player: impl PlayerKey) -> bool;
}

/// Effects run only after releasing the selection records.
pub trait SelectionHost: GroupHost<Records: SelectionRecords> {
    fn play_sound(&mut self, player: PlayerHandle, speaker: Speaker, cue: Sound, sim_world: &mut crate::World);
    /// Return the active group from before the previous view's destructor.
    fn replace_view(
        &mut self,
        player: PlayerHandle,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> Option<crate::ids::GroupId>;

    /// Re-evaluate each ID against the current membership. A removal or
    /// notification may change what the next ID resolves to.
    fn edit_members(
        &mut self,
        player: PlayerHandle,
        requests: SelectionMembers<'_>,
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle>
    where
        Self: Sized,
    {
        let mut last = None;
        let mut picked = None;
        let mut indices = 0..requests.count();
        // Pick once, including an empty box for USPK. When recording, release
        // the world and commit the capture before publishing the first member.
        while !indices.is_empty() || (picked.is_none() && matches!(requests, SelectionMembers::Pick { .. })) {
            let pause: Result<_, super::ffi::SelectedMembers> = (|world: &mut crate::World| {
                let requests = match requests {
                    SelectionMembers::Pick { group, ids } => {
                        if picked.is_none() {
                            let result = super::ffi::Selection::Pick(player.raw_u64()).read(world, ids);
                            let ready = result.into_unrecorded()?;
                            indices = 0..ready.len();
                            picked = Some(ready);
                        }
                        SelectionMembers::Pick { group, ids: picked.as_deref().unwrap() }
                    }
                    other => other,
                };
                for i in indices.by_ref() {
                    let Some(change) = requests.resolve(i, world, world, player) else { continue };
                    match change {
                        MemberChange::Add(group, unit) => {
                            last = unit;
                            let Some(unit) = unit else { continue };
                            let after = go::MemberSource::Unit(unit).publish_in(world, group);
                            if !matches!(after, go::AddedMember::Done) {
                                return Ok(Some((change, after)));
                            }
                        }
                        MemberChange::Remove(..) => return Ok(Some((change, go::AddedMember::Done))),
                    }
                }
                Ok(None)
            })(sim_world);
            match pause {
                Err(capture) => {
                    let ready = capture.finish();
                    indices = 0..ready.len();
                    picked = Some(ready);
                }
                Ok(Some((MemberChange::Add(group, _), after))) => after.finish(self, group, sim_world),
                Ok(Some((MemberChange::Remove(group, unit), _))) => go::remove_unit(self, group, unit, sim_world),
                Ok(None) => break,
            }
        }
        last
    }
}

/// `kUnitTypePathPoint`, `kUnitTypeVolcano`, `kUnitTypeFarm`
const TYPE_PATH_POINT: i64 = ee_data::known::unit::PATHPOINT as i64;
const TYPE_VOLCANO: i64 = ee_data::known::unit::VOLCANO as i64;
const TYPE_FARM: i64 = ee_data::known::unit::B_FARM as i64;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sound {
    Selection,
    Acknowledgement,
}

pub(super) struct ViewReplacement {
    player: PlayerHandle,
    unit: Option<UnitHandle>,
    group: Option<Option<crate::ids::GroupId>>,
}

impl ViewReplacement {
    pub(super) fn new(player: PlayerHandle, unit: Option<UnitHandle>) -> Self {
        Self { player, unit, group: None }
    }

    pub(super) fn advance(
        &mut self,
        world: &mut crate::World,
    ) -> Result<Option<crate::ids::GroupId>, super::cu_records::FinalRelease> {
        let group = if let Some(group) = self.group {
            group
        } else {
            let group = world.selection_pair(self.player).active;
            self.group = Some(group);
            let old = world.viewed_unit(self.player);
            if let Some(last) = super::cu_records::FinalRelease::take(world, old) {
                return Err(last);
            }
            group
        };
        super::step::UnitStep::for_tick(world, self.unit).install_view(self.player);
        Ok(group)
    }
}

#[derive(Clone, Copy)]
pub enum SelectionMembers<'a> {
    Join(UnitHandle),
    Pick { group: crate::ids::GroupId, ids: &'a [u32] },
    Add { group: crate::ids::GroupId, ids: &'a [i32], toggle: bool },
}

pub(super) enum MemberChange {
    /// A picked unit without a complex unit adds nothing, but still ends the picks heard so far.
    Add(crate::ids::GroupId, Option<UnitHandle>),
    Remove(crate::ids::GroupId, UnitHandle),
}

impl SelectionMembers<'_> {
    pub(super) fn count(&self) -> usize {
        match self {
            Self::Join(_) => 1,
            Self::Pick { ids, .. } => ids.len(),
            Self::Add { ids, .. } => ids.len(),
        }
    }

    pub(super) fn resolve(
        &self,
        index: usize,
        world: &crate::World,
        records: &impl GroupRecords,
        player: PlayerHandle,
    ) -> Option<MemberChange> {
        match *self {
            Self::Join(unit) => {
                let g = records.selection_pair(player).active?;
                (!go::contains(world, g, unit)).then_some(MemberChange::Add(g, Some(unit)))
            }
            Self::Pick { group, ids } => {
                let unit = records.player_unit(player, ids[index]);
                Some(MemberChange::Add(group, records.snapshot(unit).complex))
            }
            Self::Add { group, ids, toggle } => {
                let unit = records.player_unit(player, ids[index] as u32)?;
                let complex = records.snapshot(unit).complex?;
                let c = records.snapshot(complex);
                if !go::contains(world, group, complex) && c.built && c.unit_type != TYPE_PATH_POINT {
                    Some(MemberChange::Add(group, Some(complex)))
                } else {
                    toggle.then_some(MemberChange::Remove(group, complex))
                }
            }
        }
    }
}

/// `UpdateSelection(unit, flag)`: a unit with the flag empties the selection first; the unit becomes the viewed one
/// (the reference moves).
pub fn update_selection<H: SelectionHost>(
    h: &mut H,
    player: PlayerHandle,
    unit: Option<UnitHandle>,
    flag: bool,
    sim_world: &mut crate::World,
) {
    if unit.is_some() && flag {
        go::clear_active_selection(h, player, sim_world);
    }
    h.replace_view(player, unit, sim_world);
}

enum Selection {
    Join(UnitHandle),
    /// The unit has no complex unit: the view closes and nothing joins.
    Missing,
    View,
    Unchanged(bool),
}

impl Selection {
    fn decide(
        world: &crate::World,
        records: &impl SelectionRecords,
        player: PlayerHandle,
        u: &go::GroupUnit,
        flag: bool,
    ) -> Self {
        if flag && u.player != Some(player) {
            if records.selection_pair(player).active.is_some_and(|g| go::first_unit(world, g).is_some()) {
                return Self::Unchanged(false);
            }
            Self::View
        } else if u.has_tile_node {
            u.complex.map_or(Self::Missing, Self::Join)
        } else if !flag && records.selection_pair(player).active.is_none_or(|g| go::len(world, g) == 0) {
            Self::View
        } else {
            Self::Unchanged(true)
        }
    }

    fn apply(
        self,
        h: &mut impl SelectionHost,
        player: PlayerHandle,
        unit: UnitHandle,
        sim_world: &mut crate::World,
    ) -> bool {
        match self {
            Self::Join(complex) => {
                h.replace_view(player, None, sim_world);
                // Releasing a viewed unit can replace the active group.
                h.edit_members(player, SelectionMembers::Join(complex), sim_world);
            }
            Self::Missing => {
                h.replace_view(player, None, sim_world);
            }
            Self::View => update_selection(h, player, Some(unit), true, sim_world),
            Self::Unchanged(result) => return result,
        }
        true
    }
}

/// `TrySelectUnit(unit, flag)`: own units join the selection, foreign units can be viewed.
pub fn try_select_unit<H: SelectionHost>(
    h: &mut H,
    player: PlayerHandle,
    unit: UnitHandle,
    flag: bool,
    sim_world: &mut crate::World,
) -> bool {
    SelectionStep::Attempt { player, unit, flag, selected_owner: None, resource: false }.run(h, sim_world)
}

/// `SelectUnit(id, flag, new_group)`.
pub fn select_unit<H: SelectionHost>(
    h: &mut H,
    player: PlayerHandle,
    id: i64,
    flag: bool,
    new_group: bool,
    sim_world: &mut crate::World,
) {
    select_id(h, player, id as u32, flag, GroupChoice::Explicit(new_group), sim_world);
}

/// Adding a unit starts a new selection when its owner differs.
pub fn add_unit_to_selected<H: SelectionHost>(
    h: &mut H,
    player: PlayerHandle,
    id: i64,
    flag: bool,
    sim_world: &mut crate::World,
) {
    select_id(h, player, id as u32, flag, GroupChoice::ByOwner, sim_world);
}

enum GroupChoice {
    Explicit(bool),
    ByOwner,
}

fn select_id(
    h: &mut impl SelectionHost,
    player: PlayerHandle,
    id: u32,
    flag: bool,
    choice: GroupChoice,
    sim_world: &mut crate::World,
) {
    SelectionStep::Resolve { player, id, flag, choice }.run(h, sim_world);
}

/// Only retain handles across view and group notifications. A destructor
/// may replace the group or change the visibility of the selected unit.
enum SelectionStep {
    Resolve {
        player: PlayerHandle,
        id: u32,
        flag: bool,
        choice: GroupChoice,
    },
    Candidate {
        player: PlayerHandle,
        unit: UnitHandle,
        flag: bool,
    },
    Attempt {
        player: PlayerHandle,
        unit: UnitHandle,
        flag: bool,
        selected_owner: Option<Option<PlayerHandle>>,
        resource: bool,
    },
    Deselect(DeselectTarget),
}

enum SelectionWork {
    Reset {
        player: PlayerHandle,
        unit: Option<UnitHandle>,
        flag: bool,
        clear: bool,
    },
    Apply {
        player: PlayerHandle,
        unit: UnitHandle,
        choice: Selection,
    },
    Candidate {
        player: PlayerHandle,
        unit: UnitHandle,
        flag: bool,
        owner: Option<Option<PlayerHandle>>,
        first: Option<Selection>,
        resource: bool,
    },
    Deselect(PlayerHandle, Deselect),
}

impl SelectionStep {
    fn read(mut self, world: &crate::World, records: &impl SelectionRecords) -> Option<SelectionWork> {
        loop {
            match self {
                Self::Resolve { player, id, flag, choice } => {
                    let unit = records.member_by_id(id);
                    let reset = match choice {
                        GroupChoice::Explicit(reset) => reset,
                        GroupChoice::ByOwner if unit.is_none() => return None,
                        GroupChoice::ByOwner if flag => {
                            let owner = records.player_id(records.snapshot(unit).player);
                            let first = records.selection_pair(player).active.and_then(|g| go::first_unit(world, g));
                            owner != records.player_id(player)
                                || first.is_none()
                                || records.player_id(records.snapshot(first).player) != owner
                        }
                        GroupChoice::ByOwner => false,
                    };

                    if reset || records.viewed_unit(player).is_some() || world.has_outputs() {
                        return Some(SelectionWork::Reset { player, unit, flag, clear: reset });
                    }
                    self = Self::Candidate { player, unit: unit?, flag };
                }
                Self::Candidate { player, unit, flag } => {
                    let u = records.selection_candidate(unit)?;
                    if u.unit_type == TYPE_VOLCANO {
                        return None;
                    }
                    let path = u.unit_type == TYPE_PATH_POINT;
                    let visible = path
                        || (u.hit_points > 0
                            && (!flag
                                || records.sees_all(player)
                                || u.player == Some(player)
                                || !records.has_doppelganger(player, unit)));
                    let first = visible.then(|| Selection::decide(world, records, player, &u, flag));
                    let resource = !path && u.resource_amount > 0 && u.unit_type != TYPE_FARM;

                    if first.is_none() && resource && !world.has_outputs() {
                        self = Self::Attempt { player, unit, flag, selected_owner: None, resource: true };
                        continue;
                    }
                    return Some(SelectionWork::Candidate {
                        player,
                        unit,
                        flag,
                        owner: (!path).then_some(u.player),
                        first,
                        resource,
                    });
                }
                Self::Attempt { player, unit, flag, selected_owner, resource } => {
                    if resource
                        && (selected_owner.is_some_and(|owner| records.player_id(owner) == 0)
                            || records.has_doppelganger(player, unit))
                    {
                        return None;
                    }
                    let choice = Selection::decide(world, records, player, &records.snapshot(unit), flag);
                    return Some(SelectionWork::Apply { player, unit, choice });
                }
                Self::Deselect(target) => return target.read(world, records),
            }
        }
    }

    fn run(mut self, h: &mut impl SelectionHost, sim_world: &mut crate::World) -> bool {
        loop {
            let Some(work) = self.read(sim_world, h.records(sim_world)) else {
                return false;
            };
            match work {
                SelectionWork::Reset { player, unit, flag, clear } => {
                    h.replace_view(player, None, sim_world);
                    if clear {
                        go::clear_active_selection(h, player, sim_world);
                    }
                    let Some(unit) = unit else { return false };
                    self = Self::Candidate { player, unit, flag };
                }
                SelectionWork::Apply { player, unit, choice } => return choice.apply(h, player, unit, sim_world),
                SelectionWork::Candidate { player, unit, flag, owner, first, resource } => {
                    let selected = first.is_some_and(|choice| choice.apply(h, player, unit, sim_world));
                    let Some(owner) = owner else {
                        return selected;
                    };
                    if selected && owner == Some(player) {
                        h.play_sound(player, Speaker::Unit(unit), Sound::Selection, sim_world);
                        return true;
                    }
                    if !resource {
                        return selected;
                    }
                    self =
                        Self::Attempt { player, unit, flag, selected_owner: selected.then_some(owner), resource: true };
                }
                SelectionWork::Deselect(player, change) => {
                    change.apply(h, player, sim_world);
                    return true;
                }
            }
        }
    }
}

/// `AddUnitsToSelectedGroup(ids)` (`toggle` false) and `AddAndRemoveUnitsFromSelectedGroup(ids)` (true): the
/// player's built units not selected yet (not path points) added, the others (when toggling) removed; the last added
/// plays its sound during a local selection.
pub fn add_units<H: SelectionHost>(
    h: &mut H,
    player: PlayerHandle,
    ids: &[i32],
    toggle: bool,
    sim_world: &mut crate::World,
) {
    let Some(group) = h.replace_view(player, None, sim_world) else {
        return;
    };
    let last = h.edit_members(player, SelectionMembers::Add { group, ids, toggle }, sim_world);
    if let Some(last) = last {
        h.play_sound(player, Speaker::Unit(last), Sound::Selection, sim_world);
    }
}

/// `SelectUnits(ids)`: the selection emptied, then the pick's units (`EESelectPick`) added; the last plays its sound
/// during a local selection.
pub fn select_units<H: SelectionHost>(h: &mut H, player: PlayerHandle, ids: &[i32], sim_world: &mut crate::World) {
    let Some(group) = h.replace_view(player, None, sim_world) else {
        return;
    };
    go::clear(h, group, sim_world);
    let ids32: Vec<u32> = ids.iter().map(|&i| i as u32).collect();
    let last = h.edit_members(player, SelectionMembers::Pick { group, ids: &ids32 }, sim_world);
    if let Some(last) = last {
        h.play_sound(player, Speaker::Unit(last), Sound::Selection, sim_world);
    }
}

enum Deselect {
    Remove(go::SelectionPair, UnitHandle),
    ClearView,
}

impl Deselect {
    fn decide(records: &impl SelectionRecords, player: PlayerHandle, unit: Option<UnitHandle>) -> Option<Self> {
        let viewed = records.viewed_unit(player);
        let complex = records.snapshot(unit).complex;
        match complex {
            Some(complex) if unit != viewed => Some(Self::Remove(records.selection_pair(player), complex)),
            _ => viewed.map(|_| Self::ClearView),
        }
    }
    fn apply(self, h: &mut impl SelectionHost, player: PlayerHandle, sim_world: &mut crate::World) {
        match self {
            Self::Remove(groups, complex) => {
                for group in [groups.active, groups.selected].into_iter().flatten() {
                    go::remove_unit(h, group, complex, sim_world);
                }
            }
            Self::ClearView => {
                h.replace_view(player, None, sim_world);
            }
        }
    }
}

/// `DeselectUnit(unit)`: remove from both groups or release the viewed unit. No unit also closes the view.
pub fn deselect_unit<H: SelectionHost>(
    h: &mut H,
    player: PlayerHandle,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    deselect(h, DeselectTarget::Handle { player, unit }, sim_world);
}

/// A kill can change ownership. Use the same snapshot for the current
/// player and its viewed unit and selection groups.
#[cfg(not(test))]
pub(crate) fn deselect_owned_unit(h: &mut impl SelectionHost, unit: UnitHandle, sim_world: &mut crate::World) {
    deselect(h, DeselectTarget::Owned(unit), sim_world);
}

pub fn remove_unit_from_selected<H: SelectionHost>(
    h: &mut H,
    player: PlayerHandle,
    id: i64,
    sim_world: &mut crate::World,
) {
    deselect(h, DeselectTarget::Saved { player, id: id as u32 }, sim_world);
}

enum DeselectTarget {
    Handle {
        player: PlayerHandle,
        unit: Option<UnitHandle>,
    },
    Saved {
        player: PlayerHandle,
        id: u32,
    },
    #[cfg(not(test))]
    Owned(UnitHandle),
}

fn deselect(h: &mut impl SelectionHost, target: DeselectTarget, sim_world: &mut crate::World) {
    SelectionStep::Deselect(target).run(h, sim_world);
}

impl DeselectTarget {
    fn read(self, _world: &crate::World, records: &impl SelectionRecords) -> Option<SelectionWork> {
        let (player, unit) = match self {
            DeselectTarget::Handle { player, unit } => (player, unit),
            #[cfg(not(test))]
            DeselectTarget::Owned(unit) => {
                let id = _world.units().get_by_handle(unit).and_then(|u| u.rts.mPlayer);
                (_world.player_key(id?)?, Some(unit))
            }
            DeselectTarget::Saved { player, id } => (player, Some(records.member_by_id(id)?)),
        };

        Some(SelectionWork::Deselect(player, Deselect::decide(records, player, unit)?))
    }
}

impl super::step::UnitStep<'_> {
    pub(super) fn install_view(mut self, player: PlayerHandle) {
        let unit = self.handle;
        super::player::with_player_mut_in(self.world, player, |p| {
            p.objects.mViewedUnit = super::player_objects::RtsUnitHandle::from_raw(UnitHandle::opt_raw(unit));
        });
        if unit.is_some() {
            self.retain();
        }
    }
}

/// Resolve a speaker after any random draw observer, in the edit that checks the delay.
pub enum Speaker {
    Unit(UnitHandle),
    Live(u32),
    Member { group: crate::ids::GroupId, index: usize },
}

impl Speaker {
    pub(super) fn resolve(self, world: &crate::World) -> Option<UnitHandle> {
        match self {
            Self::Unit(unit) => Some(unit),
            Self::Live(id) => UnitHandle::from_raw(crate::units::ffi::UnitLookup::Live.resolve_in(world, id)),
            Self::Member { group, index } => go::unit_at(world, group, index),
        }
    }

    #[cfg(not(test))]
    pub(super) fn queue(self, world: &mut crate::World, player: PlayerHandle, cue: Sound) {
        use ee_data::world_constants::EEWorldConstant;
        if cue == Sound::Acknowledgement {
            let (active, last) = crate::units::player::with_player_in(world, player, |p| {
                (p.objects.mActiveGroup, (p.fields.mLastAcknowledgedGroup, p.fields.mLastAcknowledgementTime))
            })
            .unwrap_or_default();
            let change = active.map_or(0, |id| go::change_time_of(world, id));
            let now = world.shared.clock.presentation_ms();
            let delay = if change == last.0 {
                world.data.entry(EEWorldConstant::kWorldAcknowledgementDelay as u32).mLongValue as u32
            } else {
                0
            };
            if !acknowledgement_due(last, change, now, delay) {
                return;
            }
            crate::units::player::with_player_mut_in(world, player, |p| {
                p.fields.mLastAcknowledgedGroup = change;
                p.fields.mLastAcknowledgementTime = now as i32;
            });
        }
        let unit = UnitHandle::opt_u64(self.resolve(world));
        crate::units::upgrade_media::GroupCue::Command { unit: UnitHandle::from_u64(unit), cue }
            .queue_in(world, player.raw_u64());
    }

    pub(super) fn play(self, h: &mut impl SelectionHost, player: PlayerHandle, sim_world: &mut crate::World) {
        h.play_sound(player, self, Sound::Acknowledgement, sim_world);
    }
}

/// Draw exactly once for each nonempty group, even during the acknowledgement delay.
pub(super) fn acknowledgement_member<R>(
    owner: &dyn crate::world::game_hooks::GameWorld,
    group: crate::ids::GroupId,
    apply: impl Fn(&mut crate::World, Speaker) -> R,
    sim_world: &mut crate::World,
) -> Option<R> {
    use crate::world::game_hooks::DrawStep::{Done, Probe, Read};
    owner.draw_phase(
        |world, resumed| {
            let (count, draw) = match resumed {
                Some(pair) => pair,
                None => {
                    let count = go::len(world, group);
                    if count == 0 {
                        return Read(None);
                    }
                    match world.try_gameplay_draw() {
                        Ok(draw) => (count, draw),
                        Err(wait) => return Probe(count, wait),
                    }
                }
            };
            let index = ee_base::random::RandomStream::integer_from_draw(draw, 0, (count - 1) as i32) as usize;
            Done(Some(apply(world, Speaker::Member { group, index })))
        },
        sim_world,
    )
}

#[cfg(not(test))]
pub(super) fn acknowledge_group(
    owner: &dyn crate::world::game_hooks::GameWorld,
    player: PlayerHandle,
    group: crate::ids::GroupId,
    sim_world: &mut crate::World,
) {
    acknowledgement_member(
        owner,
        group,
        |world, speaker| speaker.queue(world, player, Sound::Acknowledgement),
        sim_world,
    );
}

/// `PlayAcknowledgement(unit)`: the unit's acknowledgement, at most once per delay for the same selection.
pub fn play_acknowledgement<H: SelectionHost>(
    h: &mut H,
    player: PlayerHandle,
    unit: UnitHandle,
    sim_world: &mut crate::World,
) {
    Speaker::Unit(unit).play(h, player, sim_world)
}

/// A changed selection always plays. The same selection must pass the
/// delay even if the presentation clock has wrapped around.
pub(super) fn acknowledgement_due(last: (i32, i32), change: i32, now: u32, delay: u32) -> bool {
    last.0 != change || now.wrapping_sub(last.1 as u32) > delay
}

/// Preserve the initial class count but re-read the player slots after every
/// media callback. A reloaded upgrade can replace a later slot.
#[derive(Default)]
pub struct UpgradeCursor {
    next: usize,
    end: Option<usize>,
}
impl UpgradeCursor {
    pub(crate) fn advance(&mut self, count: usize, slots: &[u64]) -> Option<crate::ids::StatsHandle> {
        let end = *self.end.get_or_insert(count);
        while self.next < end {
            let index = self.next;
            self.next += 1;
            if let Some(handle) = slots.get(index).and_then(|&h| crate::ids::StatsHandle::from_u64(h)) {
                return Some(handle);
            }
        }
        None
    }
}

#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub struct UpgradeValues {
    pub flight: i32,
    pub hit_points: i32,
    pub kind: i32,
    pub unit_type: i64,
}

/// Read the roster in the edit that finishes the upgrade. Each member is
/// checked again after previous members' hit-point and area-effect callbacks.
pub(super) struct UpgradeBatch {
    before: UpgradeValues,
    after: UpgradeValues,
    units: std::vec::IntoIter<UnitHandle>,
    resume_flight: Option<UnitHandle>,
    effects: Option<super::cu_world::UnitEffects>,
}

impl UpgradeBatch {
    pub(super) fn prepare(
        records: &impl GroupRecords,
        player: PlayerHandle,
        before: UpgradeValues,
        after: UpgradeValues,
    ) -> Option<Self> {
        if before.hit_points == after.hit_points && before.flight == after.flight && before.kind == after.kind {
            return None;
        }
        Some(Self {
            before,
            after,
            units: records.player_units(player).into_iter(),
            resume_flight: None,
            effects: None,
        })
    }
}

/// A value scaled from `old` to `new` as the original did: `(float)value / old * new`, rounded up (`UMCeil`).
fn rescale(value: i32, old: i32, new: i32) -> i32 {
    let scaled = (value as f32 / old as f32) * new as f32;
    crate::units::load::um_ceil(scaled) as f32 as i32
}

pub(super) fn scaled_flight(value: i32, old: i32, new: i32) -> Option<i32> {
    let result = rescale(value, old, new);
    (result > 0).then_some(result)
}

impl super::step::UnitStep<'_> {
    /// Re-resolve after the hit-point callback. A depleted aircraft stays depleted.
    pub(super) fn rescale_flight_time(self, old: i32, new: i32) {
        let Some(unit) = self.key.and_then(|id| self.world.units_mut().get_mut(id)) else { return };
        let time = &mut unit.complex.mFlightTime;
        if let Some(value) = scaled_flight(*time, old, new) {
            *time = value;
        }
    }
}

pub(super) struct MemberUpgrade {
    pub complex: Option<UnitHandle>,
    pub hit_points: Option<i32>,
}

impl MemberUpgrade {
    pub(super) fn plan(
        records: &impl GroupRecords,
        unit: UnitHandle,
        before: UpgradeValues,
        after: UpgradeValues,
    ) -> Option<Self> {
        let u = records.snapshot(unit);
        if u.unit_type != after.unit_type {
            return None;
        }
        let complex = u.complex;
        let hit_points = (before.hit_points != after.hit_points && complex.is_none_or(|c| records.snapshot(c).built))
            .then(|| rescale(u.hit_points as i32, before.hit_points, after.hit_points))
            .filter(|v| *v > 0);
        Some(Self { complex, hit_points })
    }
}

pub(super) enum UpgradeAction {
    Media(crate::ids::StatsHandle, [(super::upgrade_media::MediaSlot, usize); 7]),
    Panel(crate::world::ui_posts::IconRefresh),
    AreaEffects(super::cu_world::EffectWork),
}

impl UpgradeBatch {
    fn advance(&mut self, world: &mut crate::World) -> Option<UpgradeAction> {
        loop {
            if let Some(effects) = &mut self.effects {
                if let Some(work) = effects.advance(world) {
                    return Some(UpgradeAction::AreaEffects(work));
                }
                self.effects = None;
            }
            let complex = if let Some(complex) = self.resume_flight.take() {
                complex
            } else {
                let unit = self.units.next()?;
                let Some(plan) = MemberUpgrade::plan(world, unit, self.before, self.after) else { continue };
                if let Some(hp) = plan.hit_points {
                    if let Some(panel) = super::eu_body::set_points_in(world, unit.raw_u64(), i64::from(hp)) {
                        self.resume_flight = plan.complex;
                        return Some(UpgradeAction::Panel(panel));
                    }
                }
                let Some(complex) = plan.complex else { continue };
                complex
            };
            if self.before.flight != self.after.flight {
                super::step::UnitStep::for_tick(world, complex)
                    .rescale_flight_time(self.before.flight, self.after.flight);
            }
            if self.before.kind != self.after.kind {
                self.effects = Some(super::cu_world::UnitEffects::rebuild(Some(complex)));
            }
        }
    }
}

/// Keep the class bound fixed, but resolve the next slot only after all
/// media, panel and area-effect callbacks for the preceding class.
#[derive(Default)]
pub(super) struct UpgradeRefresh {
    cursor: UpgradeCursor,
    pending: Option<super::uc_rest::PreparedUpgrade>,
    members: Option<UpgradeBatch>,
}

impl UpgradeRefresh {
    pub(super) fn advance(&mut self, world: &mut crate::World, player: PlayerHandle) -> Option<UpgradeAction> {
        if let Some(next) = self.pending.take() {
            let before = next.before;
            let after = next.finish(world);
            self.members = UpgradeBatch::prepare(world, player, before, after);
        }
        if let Some(batch) = &mut self.members {
            if let Some(action) = batch.advance(world) {
                return Some(action);
            }
            self.members = None;
        }
        loop {
            let next = super::uc_rest::PreparedUpgrade::next(world, Some(player), &mut self.cursor)?;
            if let Some(slots) = next.media {
                let handle = next.handle;
                self.pending = Some(next);
                return Some(UpgradeAction::Media(handle, slots));
            }
        }
    }
}

/// Media replacements run in slot order outside the player's arena borrow.
#[cfg(not(test))]
impl UpgradeAction {
    pub(super) fn deliver(self, owner: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) {
        match self {
            UpgradeAction::Media(handle, slots) => {
                for (slot, value) in slots {
                    super::upgrade_media::game::set_slot(owner, handle, slot, value as u64, sim_world);
                }
            }
            UpgradeAction::Panel(panel) => panel.deliver(sim_world),
            UpgradeAction::AreaEffects(work) => work.deliver(owner, sim_world),
        }
    }
}

#[test]
fn installing_a_view_publishes_the_same_unit_it_retains() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let mut owner = Box::new(crate::world::Player::new());
    let player = world.name_player(&mut owner);
    world.set_player(crate::ids::PlayerId::new(1).unwrap(), owner);
    let (id, handle) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let count = world.units().holders(id).unwrap();
    UnitStep::for_tick(&mut world, handle).install_view(player);
    assert_eq!(world.player_by_handle(player).unwrap().objects.mViewedUnit.raw() as u64, handle);
    assert_eq!(world.units().holders(id), Some(count + 1));
    UnitStep::for_tick(&mut world, 0).install_view(player);
    assert_eq!(world.player_by_handle(player).unwrap().objects.mViewedUnit.raw(), 0);
    assert_eq!(world.units().holders(id), Some(count + 1));
}

#[test]
fn upgrade_resumes_after_the_panel_and_refreshes_later_members_after_area_effects() {
    use crate::ids::{ClassId, PlayerId, TileNodeHandle};
    use crate::units::player_objects::UnitPtrHandle;
    use crate::world::{game_hooks::GameSession, group::GroupKind, view_tests::FakeWorld, WorldView};

    let mut world = crate::World::new();
    let slot = PlayerId::new(1).unwrap();
    let class = ClassId::new(1);
    let mut base = crate::world::UnitClass::new();
    base.fields.mUnitType = 7;
    world.unit_classes_mut().insert(class, base);
    let mut stats = crate::world::UnitClassUpgrade::new(Some(class));
    stats.fields.mAreaEffectTemplates = [3, 0, 0, 0];
    let stats = Some(world.register_upgrade(stats));
    let [(first, handle), (second, other)] = [1, 2].map(|id| {
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.mObjectKind.mValue = super::kinds::EE_OBJECT_COMPLEX_UNIT;
        unit.rts.mUnitID = id;
        unit.rts.mPlayer = Some(slot);
        unit.rts.mTileNode = TileNodeHandle::from_u64(1);
        unit.unit.mUnitClass = Some(class);
        unit.unit.mStats = stats;
        unit.unit.mHitPoints = 7;
        unit.complex.mIsBuilt = true;
        unit.complex.mFlightTime = 5;
        let (key, unit) = world.units_mut().insert(unit, false);
        world.units_mut().get_mut(key).unwrap().unit.mComplexUnit = Some(key);
        (key, unit)
    });
    world.units_mut().get_mut(first).unwrap().rts.mNext = Some(second);
    let mut pl = Box::new(crate::world::Player::new());
    let player = world.name_player(&mut pl);
    pl.objects.mFirstUnit = UnitPtrHandle::from_raw(handle as usize);
    let selected = go::new_in(&mut world, GroupKind::Selected, player, 0);
    world.groups_mut().get_mut(selected).unwrap().units.push(UnitHandle::from_u64(handle).unwrap());
    pl.objects.mSelectedGroup = Some(selected);
    let mut header = FakeWorld::default();
    header.fields.mCurrentPlayer = 1;
    header.rts.mNumPlayers = 2;
    header.rts.mPlayers[1] = world.name_player(&mut pl).raw();
    GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
    world.set_player(slot, pl);

    let before = UpgradeValues { flight: 10, hit_points: 10, kind: 0, unit_type: 7 };
    let after = UpgradeValues { flight: 20, hit_points: 30, kind: 1, unit_type: 7 };
    let mut refresh =
        UpgradeRefresh { members: UpgradeBatch::prepare(&world, player, before, after), ..Default::default() };
    let Some(UpgradeAction::Panel(panel)) = refresh.advance(&mut world, player) else {
        panic!("the selected unit posts its changed health before flight adjustment");
    };
    panel.deliver(&mut world);
    assert!(matches!(
        world.take_outputs().unwrap()[..],
        [crate::world::outputs::Output::Ui(crate::world::ui_posts::UiPost::IconBar)]
    ));
    let unit = world.units_mut().get_mut(first).unwrap();
    assert_eq!((unit.unit.mHitPoints, unit.complex.mFlightTime), (21, 5));
    unit.complex.mFlightTime = 6;
    assert!(
        matches!(refresh.advance(&mut world, player), Some(UpgradeAction::AreaEffects(super::cu_world::EffectWork::Install(u, _))) if u == UnitHandle::from_u64(handle))
    );
    assert_eq!(world.units().get(first).unwrap().complex.mFlightTime, 12);
    let unit = world.units_mut().get_mut(second).unwrap();
    assert_eq!((unit.unit.mHitPoints, unit.complex.mFlightTime), (7, 5));
    // No second panel. The area-effect callback changed the next member's health.
    unit.unit.mHitPoints = 3;
    assert!(
        matches!(refresh.advance(&mut world, player), Some(UpgradeAction::AreaEffects(super::cu_world::EffectWork::Install(u, _))) if u == UnitHandle::from_u64(other))
    );
    let unit = world.units().get(second).unwrap();
    assert_eq!((unit.unit.mHitPoints, unit.complex.mFlightTime), (9, 10));
    assert!(refresh.advance(&mut world, player).is_none());
    assert!(UpgradeBatch::prepare(&world, player, after, after).is_none());
}

#[test]
fn view_replacement_preserves_the_group_and_releases_before_installing() {
    use super::player_objects::RtsUnitHandle;
    let mut world = crate::World::new();
    let (_, old) = world.units_mut().insert(Box::new(crate::world::Unit::new(false)), false);
    let (id, next) = world.units_mut().insert(Box::new(crate::world::Unit::new(false)), false);
    let mut pl = Box::new(crate::world::Player::new());
    pl.objects.mActiveGroup = Some(crate::ids::GroupId::from_parts(7, 1));
    pl.objects.mViewedUnit = RtsUnitHandle::from_raw(old as usize);
    let player = world.register_unplaced_player(pl);
    let mut change = ViewReplacement::new(player, UnitHandle::from_u64(next));
    assert_eq!(change.advance(&mut world).unwrap_err().unit, UnitHandle::from_u64(old));
    assert_eq!(world.viewed_unit(player.raw_u64()), UnitHandle::from_u64(old));
    assert_eq!(world.units().holders(id), Some(1));
    // Destruction can replace the active group. The caller still needs the
    // original group for the remainder of its selection command.
    world.player_by_handle_mut(player).unwrap().objects.mActiveGroup = Some(crate::ids::GroupId::from_parts(12, 1));
    assert_eq!(change.advance(&mut world).unwrap().unwrap().index(), 7);
    assert_eq!(world.viewed_unit(player.raw_u64()), UnitHandle::from_u64(next));
    assert_eq!(world.units().holders(id), Some(2));
    // A retained old view needs no destructor or second edit.
    assert_eq!(ViewReplacement::new(player, None).advance(&mut world).unwrap().unwrap().index(), 12);
    assert_eq!(world.viewed_unit(player.raw_u64()), None);
    assert_eq!(world.units().holders(id), Some(1));
}

#[test]
fn absent_active_group_skips_membership_without_blocking_view_changes() {
    let mut world = crate::World::new();
    let player = world.register_unplaced_player(Box::new(crate::world::Player::new()));
    assert!(SelectionMembers::Join(UnitHandle::fixture(1)).resolve(0, &world, &world, player).is_none());
    assert!(ViewReplacement::new(player, None).advance(&mut world).unwrap().is_none());
    assert!(go::SelectionCopy::for_player(&world, &world, player).is_none());
    assert!(go::GroupSource::Saved { player, index: -1 }.resolve(&world).is_none());
}
