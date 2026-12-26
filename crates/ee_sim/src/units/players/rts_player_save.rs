//! RTS player save order and error handling. The base player record includes
//! visibility, IDs, color, name, unit buckets and observer mode. Unit loads
//! may reenter the world. Transfer the entire header before releasing the
//! player and resolve links afresh after each nested unit save.
//!
//! Kept quirks: the 0.207 and older saves' "sees all" flag cleared after its read; the hash bucket length read and
//! dropped; a bucket's unit count carried into the next bucket when its read fails (the loop ends there); the pending
//! units added whatever the units' reads returned; the observer flag read only after a clean unit loop.

use super::dop_records::RecordUpdate;
use super::dop_repair::{BeginRepair, PendingRepair};
use super::player::PlayerQuery;
use super::player_objects::EeRtsUnitBucket;
use super::player_save::SavedUnit;
#[cfg(test)]
use crate::ids::ClassId;
use crate::ids::{PlayerHandle, PlayerId, UnitHandle};
use crate::save_versions::SaveVersion;
#[cfg(not(test))]
use crate::units::player_save::SaveFile;
use crate::world::{game_hooks::GameWorld, Player};
use ee_base::fs::Error;

pub use crate::world::player_fields::EeUnitsRtsPlayerFields;

/// The base player record has two scalar types. Unit transfers run outside the
/// player's borrow because the nested save can inspect any player.
/// The record's own fields are file calls (`fs::Result`); the units' transfers keep the save stream's status numbers.
trait PlayerRecordIo {
    fn read_bool(&mut self) -> ee_base::fs::Result<bool>;
    fn read_ulong(&mut self) -> ee_base::fs::Result<u32>;
    fn write_bool(&mut self, value: bool) -> ee_base::fs::Result<()>;
    fn write_ulong(&mut self, value: u32) -> ee_base::fs::Result<()>;
    fn load_color(&mut self, player: &mut Player) -> ee_base::fs::Result<()>;
    fn save_color(&mut self, player: &Player) -> ee_base::fs::Result<()>;
    fn shade(&mut self, player: &mut Player);
    fn load_name(&mut self, player: &mut Player) -> ee_base::fs::Result<()>;
    fn save_name(&mut self, player: &Player) -> ee_base::fs::Result<()>;
    fn unit_header(&mut self) -> ee_base::fs::Result<Option<(u32, bool)>>;
    fn load_unit(
        &mut self,
        owner: &dyn GameWorld,
        player: PlayerHandle,
        plan: UnitPlan,
        sim_world: &mut crate::World,
    ) -> (UnitHandle, i32);
    fn repair_stand_in(
        &mut self,
        owner: &dyn GameWorld,
        unit: UnitHandle,
        repair: Option<PendingRepair>,
        sim_world: &mut crate::World,
    );
    type Pause;
    type Resume;
    fn write_section(
        &mut self,
        world: &crate::World,
        player: PlayerHandle,
        unit: &SavedUnit,
        resume: Option<Self::Resume>,
    ) -> Result<Option<Self::Pause>, i32>;
    fn deliver(
        &mut self,
        owner: &dyn GameWorld,
        player: PlayerHandle,
        unit: &SavedUnit,
        pause: Self::Pause,
        sim_world: &mut crate::World,
    ) -> Self::Resume;
    fn add_pending(&mut self, owner: &dyn GameWorld, player: PlayerHandle, sim_world: &mut crate::World);
}

const OK: i32 = 0;
/// The id buckets the save walks (`RTSPlayer::mUnitBuckets`).
pub(super) const BUCKETS: u32 = 0x80;

/// Scalar reads update the live field even on a short read. Stop before
/// touching any later member, including shade when the colour read fails.
fn load_header(h: &mut impl PlayerRecordIo, player: &mut Player, version: SaveVersion) -> ee_base::fs::Result<()> {
    let s = &mut player.rts;
    s.save_vis_map = h.read_bool()?;
    s.sees_all = h.read_bool()?;
    if version <= SaveVersion::minor(0xcf) {
        s.sees_all = false;
    }
    s.next_unique_id = h.read_ulong()?;
    s.player_id = PlayerId::from_index(h.read_ulong()? as usize).ok_or(Error::Failed)?;
    h.load_color(player)?;
    h.shade(player);
    h.load_name(player)?;
    // the hash bucket length, read and dropped
    h.read_ulong()?;
    Ok(())
}

