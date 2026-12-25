//! The groups in a saved game.

use super::*;
use ee_base::fs;

/// `Load(major, minor, file)` (virtual): the formation kind (8 keeps it) and the unit ids (`RepairPointers` makes
/// them units); a selection then its saved group's index. The first read error.
pub(in crate::units) fn load<F: SaveIo + ?Sized>(world: &mut World, g: GroupId, file: &mut F) -> fs::Result<()> {
    let mut kind: u32 = NO_FORMATION;
    // The count read supersedes the formation read, even if it failed.
    let _ = file.read_ulong(&mut kind);
    if let Some(kind) = FormationKind::from_id(kind) {
        GroupSetup::Assign { group: g, source: FormationSource::New(kind) }.apply_in(world);
    }
    for _ in 0..file.read_word()? {
        // A short read still stores the partially decoded member.
        let mut id = 0;
        let result = file.read_ulong(&mut id);
        live_group(world, g).saved_units.push(id);
        result?;
    }
    if group_in(world, g).kind == GroupKind::Selected {
        let mut index = 0;
        let result = file.read_ulong(&mut index);
        SelectionChange { group: g, saved: Some(HotKeyLink::Slot(index as i32)), stamp: false }.apply_in(world);
        result?;
    }
    Ok(())
}

fn formation_number(kind: Option<FormationKind>) -> u32 {
    kind.map_or(NO_FORMATION, |kind| kind as u32)
}

/// `Save(major, minor, file)` (virtual): the formation kind (8 for none), the unit count and ids; a selection then
/// its saved group's index (the last hot-key slot holding it, -1 for none). The first write error.
pub(in crate::units) fn save<F: SaveIo + ?Sized>(
    world: &World,
    records: &impl GroupRecords,
    g: GroupId,
    file: &mut F,
) -> fs::Result<()> {
    let group = group_in(world, g);
    let kind = group.formation.map(|formation| formations::formation_fields_in(world, formation).kind);
    file.write_ulong(formation_number(kind))?;
    file.write_ulong(group.units.len() as u32)?;
    for &unit in &group.units {
        file.write_ulong(records.snapshot(unit).id as u32)?;
    }
    if group.kind == GroupKind::Selected {
        let index = records.player_group_slots(group.player).saved_index(group.saved_group);
        file.write_ulong(index)?;
    }
    Ok(())
}

/// `RepairPointers(major, minor)` (virtual): the loaded ids back to units (its kind's Add; the ids no unit has
/// dropped); a selection then its saved group from its index (-1: none) and its outlines. 0.
pub(in crate::units) fn repair_pointers(
    h: &mut impl GroupHost,
    source: GroupSource,
    sim_world: &mut crate::World,
) -> i32 {
    h.add_members(source, MemberBatch::Restore, sim_world);
    OK
}

pub(super) fn keep_member(kind: GroupKind, player: Option<PlayerHandle>, u: &GroupUnit) -> bool {
    match kind {
        GroupKind::Saved => u.valid && u.hit_points > 0 && u.player == player,
        GroupKind::Selected => {
            u.valid
                || u.has_tile
                || (u.category.is_some()
                    && Role::Airplane.is_of(u.set_roles, u.unit_type, u.category)
                    && u.container.is_some())
        }
        GroupKind::Active => u.valid && u.hit_points > 0,
    }
}

// ---- the active groups in a saved game (save 0.279, EESaveHasActiveGroups)

/// A path request as the saved game holds it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SavedRequest {
    pub key: i32,
    pub unit_ids: Vec<i32>,
    pub flags_player: i32,
    pub flags: [bool; 17],
    pub l30: i32,
    pub request: crate::astar::pm::RequestRecord,
}