/// A skipped path point has no complexity bit or nested record. Before
/// 0.223 all entries have a body and the saved flag is absent.
fn unit_header(h: &mut impl PlayerRecordIo, version: SaveVersion) -> ee_base::fs::Result<Option<(u32, bool)>> {
    let ty = h.read_ulong()?;
    if version >= SaveVersion::minor(0xdf) && !h.read_bool()? {
        return Ok(None);
    }
    let complex = h.read_bool()?;
    Ok(Some((ty, complex)))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum UnitPlan {
    Class(Option<crate::ids::UnitClassHandle>),
    ComplexStandIn,
    SimpleStandIn(UnitHandle),
}

impl UnitPlan {
    fn select(world: &mut crate::World, ty: u32, complex: bool) -> Self {
        let slot = super::player_upgrades::SlotAt(ty as usize).read(world, None);
        if super::player_save::class_fits(slot.details, complex) {
            Self::Class(slot.handle)
        } else if complex {
            // Complex reset can reenter the simulation.
            Self::ComplexStandIn
        } else {
            Self::SimpleStandIn(super::eu_more::publish_simple(world))
        }
    }

    /// Re-resolve the transferred unit even on a short read. A stand-in's
    /// saved ID must be recorded before repair can reenter the simulation.
    fn finish(self, world: &mut crate::World, player: PlayerHandle, unit: UnitHandle) -> Option<UnitHandle> {
        let loaded = world.units().get_by_handle(unit);
        match self {
            Self::Class(_) => {
                if let Some(unit) = loaded.filter(|u| u.rts.is_queued_for_delete).and_then(|u| u.key()) {
                    super::player_units::queue_kill_in(world, player, unit, true);
                }
                None
            }
            Self::ComplexStandIn | Self::SimpleStandIn(_) => {
                let id = loaded.map_or(0, |u| u.rts.unit_id);
                let lists = world
                    .player_by_handle_mut(player)
                    .and_then(|p| p.lists.as_deref_mut())
                    .expect("live player for mLists");
                lists.loaded_ids.push(id);
                Some(unit)
            }
        }
    }
}

enum LoadAction {
    Unit(UnitPlan),
    Repair(UnitHandle, Option<PendingRepair>),
    AddPending,
    Done(i32),
}

struct RosterLoad<'a, S> {
    stream: &'a mut S,
    version: SaveVersion,
    read_header: bool,
    buckets: u32,
    remaining: u32,
    count: u32,
    loaded: Option<(UnitPlan, UnitHandle)>,
    pending_added: bool,
    result: i32,
}

impl<S: PlayerRecordIo> RecordUpdate<PlayerHandle> for &mut RosterLoad<'_, S> {
    type Output = LoadAction;

    /// Consume consecutive scalar data in the current borrow. Only nested
    /// unit operations and pending registration need a callback boundary.
    fn apply(self, world: &mut crate::World, player: PlayerHandle) -> LoadAction {
        let stream = &mut *self.stream;
        if std::mem::take(&mut self.read_header) {
            let header = load_header(stream, world.player_by_handle_mut(player).expect("loading player"), self.version);
            if let Err(e) = header {
                return LoadAction::Done(e.code());
            }
        }
        if self.pending_added {
            if self.result != OK {
                return LoadAction::Done(self.result);
            }
            let observer = stream.read_bool();
            if let (Ok(observer), Some(pl)) = (observer, world.player_by_handle_mut(player)) {
                pl.rts.observer_mode = observer;
            }
            return LoadAction::Done(observer.err().map_or(OK, Error::code));
        }
        if let Some((plan, unit)) = self.loaded.take() {
            if let Some(stand_in) = plan.finish(world, player, unit) {
                // Recording the ID only mutates the list. Start link repair in
                // the same borrow, before an idle action or goal can reenter.
                let repair = BeginRepair(self.version).apply(world, stand_in);
                return LoadAction::Repair(stand_in, repair);
            }
        }
        while self.result == OK {
            if self.remaining == 0 {
                if self.buckets == 0 {
                    break;
                }
                self.buckets -= 1;
                // a failed count read leaves the last bucket's count in place
                match stream.read_ulong() {
                    Ok(count) => self.count = count,
                    Err(e) => self.result = e.code(),
                }
                self.remaining = self.count;
                continue;
            }
            self.remaining -= 1;
            match stream.unit_header() {
                Ok(Some((ty, complex))) => return LoadAction::Unit(UnitPlan::select(world, ty, complex)),
                Ok(None) => continue,
                Err(e) => self.result = e.code(),
            }
        }
        self.pending_added = true;
        LoadAction::AddPending
    }
}

fn save_header(h: &mut impl PlayerRecordIo, player: &Player) -> ee_base::fs::Result<()> {
    let s = &player.rts;
    h.write_bool(s.save_vis_map)?;
    h.write_bool(s.sees_all)?;
    h.write_ulong(s.next_unique_id)?;
    h.write_ulong(s.player_id.raw().into())?;
    h.save_color(player)?;
    h.save_name(player)?;
    h.write_ulong(s.unit_count)
}

/// The head's save can change the links. Resolve them after that callback,
/// staying inside the bucket even when the chain continues into another.
fn bucket_tail(world: &crate::World, player: PlayerHandle, bucket: EeRtsUnitBucket) -> Option<UnitHandle> {
    (1..bucket.count).fold(bucket.first, |unit, _| super::player_units::next_unit_in(world, player, Some(unit?)))
}

/// The head is saved first. The tail and each preceding link are read
/// only when the previous unit save has returned.
enum Link {
    Tail(EeRtsUnitBucket),
    Previous { unit: Option<UnitHandle>, remaining: u32 },
}

struct RosterSave<'a, S: PlayerRecordIo> {
    pending: Option<(SavedUnit, S::Resume)>,
    stream: &'a mut S,
    observer: Option<bool>,
    next_bucket: usize,
    link: Option<Link>,
}

impl<S: PlayerRecordIo> PlayerQuery for &mut RosterSave<'_, S> {
    type Output = Result<Option<(SavedUnit, S::Pause)>, i32>;

    fn read(self, world: &crate::World, player: Option<PlayerHandle>) -> Self::Output {
        let player = player.expect("saving player");
        loop {
            let (unit, resume) = match self.pending.take() {
                Some((unit, resume)) => (unit, Some(resume)),
                None => {
                    let Some(unit) = self.next_unit(world, player)? else { return Ok(None) };
                    (unit, None)
                }
            };
            if let Some(pause) = self.stream.write_section(world, player, &unit, resume)? {
                return Ok(Some((unit, pause)));
            }
        }
    }
}

impl<S: PlayerRecordIo> RosterSave<'_, S> {
    /// Write the header once, then as many bucket counts as possible before
    /// the next nested transfer. The observer bit is the value from the header,
    /// even if a unit transfer changes the player.
    fn next_unit(&mut self, world: &crate::World, player: PlayerHandle) -> Result<Option<SavedUnit>, i32> {
        let h = &mut *self.stream;
        if self.observer.is_none() {
            let pl = world.player_by_handle(player).expect("saving player");
            save_header(h, pl).map_err(Error::code)?;
            self.observer = Some(pl.rts.observer_mode);
        }
        if let Some(link) = self.link.take() {
            let (unit, remaining) = match link {
                Link::Tail(bucket) => (bucket_tail(world, player, bucket), bucket.count - 1),
                Link::Previous { unit, remaining } => {
                    let previous = unit.and_then(|unit| super::player_units::UnitQuery::Previous(unit).resolve(world));
                    (previous, remaining)
                }
            };
            if remaining > 1 {
                self.link = Some(Link::Previous { unit, remaining: remaining - 1 });
            }
            return Ok(Some(SavedUnit::read(world, unit.expect("saved unit"))));
        }
        let pl = world.player_by_handle(player);
        while self.next_bucket < BUCKETS as usize {
            let bucket = pl.map(|pl| pl.buckets[self.next_bucket]).unwrap_or_default();
            self.next_bucket += 1;
            h.write_ulong(bucket.count).map_err(Error::code)?;
            if let Some(first) = bucket.first {
                if bucket.count > 1 {
                    self.link = Some(Link::Tail(bucket));
                }
                return Ok(Some(SavedUnit::read(world, first)));
            }
        }
        h.write_bool(self.observer.expect("saved header")).map_err(Error::code)?;
        Ok(None)
    }
}

#[cfg(not(test))]
struct PlayerRecord<'f>(SaveFile<'f>);

#[cfg(not(test))]
impl PlayerRecord<'_> {
    fn stream(&mut self) -> &mut ee_base::fs::GameFile {
        self.0.file
    }
}