/// An active group as the saved game holds it (every member but its goal, which only the command that made the
/// group reads).
#[derive(Clone, Debug, PartialEq)]
pub struct SavedGroup {
    /// the id, whether the unit's `active_group` is this group
    pub units: Vec<(i32, bool)>,
    pub formation: Option<SavedFormation>,
    pub type_counts: Vec<(ClassId, i32)>,
    pub kind_flags: UnitKinds,
    pub action: EEUnitActionID,
    pub destinations: Vec<(u32, [f32; 3])>,
    pub u48: Vec<[f32; 3]>,
    pub u58: Vec<[f32; 3]>,
    pub values: [f32; 17],
    pub flags: [bool; 4],
    pub requests: Vec<SavedRequest>,
}

impl Default for SavedGroup {
    fn default() -> Self {
        SavedGroup {
            units: Vec::new(),
            formation: None,
            type_counts: Vec::new(),
            kind_flags: UnitKinds::NONE,
            action: EEUnitActionID::kActionInvalid,
            destinations: Vec::new(),
            u48: Vec::new(),
            u58: Vec::new(),
            values: [0.0; 17],
            flags: [false; 4],
            requests: Vec::new(),
        }
    }
}

/// The saved game's path requests (`EESaveAutoPathRequest`, `EELoadAutoPathRequest`).
pub trait SavedPaths {
    #[cfg(test)]
    fn before_group(&mut self, _world: &mut crate::World) {}
    fn save_path(&mut self, path: &crate::astar::pm::RequestRecord);
    fn load_path(&mut self) -> Result<crate::astar::pm::RequestRecord, i32>;
}

fn write_point<F: SaveIo + ?Sized>(file: &mut F, p: &[f32; 3]) {
    for &v in p {
        let _ = file.write_float(v);
    }
}

fn read_point<F: SaveIo + ?Sized>(file: &mut F, p: &mut [f32; 3]) -> fs::Result<()> {
    p.iter_mut().try_for_each(|value| file.read_float(value))
}

/// A single group is frozen before any file or path callbacks.
struct ActiveSave {
    units: Vec<(i32, bool)>,
    formation: Option<SavedFormation>,
    counts: Vec<(ClassId, i64)>,
    kind_flags: UnitKinds,
    fields: EeUnitsActiveGroupFields,
    u48: Vec<[f32; 3]>,
    u58: Vec<[f32; 3]>,
    destinations: Vec<(u32, [f32; 3])>,
    requests: Vec<(i64, PathRequest, crate::astar::pm::RequestRecord)>,
}

impl ActiveSave {
    pub(super) fn read(world: &World, records: &impl GroupRecords, g: GroupId) -> Self {
        let gr = group_in(world, g);
        let units = gr
            .units
            .iter()
            .map(|&unit| {
                let info = records.snapshot(unit);
                (info.id as i32, info.active_group == Some(g))
            })
            .collect();
        let formation = gr.formation.map(|formation| {
            let f = formations::formation_fields_in(world, formation);
            let mut orientation = [0.0; 16];
            orientation.copy_from_slice(f.orientation.as_flattened());
            SavedFormation { kind: Some(f.kind), orientation, center: f.center, heading: f.heading, b5c: f.b5c }
        });
        let requests = gr
            .requests
            .iter()
            .filter_map(|(&key, r)| {
                let path = request::get_in(world, r.path?).expect("live path request");
                Some((key, r.clone(), path.record()))
            })
            .collect();
        ActiveSave {
            units,
            formation,
            counts: type_counts(world, g),
            kind_flags: gr.kind_flags,
            fields: gr.fields,
            u48: gr.u48.clone(),
            u58: gr.u58.clone(),
            destinations: destinations(world, g),
            requests,
        }
    }