#[cfg(not(test))]
impl PlayerRecordIo for PlayerRecord<'_> {
    fn read_bool(&mut self) -> ee_base::fs::Result<bool> {
        ee_base::fs::FsFile::read_bool(self.stream())
    }
    fn read_ulong(&mut self) -> ee_base::fs::Result<u32> {
        ee_base::fs::FsFile::read_u32(self.stream())
    }
    fn write_bool(&mut self, value: bool) -> ee_base::fs::Result<()> {
        ee_base::fs::FsWrite::write_bool(self.stream(), value)
    }
    fn write_ulong(&mut self, value: u32) -> ee_base::fs::Result<()> {
        ee_base::fs::FsWrite::write_u32(self.stream(), value)
    }
    fn load_color(&mut self, player: &mut Player) -> ee_base::fs::Result<()> {
        player.objects.color = ee_data::value_codecs::color_load(self.stream())?;
        Ok(())
    }
    fn save_color(&mut self, player: &Player) -> ee_base::fs::Result<()> {
        ee_data::value_codecs::color_save(&player.objects.color, self.stream())
    }
    fn shade(&mut self, player: &mut Player) {
        let c = player.objects.color;
        player.objects.shade_color.red = c.red * 0.6;
        player.objects.shade_color.green = c.green * 0.6;
        player.objects.shade_color.blue = c.blue * 0.6;
    }
    fn load_name(&mut self, player: &mut Player) -> ee_base::fs::Result<()> {
        player.names.name.load(self.stream())
    }
    fn save_name(&mut self, player: &Player) -> ee_base::fs::Result<()> {
        player.names.name.save(self.stream())
    }
    fn unit_header(&mut self) -> ee_base::fs::Result<Option<(u32, bool)>> {
        unit_header(self, self.0.version)
    }
    fn load_unit(
        &mut self,
        owner: &dyn GameWorld,
        player: PlayerHandle,
        plan: UnitPlan,
        sim_world: &mut crate::World,
    ) -> (UnitHandle, i32) {
        let unit = match plan {
            UnitPlan::Class(class) => {
                let off = (-10000i32 as u32) as f32 + 0.5;
                super::uc_create::create_at_point(
                    &mut super::uc_body::game::Game::for_owner(owner),
                    class,
                    Some(player),
                    [off, off, 0.0],
                    -10000,
                    -10000,
                    None,
                    std::f32::consts::PI,
                    sim_world,
                )
                .expect("a loaded unit is created")
            }
            UnitPlan::ComplexStandIn => super::u12a_small::game::create_unit(owner, sim_world),
            UnitPlan::SimpleStandIn(unit) => unit,
        };
        (unit, super::unit_file::load_unit(owner, unit, self.0.reborrow(), sim_world))
    }
    fn repair_stand_in(
        &mut self,
        owner: &dyn GameWorld,
        unit: UnitHandle,
        repair: Option<PendingRepair>,
        sim_world: &mut crate::World,
    ) {
        if let Some(repair) = repair {
            repair.finish(owner, sim_world);
        }
        super::unit_calls::game::clear(owner, unit, sim_world);
        super::cu_fwd_view::release_unit_ref_in(owner, Some(unit), sim_world);
    }
    type Pause = super::unit_file::SavePause;
    type Resume = super::unit_file::Resume;
    fn write_section(
        &mut self,
        world: &crate::World,
        player: PlayerHandle,
        unit: &SavedUnit,
        resume: Option<Self::Resume>,
    ) -> Result<Option<Self::Pause>, i32> {
        if resume.is_none() && !super::player_save::write_unit_header(player, self.0.reborrow(), unit)? {
            return Ok(None);
        }
        super::unit_file::write_section(world, self.0.reborrow(), unit, resume)
    }
    fn deliver(
        &mut self,
        owner: &dyn GameWorld,
        _: PlayerHandle,
        unit: &SavedUnit,
        pause: Self::Pause,
        sim_world: &mut crate::World,
    ) -> Self::Resume {
        pause.run(owner, unit.handle, self.0.reborrow(), sim_world)
    }
    fn add_pending(&mut self, owner: &dyn GameWorld, player: PlayerHandle, sim_world: &mut crate::World) {
        crate::units::player_units::add_pending_units(owner, player, true, false, sim_world);
    }
}

#[cfg(not(test))]
pub(super) fn rts_player_load(
    owner: &dyn crate::world::game_hooks::GameWorld,
    player: PlayerHandle,
    file: SaveFile<'_>,
    sim_world: &mut crate::World,
) -> i32 {
    let version = file.version;
    load_player(owner, player, &mut PlayerRecord(file), version, sim_world)
}

fn load_player(
    owner: &dyn GameWorld,
    player: PlayerHandle,
    stream: &mut impl PlayerRecordIo,
    version: SaveVersion,
    sim_world: &mut crate::World,
) -> i32 {
    let mut roster = RosterLoad {
        stream,
        version,
        read_header: true,
        buckets: BUCKETS,
        remaining: 0,
        count: 0,
        loaded: None,
        pending_added: false,
        result: OK,
    };
    loop {
        match (&mut roster).commit_in(owner, player, sim_world) {
            LoadAction::Unit(plan) => {
                let (unit, result) = roster.stream.load_unit(owner, player, plan, sim_world);
                roster.loaded = Some((plan, unit));
                roster.result = result;
            }
            LoadAction::Repair(unit, repair) => roster.stream.repair_stand_in(owner, unit, repair, sim_world),
            LoadAction::AddPending => roster.stream.add_pending(owner, player, sim_world),
            LoadAction::Done(result) => return result,
        }
    }
}