    fn write<F: SaveIo + SavedPaths + ?Sized>(self, file: &mut F) {
        let _ = file.write_ulong(self.units.len() as u32);
        for (id, member) in self.units {
            let _ = file.write_long(id);
            let _ = file.write_bool(member);
        }
        let _ = file.write_ulong(formation_number(self.formation.and_then(|f| f.kind)));
        if let Some(s) = self.formation {
            for &v in &s.orientation {
                let _ = file.write_float(v);
            }
            write_point(file, &s.center);
            let _ = file.write_float(s.heading);
            let _ = file.write_bool(s.b5c);
        }
        let counts = self.counts;
        let _ = file.write_ulong(counts.len() as u32);
        for (k, v) in counts {
            let _ = file.write_long(k.raw().into());
            let _ = file.write_long(v as i32);
        }
        let f = self.fields;
        let _ = file.write_long(self.kind_flags.bits() as i32);
        let _ = file.write_long(f.action as i32);
        let destinations = self.destinations;
        let _ = file.write_ulong(destinations.len() as u32);
        for (id, p) in &destinations {
            let _ = file.write_ulong(*id);
            write_point(file, p);
        }
        for list in [self.u48, self.u58] {
            let _ = file.write_ulong(list.len() as u32);
            for p in &list {
                write_point(file, p);
            }
        }
        for v in f.values() {
            let _ = file.write_float(v);
        }
        let _ = file.write_bool(f.is_finished);
        let _ = file.write_bool(f.is_queued);
        let _ = file.write_bool(f.moves_together);
        let _ = file.write_bool(f.is_special_attack);
        let _ = file.write_ulong(self.requests.len() as u32);
        for (key, r, path) in &self.requests {
            let _ = file.write_long(*key as i32);
            let _ = file.write_ulong(r.unit_ids.len() as u32);
            for &id in &r.unit_ids {
                let _ = file.write_long(id);
            }
            let _ = file.write_long(r.flags_player);
            for &b in &r.flags {
                let _ = file.write_bool(b != 0);
            }
            let _ = file.write_long(r.l30);
            file.save_path(path);
        }
    }
}

/// One active group from the saved game (`EELoadActiveGroup`): the first read error.
pub fn load_active<F: SaveIo + SavedPaths + ?Sized>(file: &mut F, g: &mut SavedGroup) -> fs::Result<()> {
    // The count word carries over between lists. Append the destination
    // before reading it so an interrupted load keeps the partial entry.
    let mut count = file.read_word()?;
    for _ in 0..count {
        let (id, member) = g.units.push_mut((0, false));
        file.read_long(id)?;
        file.read_bool(member)?;
    }
    let mut kind = NO_FORMATION;
    file.read_ulong(&mut kind)?;
    if kind != NO_FORMATION {
        let kind = FormationKind::from_id(kind);
        let formation = g.formation.insert(SavedFormation { kind, b5c: true, ..Default::default() });
        for value in &mut formation.orientation {
            file.read_float(value)?;
        }
        read_point(file, &mut formation.center)?;
        file.read_float(&mut formation.heading)?;
        file.read_bool(&mut formation.b5c)?;
    }
    file.read_ulong(&mut count)?;
    for _ in 0..count {
        let (mut k, mut v) = (0, 0);
        let result = file.read_long(&mut k).and_then(|()| file.read_long(&mut v));
        // A count of a number that names no type counts nothing.
        g.type_counts.extend(ClassId::from_record(k).map(|k| (k, v)));
        result?;
    }
    let mut kinds = 0;
    let result = file.read_long(&mut kinds);
    g.kind_flags = UnitKinds::from_bits(kinds as u32);
    result?;
    let mut action = 0;
    let result = file.read_long(&mut action);
    g.action = EEUnitActionID::from_id(action as u32).unwrap_or_default();
    result?;
    file.read_ulong(&mut count)?;
    for _ in 0..count {
        let (id, point) = g.destinations.push_mut((0, [0.0; 3]));
        file.read_ulong(id)?;
        read_point(file, point)?;
    }
    for list in [&mut g.u48, &mut g.u58] {
        file.read_ulong(&mut count)?;
        for _ in 0..count {
            read_point(file, list.push_mut([0.0; 3]))?;
        }
    }
    for value in &mut g.values {
        file.read_float(value)?;
    }
    for flag in &mut g.flags {
        file.read_bool(flag)?;
    }
    file.read_ulong(&mut count)?;
    for _ in 0..count {
        let r = g.requests.push_mut(SavedRequest::default());
        file.read_long(&mut r.key)?;
        for _ in 0..file.read_word()? {
            file.read_long(r.unit_ids.push_mut(0))?;
        }
        file.read_long(&mut r.flags_player)?;
        for flag in &mut r.flags {
            file.read_bool(flag)?;
        }
        file.read_long(&mut r.l30)?;
        r.request = file.load_path().map_err(fs::Error::Other)?;
    }
    Ok(())
}

/// The player slots are sampled on the first tick. Keep only saved data and
/// handles between edits, since releasing an old group or displacing a path
/// waiter can change the units and requests that follow.
pub(crate) struct GroupRestore {
    pub(super) players: Option<Vec<Option<PlayerHandle>>>,
    pub(super) lists: Vec<Vec<SavedGroup>>,
    pub(super) list: usize,
    pub(super) index: usize,
    pub(super) phase: RestorePhase,
}

pub(super) enum RestorePhase {
    Start,
    Members { group: GroupId, next: usize, rejoin: Option<UnitHandle> },
    Requests { group: GroupId, next: usize },
    Register { group: GroupId, next: usize, id: i64, key: i64 },
}

pub(crate) enum RestorePause {
    Destroy(ClearGroup),
    #[cfg(test)]
    Observe(request::Observer, Option<PathRequestId>),
}

impl RestorePause {
    pub(crate) fn run(self, owner: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) {
        match self {
            Self::Destroy(clear) => {
                destroy(&mut super::super::group_host::GameGroups::for_owner(owner), clear, sim_world)
            }
            #[cfg(test)]
            Self::Observe(observer, request) => observer(owner, request, sim_world),
        }
    }
}

impl GroupRestore {
    pub(crate) fn new(lists: Vec<Vec<SavedGroup>>) -> Box<Self> {
        Box::new(Self { players: None, lists, list: 0, index: 0, phase: RestorePhase::Start })
    }

    pub(crate) fn advance(&mut self, world: &mut World) -> Option<RestorePause> {
        let players = self.players.get_or_insert_with(|| world.world_players());
        while let Some(list) = self.lists.get_mut(self.list) {
            let Some(saved) = list.get_mut(self.index) else {
                self.list += 1;
                self.index = 0;
                continue;
            };
            let player = players.get(self.list / SAVED_LISTS.len()).copied().flatten();
            let Some(player) = player else {
                self.index += 1;
                continue;
            };
            match self.phase {
                RestorePhase::Start => {
                    self.phase =
                        RestorePhase::Members { group: new_active_group(world, Some(player)), next: 0, rejoin: None };
                }
                RestorePhase::Members { group, mut next, rejoin } => {
                    if let Some(unit) = rejoin {
                        super::super::step::UnitStep::for_tick(world, unit).change_membership(Membership::Join(group));
                    }
                    while let Some(&(id, linked)) = saved.units.get(next) {
                        next += 1;
                        let Some(unit) = world.complex_by_id(id as u32) else { continue };
                        let member = world.snapshot(unit);
                        let old = member.active_group;
                        let mut step = super::super::step::UnitStep::for_tick(world, unit);
                        if linked && old.is_none() {
                            step.change_membership(Membership::Join(group));
                        }
                        // Saved speeds and counts replace the initial ones after all members.
                        step.append_member(group, &member, Append::Plain);
                        if let Some(old) = old.filter(|&id| linked && id != group) {
                            if let Some(clear) = ReleaseGroup(old).begin(world) {
                                self.phase = RestorePhase::Members { group, next, rejoin: Some(unit) };
                                return Some(RestorePause::Destroy(clear));
                            }
                            super::super::step::UnitStep::for_tick(world, unit)
                                .change_membership(Membership::Join(group));
                        }
                    }
                    GroupSetup::Restore { group, saved }.apply_in(world);
                    self.phase = RestorePhase::Requests { group, next: 0 };
                }
                RestorePhase::Register { group, next, id, key } => {
                    // The original incoming group wins over any registration
                    // made during the displaced group's callback.
                    request::register(world, id, request::Attach::Group { group, key });
                    self.phase = RestorePhase::Requests { group, next };
                }
                RestorePhase::Requests { group, mut next } => {
                    while let Some(r) = saved.requests.get_mut(next) {
                        next += 1;
                        let key = i64::from(r.key);
                        let pending = (!r.request.r.done).then_some(i64::from(r.request.r.id));
                        let path = request::from_record_in(world, std::mem::take(&mut r.request));
                        let request = PathRequest {
                            path: Some(path),
                            unit_ids: std::mem::take(&mut r.unit_ids),
                            flags_player: r.flags_player,
                            flags: r.flags.map(u8::from),
                            l30: r.l30,
                        };
                        InstallRequest { group, key, request, restoring: true }.apply_in(world);
                        if let Some(id) = pending {
                            HoldGroup { group, finished: false }.apply_in(world);
                            if let Some(pause) =
                                request::displace(world, id).and_then(|previous| previous.resolve_in(world, None))
                            {
                                self.phase = RestorePhase::Register { group, next, id, key };
                                return Some(pause);
                            }
                            request::register(world, id, request::Attach::Group { group, key });
                        }
                    }
                    let kind = SAVED_LISTS[self.list % SAVED_LISTS.len()];
                    group_lists_mut(world, player).get_mut(kind).push(group);
                    self.index += 1;
                    self.phase = RestorePhase::Start;
                }
            }
        }
        None
    }
}