#[cfg(not(test))]
pub(super) fn rts_player_save(
    owner: &dyn crate::world::game_hooks::GameWorld,
    player: PlayerHandle,
    file: SaveFile<'_>,
    sim_world: &mut crate::World,
) -> i32 {
    save_player(owner, player, &mut PlayerRecord(file), sim_world)
}

fn save_player(
    owner: &dyn GameWorld,
    player: PlayerHandle,
    stream: &mut impl PlayerRecordIo,
    sim_world: &mut crate::World,
) -> i32 {
    let mut roster = RosterSave { stream, pending: None, observer: None, next_bucket: 0, link: None };
    loop {
        let (unit, pause) = match roster.read(sim_world, Some(player)) {
            Ok(Some(unit)) => unit,
            Ok(None) => return OK,
            Err(result) => return result,
        };
        let resume = roster.stream.deliver(owner, player, &unit, pause, sim_world);
        roster.pending = Some((unit, resume));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::TechnologyId;
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Step {
        ReadBool,
        ReadId,
        WriteBool,
        WriteId,
        LoadColor,
        SaveColor,
        LoadName,
        SaveName,
        Shade,
        LoadUnit,
        SaveUnit,
        Repair,
        AddPending,
    }
    use std::collections::VecDeque;
    use Step::*;

    #[test]
    fn missing_class_publishes_only_the_simple_stand_in_before_load() {
        let mut world = crate::World::new();
        assert_eq!(UnitPlan::select(&mut world, 5, true), UnitPlan::ComplexStandIn);
        assert!(world.units().is_empty());
        let UnitPlan::SimpleStandIn(unit) = UnitPlan::select(&mut world, 5, false) else {
            panic!("missing simple class should yield a stand-in");
        };
        let id = crate::units::rec::unit_id_in(&world, unit).unwrap();
        let row = world.units().get(id).unwrap();
        assert_eq!(row.rts.object_kind, crate::units::kinds::ObjectKind::Unit);
        assert_eq!(row.rts.unit_id, u32::MAX);
        assert!(row.rts.tile_node.is_none());
        assert_eq!(world.units().holders(id), Some(0));
        assert_eq!(world.units().len(), 1);
    }

    #[test]
    fn tail_respects_the_bucket_length_and_stale_links() {
        let mut world = crate::World::new();
        let [(a, head), (b, middle), (c, end)] =
            [(); 3].map(|_| world.units_mut().insert(Box::new(crate::world::Unit::new(false)), false));
        world.units_mut().get_mut(a).unwrap().rts.next = Some(b);
        world.units_mut().get_mut(b).unwrap().rts.next = Some(c);
        let bucket = |count| EeRtsUnitBucket { count, first: Some(head) };
        assert_eq!(bucket_tail(&world, PlayerHandle::fixture(999), bucket(2)), Some(middle));
        assert_eq!(bucket_tail(&world, PlayerHandle::fixture(999), bucket(3)), Some(end));
        world.units_mut().remove(c);
        assert_eq!(bucket_tail(&world, PlayerHandle::fixture(999), bucket(3)), None);
    }

    use crate::world::game_hooks::TestOwner;

    fn roster(fields: EeUnitsRtsPlayerFields, count: usize) -> (TestOwner, PlayerHandle, Vec<u64>) {
        let mut world = crate::World::new();
        let class = crate::ids::ClassId::new(5);
        let mut cls = crate::world::unit_class::UnitClass::new();
        cls.fields.unit_type = ClassId::new(5);
        cls.fields.is_complex = 0;
        world.unit_classes_mut().insert(class, cls);
        let mut pl = Box::new(Player::new());
        pl.rts = fields;
        let mut units = Vec::new();
        let mut last = None;
        for _ in 0..count {
            let mut unit = Box::new(crate::world::Unit::new(false));
            unit.unit.unit_class = Some(class);
            unit.rts.previous = last;
            let (id, handle) = world.units_mut().insert(unit, false);
            if let Some(previous) = last {
                world.units_mut().get_mut(previous).unwrap().rts.next = Some(id);
            }
            last = Some(id);
            units.push(handle.raw_u64());
        }
        if let Some(&first) = units.first() {
            pl.buckets[5] = EeRtsUnitBucket { first: crate::ids::UnitHandle::from_u64(first), count: count as u32 };
        }
        let player = world.register_unplaced_player(pl);
        (TestOwner(std::sync::Mutex::new(world)), player, units)
    }

    fn load(file: &mut File, fields: &mut EeUnitsRtsPlayerFields, major: u32, minor: u32) -> i32 {
        let (owner, player, _) = roster(*fields, 0);
        let result = (&owner as &dyn GameWorld)
            .update(|sim_world| load_player(&owner, player, file, SaveVersion::new(major, minor), sim_world));
        *fields = owner.0.lock().unwrap().player_by_handle(player).unwrap().rts;
        result
    }

    fn save(file: &mut File, fields: &EeUnitsRtsPlayerFields) -> i32 {
        let (owner, player, _) = roster(*fields, fields.unit_count as usize);
        (&owner as &dyn GameWorld).update(|sim_world| save_player(&owner, player, file, sim_world))
    }

    #[test]
    fn buckets_keep_head_then_reverse_chain_order_and_stop_at_first_error() {
        for count in [0, 1, 2, 4] {
            let (owner, player, mut units) = roster(sample(), count);
            let mut file = File::default();
            assert_eq!(
                (&owner as &dyn crate::world::game_hooks::GameWorld)
                    .update(|sim_world| save_player(&owner, player, &mut file, sim_world)),
                OK
            );
            if count > 1 {
                units[1..].reverse();
            }
            assert_eq!(file.saved, units);
        }
        let (owner, player, units) = roster(sample(), 4);
        let mut file = File { fail_unit: Some(units[3]), ..Default::default() };
        assert_eq!(
            (&owner as &dyn crate::world::game_hooks::GameWorld)
                .update(|sim_world| save_player(&owner, player, &mut file, sim_world)),
            7
        );
        assert_eq!(file.saved, [units[0], units[3]]);
        assert_eq!(file.log.last(), Some(&SaveUnit));
    }

    #[test]
    fn each_save_can_change_links_but_not_the_original_observer_flag() {
        let (owner, player, units) = roster(sample(), 4);
        let mut file = File { relink: true, ..Default::default() };
        assert_eq!(
            (&owner as &dyn crate::world::game_hooks::GameWorld)
                .update(|sim_world| save_player(&owner, player, &mut file, sim_world)),
            OK
        );
        assert_eq!(file.saved, [units[0], units[2], units[0], units[1]]);
        assert_eq!(file.data.back(), Some(&(0, 1)));
    }

    /// A file of values with a log of the C++ parts; a failing call by count.
    #[derive(Default)]
    struct File {
        data: VecDeque<(i64, u8)>,
        log: Vec<Step>,
        saved: Vec<u64>,
        fail_unit: Option<u64>,
        relink: bool,
        fail_name: bool,
        stand_in: bool,
        loaded_units: u32,
        fail_read: Option<usize>,
        reads: usize,
    }

    impl File {
        fn next<T>(&mut self, step: Step, accept: impl FnOnce(i64, u8) -> T) -> ee_base::fs::Result<T> {
            self.log.push(step);
            self.reads += 1;
            if self.fail_read == Some(self.reads) {
                return Err(Error::NotFound);
            }
            let Some((i, b)) = self.data.pop_front() else { return Err(Error::NotFound) };
            Ok(accept(i, b))
        }
    }

    impl PlayerRecordIo for File {
        fn read_bool(&mut self) -> ee_base::fs::Result<bool> {
            self.next(ReadBool, |_, b| b != 0)
        }
        fn read_ulong(&mut self) -> ee_base::fs::Result<u32> {
            self.next(ReadId, |i, _| i as u32)
        }
        fn write_bool(&mut self, value: bool) -> ee_base::fs::Result<()> {
            self.log.push(WriteBool);
            self.data.push_back((0, u8::from(value)));
            Ok(())
        }
        fn write_ulong(&mut self, value: u32) -> ee_base::fs::Result<()> {
            self.log.push(WriteId);
            self.data.push_back((i64::from(value), 0));
            Ok(())
        }
        fn load_color(&mut self, _: &mut Player) -> ee_base::fs::Result<()> {
            self.log.push(LoadColor);
            Ok(())
        }
        fn save_color(&mut self, _: &Player) -> ee_base::fs::Result<()> {
            self.log.push(SaveColor);
            Ok(())
        }
        fn shade(&mut self, _: &mut Player) {
            self.log.push(Shade);
        }
        fn load_name(&mut self, _: &mut Player) -> ee_base::fs::Result<()> {
            self.log.push(LoadName);
            Ok(())
        }
        fn save_name(&mut self, _: &Player) -> ee_base::fs::Result<()> {
            self.log.push(SaveName);
            if self.fail_name {
                Err(Error::AlreadyOpen)
            } else {
                Ok(())
            }
        }
        fn unit_header(&mut self) -> ee_base::fs::Result<Option<(u32, bool)>> {
            Ok(Some((5, self.stand_in)))
        }
        fn load_unit(
            &mut self,
            _owner: &dyn GameWorld,
            player: PlayerHandle,
            plan: UnitPlan,
            sim_world: &mut crate::World,
        ) -> (UnitHandle, i32) {
            let unit = {
                let world = &mut *sim_world;
                {
                    assert!(world.player_by_handle(player).is_some());
                    let mut u = Box::new(crate::world::Unit::new(self.stand_in));
                    if self.stand_in {
                        assert_eq!(plan, UnitPlan::ComplexStandIn);
                        u.rts.unit_id = 45;
                        u.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
                        u.complex.current_research = Some(TechnologyId::new(12));
                    } else {
                        assert!(matches!(plan, UnitPlan::Class(_)));
                    }
                    world.units_mut().insert(u, false).1
                }
            };
            self.log.push(LoadUnit);
            self.loaded_units += 1;
            (unit, if self.stand_in { 7 } else { OK })
        }
        fn repair_stand_in(
            &mut self,
            _owner: &dyn GameWorld,
            unit: UnitHandle,
            repair: Option<PendingRepair>,
            sim_world: &mut crate::World,
        ) {
            assert_eq!(repair.expect("complex stand-in").unit, unit);
            {
                let world = &*sim_world;
                {
                    let record = world.units().get_by_handle(unit).unwrap();
                    assert_eq!(record.rts.unit_id, 45);
                    // The classless reset must precede this callback even on a short read.
                    assert_eq!(record.complex.current_research, None);
                }
            };
            self.log.push(Repair);
        }
        type Pause = ();
        type Resume = i32;
        fn write_section(
            &mut self,
            _: &crate::World,
            _: PlayerHandle,
            _: &SavedUnit,
            resume: Option<i32>,
        ) -> Result<Option<()>, i32> {
            match resume {
                None => Ok(Some(())),
                Some(OK) => Ok(None),
                Some(status) => Err(status),
            }
        }
        fn deliver(
            &mut self,
            _owner: &dyn GameWorld,
            player: PlayerHandle,
            unit: &SavedUnit,
            _: (),
            sim_world: &mut crate::World,
        ) -> i32 {
            self.log.push(SaveUnit);
            self.saved.push(unit.handle.raw_u64());
            if self.relink {
                {
                    let w = &mut *sim_world;
                    {
                        let first = w.player_by_handle(player).unwrap().buckets[5].first;
                        let first = w.units().id_of_handle(first).unwrap();
                        let second = w.units().get(first).unwrap().rts.next.unwrap();
                        let third = w.units().get(second).unwrap().rts.next.unwrap();
                        match self.saved.len() {
                            1 => {
                                w.player_by_handle_mut(player).unwrap().rts.observer_mode = false;
                                w.units_mut().get_mut(third).unwrap().rts.next = Some(third);
                            }
                            2 => {
                                w.units_mut().get_mut(third).unwrap().rts.previous = Some(first);
                                w.units_mut().get_mut(first).unwrap().rts.previous = Some(second);
                            }
                            _ => {}
                        }
                    }
                };
            }
            if self.fail_unit == Some(unit.handle.raw_u64()) {
                7
            } else {
                OK
            }
        }
        fn add_pending(&mut self, _: &dyn GameWorld, _: PlayerHandle, _sim_world: &mut crate::World) {
            self.log.push(AddPending);
        }
    }

    fn sample() -> EeUnitsRtsPlayerFields {
        EeUnitsRtsPlayerFields {
            next_unique_id: 77,
            player_id: PlayerId::new(3).unwrap(),
            unit_count: 2,
            slot: 0xff,
            sees_all: true,
            save_vis_map: true,
            observer_mode: true,
        }
    }

    #[test]
    fn unit_headers_consume_the_saved_flag_only_from_0_223() {
        let mut file = File { data: VecDeque::from([(42, 0), (0, 1), (0, 1)]), ..Default::default() };
        assert_eq!(unit_header(&mut file, SaveVersion::minor(0xe0)), Ok(Some((42, true))));
        file.data = VecDeque::from([(42, 0), (0, 0), (0, 1)]);
        assert_eq!(unit_header(&mut file, SaveVersion::minor(0xdf)), Ok(None));
        assert_eq!(file.data.len(), 1);
        file.data = VecDeque::from([(42, 0), (0, 0)]);
        assert_eq!(unit_header(&mut file, SaveVersion::minor(0xde)), Ok(Some((42, false))));
        file.data = VecDeque::from([(42, 0)]);
        assert_eq!(unit_header(&mut file, SaveVersion::minor(0xe0)), Err(Error::NotFound));
    }

    #[test]
    fn a_partial_stand_in_is_recorded_and_repaired_before_pending_units() {
        let mut f = File { stand_in: true, ..Default::default() };
        save(&mut f, &sample());
        f.log.clear();
        let (owner, player, _) = roster(Default::default(), 0);
        let session: &dyn GameWorld = &owner;
        session.update(|world| world.player_by_handle_mut(player).unwrap().lists = Some(Box::default()));
        assert_eq!(
            session.update(|sim_world| load_player(session, player, &mut f, SaveVersion::minor(0x118), sim_world)),
            7
        );
        assert!(f.log.ends_with(&[LoadUnit, Repair, AddPending]));
        session.inspect(|world| {
            let pl = world.player_by_handle(player).unwrap();
            assert_eq!(pl.lists.as_deref().unwrap().loaded_ids, [45]);
            assert!(!pl.rts.observer_mode);
        });
    }

    #[test]
    fn save_then_load_round_trips_with_the_parts_in_order() {
        let mut f = File::default();
        let rec = sample();
        assert_eq!(save(&mut f, &rec), OK);
        assert_eq!(&f.log[..7], &[WriteBool, WriteBool, WriteId, WriteId, SaveColor, SaveName, WriteId]);
        assert_eq!(&f.log[7..13], &[WriteId; 6]);
        assert_eq!(&f.log[13..15], &[SaveUnit, SaveUnit]);
        assert_eq!(&f.log[15..15 + 122], &[WriteId; 122]);
        assert_eq!(&f.log[15 + 122..], &[WriteBool]);
        // the save writes the unit count where the load reads the hash bucket length
        let mut back = EeUnitsRtsPlayerFields { slot: 9, ..Default::default() };
        f.log.clear();
        assert_eq!(load(&mut f, &mut back, 0, 0x118), OK);
        assert_eq!(f.loaded_units, 2);
        assert_eq!(back, EeUnitsRtsPlayerFields { slot: 9, unit_count: 0, ..sample() });
        let shade = f.log.iter().position(|&o| o == Shade).unwrap();
        assert_eq!(f.log[shade - 1], LoadColor);
        assert_eq!(f.log[shade + 1], LoadName);
        assert_eq!(f.log.iter().filter(|&&o| o == AddPending).count(), 1);
        assert!(f.data.is_empty());
    }

    #[test]
    fn a_saved_player_number_must_fit_before_reading_the_rest_of_the_player() {
        let mut file = File::default();
        let last = PlayerId::from_index(PlayerId::MAX_SLOTS - 1).unwrap();
        assert_eq!(save(&mut file, &EeUnitsRtsPlayerFields { player_id: last, ..sample() }), OK);
        let mut player = Player::new();
        for number in [PlayerId::MAX_SLOTS as u32, 256, u32::MAX] {
            let mut bad = File { data: file.data.clone(), ..Default::default() };
            bad.data[3].0 = number.into();
            assert_eq!(load_header(&mut bad, &mut player, SaveVersion::minor(0x118)), Err(Error::Failed));
            assert_eq!(player.player_id(), PlayerId::GAIA);
            assert_eq!(bad.log, [ReadBool, ReadBool, ReadId, ReadId]);
        }
        load_header(&mut file, &mut player, SaveVersion::minor(0x118)).unwrap();
        assert_eq!(player.player_id(), last);
    }

    #[test]
    fn old_saves_clear_sees_all() {
        let mut f = File::default();
        let rec = sample();
        save(&mut f, &rec);
        let mut back = EeUnitsRtsPlayerFields::default();
        assert_eq!(load(&mut f, &mut back, 0, 0xcf), OK);
        assert!(!back.sees_all);
        assert!(back.save_vis_map && back.observer_mode);
    }

    #[test]
    fn a_failed_read_stops_where_the_original_did() {
        // the third read (the next unique id) fails: no colour, no units, no pending units
        let mut f = File::default();
        save(&mut f, &sample());
        f.log.clear();
        f.fail_read = Some(3);
        let mut back = EeUnitsRtsPlayerFields::default();
        assert_eq!(load(&mut f, &mut back, 0, 0x118), 3);
        assert!(!f.log.contains(&LoadColor));
        assert!(!f.log.contains(&AddPending));
        // a failed bucket count: the pending units are added, the observer flag is not read
        let mut f = File::default();
        save(&mut f, &sample());
        f.log.clear();
        f.fail_read = Some(8);
        let mut back = EeUnitsRtsPlayerFields::default();
        assert_eq!(load(&mut f, &mut back, 0, 0x118), 3);
        assert!(f.log.contains(&AddPending));
        assert!(!back.observer_mode);
        assert_eq!(f.loaded_units, 0);
    }

    #[test]
    fn a_failed_write_returns_at_once() {
        let mut f = File { fail_name: true, ..Default::default() };
        assert_eq!(save(&mut f, &sample()), 5);
        assert_eq!(f.log.last(), Some(&SaveName));
        assert_eq!(f.log.len(), 6);
    }
}