/// `EESaveActiveGroups`: per world player its running, then its pending active groups.
/// A file callback may edit the next list or group, so visit only the next
/// record while borrowed. Even an empty list has a count in the file.
pub fn save_all<H: GroupHost, F: SaveIo + SavedPaths + ?Sized>(h: &mut H, file: &mut F, sim_world: &mut crate::World) {
    enum Entry {
        Count(usize),
        Group(Box<ActiveSave>),
    }
    let mut slots: Option<std::vec::IntoIter<(Option<PlayerHandle>, GroupList)>> = None;
    let mut members = Vec::new().into_iter();
    while let Some(entry) = (|world: &crate::World| {
        let records = h.records(world);
        if let Some(g) = members.next() {
            return Some(Entry::Group(Box::new(ActiveSave::read(world, records, g))));
        }
        let Some(players) = &mut slots else {
            let players = records.world_players();
            let count = players.len();
            slots = Some(
                players
                    .into_iter()
                    .flat_map(|player| SAVED_LISTS.map(move |list| (player, list)))
                    .collect::<Vec<_>>()
                    .into_iter(),
            );
            return Some(Entry::Count(count));
        };
        let (player, list) = players.next()?;
        let groups: Vec<_> = player
            .into_iter()
            .flat_map(|player| records.player_groups(player, list))
            .copied()
            .filter(|&g| world.groups().get(g).is_some_and(|gr| gr.kind == GroupKind::Active))
            .collect();
        members = groups.into_iter();
        Some(Entry::Count(members.len()))
    })(sim_world)
    {
        match entry {
            Entry::Count(len) => {
                let _ = file.write_ulong(len as u32);
            }
            Entry::Group(group) => {
                #[cfg(test)]
                file.before_group(sim_world);
                group.write(file)
            }
        }
    }
}

/// Read running and pending lists without publishing any arena references.
/// Only groups with a live destination player install paths at restore.
pub fn load_all<F: SaveIo + SavedPaths + ?Sized>(file: &mut F) -> fs::Result<Vec<Vec<SavedGroup>>> {
    let mut lists = Vec::new();
    let count = file.read_word()?;
    for _ in 0..count.wrapping_mul(2) {
        let mut list = Vec::new();
        for _ in 0..file.read_word()? {
            load_active(file, list.push_mut(SavedGroup::default()))?;
        }
        lists.push(list);
    }
    Ok(lists)
}
