//! TEST ONLY: the tech tree's plain records of the simulation capture (ee/EETechCapture.h; was EETechCapture.cpp's
//! `EETechCaptureNode`, `Epoch`, `Tree`, `Cost`, `Rescale`, `EECalamityCapture` and the TRTE, EVUN and TNWK
//! collections): the node's, epoch's and tree's state from their Rust records, the records made of their arguments,
//! and the steps a ResearchToEpoch, an effect's unit walk and a tree walk collect before their record.

use crate::app::capture;
use crate::ids::TechnologyId;
use crate::ids::{CivPower, CivUpgrade, ClassId, PlayerHandle, PlayerId};
use crate::tech::civ::{self, CivRecord, EeTechCivEntry, EeTechCivPower};
use crate::tech::nodes::{EeTechNodeDataFields, EeTechNodeFields, EeTechTreeFields, MemberAction};

/// The bytes of a node's state ([`capture_node`])
pub const EE_TECH_CAPTURE_NODE_SIZE: u32 = 17 * 4;
/// The bytes of a tree's state ([`capture_tree`])
pub const EE_TECH_CAPTURE_TREE_SIZE: u32 = 5 * 4;

pub(crate) fn tag(name: &[u8; 4]) -> u32 {
    u32::from_le_bytes(*name)
}

#[derive(Default)]
pub(crate) struct Bytes(pub(crate) Vec<u8>);

impl Bytes {
    pub(crate) fn i32(&mut self, v: i64) -> &mut Self {
        self.0.extend_from_slice(&(v as i32).to_le_bytes());
        self
    }
    pub(crate) fn u32(&mut self, v: u32) -> &mut Self {
        self.0.extend_from_slice(&v.to_le_bytes());
        self
    }
    pub(crate) fn f32(&mut self, v: f32) -> &mut Self {
        self.0.extend_from_slice(&v.to_le_bytes());
        self
    }
}

/// A node's state: id, epoch, obsolete epoch, the flags (researched, obsolete, available, editor-obsoleted,
/// allowed), the research delay, the prerequisite flags (an epoch's are never set nor read: 0), the tree's
/// current/start/end epoch and epochs before wonders (-1 without a tree), the epoch count, the record's kind, its
/// flags (makes a unit, counts toward the epoch, available with the epoch, researched with it) and the four
/// prerequisites (-1 without a record).
pub(crate) fn node_bytes(
    node: &EeTechNodeFields,
    data: Option<&EeTechNodeDataFields>,
    tree: Option<&EeTechTreeFields>,
    epoch_count: i32,
) -> Bytes {
    let mut r = Bytes::default();
    r.i32(data.map_or(-1, |d| d.id.raw().into())).i32(node.epoch as i64).i32(node.obsolete_epoch as i64);
    r.u32(
        node.is_researched as u32
            | (node.is_obsolete as u32) << 1
            | (node.is_available as u32) << 2
            | (node.scen_editor_obsoleted as u32) << 3
            | (node.is_allowed as u32) << 4,
    );
    r.i32(node.research_delay as i64);
    let is_epoch = data.is_some_and(|d| super::tree::is_epoch_id(d.id, epoch_count));
    r.u32(if is_epoch { 0 } else { node.prerequisite_flags as u32 });
    match tree {
        Some(t) => r
            .i32(t.current_epoch as i64)
            .i32(t.start_epoch as i64)
            .i32(t.end_epoch as i64)
            .i32(t.epochs_before_wonders as i64),
        None => r.i32(-1).i32(-1).i32(-1).i32(-1),
    };
    r.i32(epoch_count as i64);
    match data {
        Some(d) => r
            .i32(d.kind as i64)
            .u32(
                d.makes_unit as u32
                    | (d.counts_toward_epoch as u32) << 1
                    | (d.available_with_epoch as u32) << 2
                    | (d.researched_with_epoch as u32) << 3,
            )
            .i32(d.prerequisites[0].raw().into())
            .i32(d.prerequisites[1].raw().into())
            .i32(d.prerequisites[2].raw().into())
            .i32(d.prerequisites[3].raw().into()),
        None => r.i32(-1).u32(0).i32(-1).i32(-1).i32(-1).i32(-1),
    };
    r
}

pub(crate) fn tree_bytes(tree: &EeTechTreeFields, player_index: i32) -> Bytes {
    let mut r = Bytes::default();
    r.i32(player_index as i64)
        .i32(tree.current_epoch as i64)
        .i32(tree.start_epoch as i64)
        .i32(tree.end_epoch as i64)
        .i32(tree.epochs_before_wonders as i64);
    r
}

/// [`node_bytes`] ([`EE_TECH_CAPTURE_NODE_SIZE`] bytes): a node's state, its data's and its tree's.
pub fn capture_node(
    node: &EeTechNodeFields,
    data: Option<&EeTechNodeDataFields>,
    tree: Option<&EeTechTreeFields>,
    epoch_count: i32,
) -> Vec<u8> {
    node_bytes(node, data, tree, epoch_count).0
}

/// A tree's state ([`EE_TECH_CAPTURE_TREE_SIZE`] bytes): the player index, the current, start and end epoch, the
/// epochs before wonders.
pub fn capture_tree(tree: &EeTechTreeFields, player_index: i32) -> Vec<u8> {
    tree_bytes(tree, player_index).0
}

/// CVAF and CVAP start with the same player fields. The last CVAF flag
/// also comes from this snapshot, before any host calls.
pub fn civilization_fields(player: Option<&crate::world::Player>) -> (Vec<u8>, bool) {
    let mut r = Bytes::default();
    let Some(p) = player else {
        r.i32(-1);
        return (r.0, false);
    };
    r.i32(p.raw_id() as i64)
        .i32(p.fields.population_limit_bonus as i64)
        .f32(p.fields.tribute_fee)
        .u32(p.fields.bb44 as u32)
        .f32(p.fields.conversion_factor)
        .f32(p.saved.high_ground_bonus)
        .i32(p.fields.share_bonus as i64)
        .i32(p.fields.mining_limit as i64);
    (r.0, p.saved.civ_upgrades_purchased)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum UpgradePhase {
    Before,
    After,
    AfterPower,
}

/// CVAP's before and after snapshots refer to the same class IDs, but
/// resolve the published player again after the upgrade's effects run.
pub(super) struct UpgradeRecord {
    record: Bytes,
    upgrade: CivUpgrade,
    types: Vec<ClassId>,
}

impl UpgradeRecord {
    pub(super) fn begin(world: &crate::World, upgrade: CivUpgrade, player: PlayerId, types: &[ClassId]) -> Self {
        let handle = crate::units::player_units::Roster::Slot(player).resolve_key(world);
        let types = if handle.is_none() { &[] } else { types };
        let mut record = Bytes::default();
        record.u32(upgrade.to_record()).i32(player.raw().into());
        record.0.extend(civilization_upgrades(world, handle, types, UpgradePhase::Before));
        Self { record, upgrade, types: types.to_vec() }
    }

    pub(super) fn finish(mut self, world: &crate::World, handle: Option<PlayerHandle>, result: bool) -> Vec<u8> {
        self.record.u32(u32::from(result));
        let phase = if civ::is_power_level(&world.data.rules, self.upgrade.level()) {
            UpgradePhase::AfterPower
        } else {
            UpgradePhase::After
        };
        self.record.0.extend(civilization_upgrades(world, handle, &self.types, phase));
        self.record.0
    }
}

/// CVAP. The first half includes the class count and IDs. The second
/// reuses those exact IDs even if the upgrade changed their slots.
pub fn civilization_upgrades(
    world: &crate::World,
    player: Option<PlayerHandle>,
    types: &[ClassId],
    phase: UpgradePhase,
) -> Vec<u8> {
    let p = world.player_by_handle(player);
    let mut r = Bytes(civilization_fields(p).0);
    if phase == UpgradePhase::Before {
        r.u32(types.len() as u32);
    }
    for &kind in types {
        if phase == UpgradePhase::Before {
            r.u32(kind.raw().into());
        }
        let upgrade = world
            .class(kind)
            .and_then(|_| p?.objects.upgrades.get(kind.index()))
            .and_then(|&handle| world.upgrade(handle));
        if let Some(upgrade) = upgrade {
            r.0.extend(crate::scenario::event::upgrade_bytes(&upgrade.fields));
        } else {
            r.u32(0);
        }
    }
    if let Some(p) = p.filter(|_| phase == UpgradePhase::AfterPower) {
        let purchased = p.civilization.purchased_upgrades.as_slice();
        // Flaming Arrows through the two IDs after Just In Time Manufacturing.
        for id in 0x26..=0x3c + 2 {
            r.u32(civ::has_power(&world.data.rules, purchased, CivPower::new(id)) as u32);
        }
        r.0.extend(civilization_tree(world, player));
    }
    r.0
}

/// CVAP preserves both the per-epoch keys and missing catalogue entries.
fn civilization_tree(world: &crate::World, player: Option<PlayerHandle>) -> Vec<u8> {
    let Some(tree) =
        world.player_id_of_addr(player).and_then(|id| world.player(id)).and_then(|p| p.objects.technologies)
    else {
        return Vec::new();
    };
    let s = world.tech();
    let fields = s.tree_fields(tree);
    let mut r = tree_bytes(fields, fields.player_index);
    let ids = s.node_keys(tree, None);
    let count = r.0.len();
    r.u32(0);
    for id in ids {
        let flags = s.tree_get(tree, id).map_or(0, |node| {
            let f = s.fields(node);
            f.is_researched as u32
                | (f.is_obsolete as u32) << 1
                | (f.is_available as u32) << 2
                | (f.is_allowed as u32) << 3
                | 16
        });
        r.i32(id.raw().into()).u32(flags);
    }
    let n = ((r.0.len() - count - 4) / 8) as u32;
    r.0[count..count + 4].copy_from_slice(&n.to_le_bytes());
    r.0
}

/// EVHP: one unit's hit points (0) or flight time (1) rescaled by an effect.
#[cfg(not(test))]
pub(crate) fn capture_rescale(
    owner: &capture::Recording,
    unit: crate::ids::SavedUnitId,
    value: super::effects::RescaledValue,
) {
    owner.commit(tag(b"EVHP"), &rescale_bytes(unit, value).0);
}

fn rescale_bytes(unit: crate::ids::SavedUnitId, value: super::effects::RescaledValue) -> Bytes {
    let mut r = Bytes::default();
    let scale = value.change;
    r.i32(i64::from(scale.stat == super::effects::ScaledStat::FlightTime))
        .u32(unit.raw())
        .i32(value.before.into())
        .u32(scale.maximum.old)
        .i32(scale.maximum.new.into())
        .f32(value.amount);
    r
}

/// CALC: class, caster, target, location, player and creation status.
pub(super) fn calamity(owner: &capture::Recording, order: super::calamity_record::CastOrder, created: bool) {
    use super::calamity_record::CastTarget;
    let (kind, id, x, y) = match order.target {
        CastTarget::Global => (0, 0, 0, 0),
        CastTarget::Location(x, y) => (1, 0, x, y),
        CastTarget::Unit(id) => (2, id, 0, 0),
    };
    let mut r = Bytes::default();
    r.i32(kind).u32(order.class.raw().into()).u32(order.caster).u32(id);
    r.i32(x.into()).i32(y.into()).u32(order.player).u32(u32::from(created));
    owner.commit(tag(b"CALC"), &r.0);
}

/// Nested TNWK walks belong to the current tech host. A nested host has its
/// own stack, including when a callback starts a separate tree operation.
#[derive(Default)]
pub(super) struct Walks(Vec<Vec<[i32; 2]>>);

impl Walks {
    pub(super) fn begin(&mut self) {
        self.0.push(Vec::new());
    }

    pub(super) fn step(&mut self, id: TechnologyId, action: Option<MemberAction>) {
        if let Some(steps) = self.0.last_mut() {
            steps.push([id.raw(), action.map_or(0, MemberAction::trace)]);
        }
    }

    pub(super) fn finish(&mut self) -> Vec<[i32; 2]> {
        self.0.pop().unwrap_or_default()
    }
}

/// TRTE's head and the steps executed by this ResearchToEpoch.
pub(super) fn research_to_epoch_bytes(epoch: i32, epochs: i32, local: bool, steps: &[[i32; 2]]) -> Vec<u8> {
    let mut r = Bytes::default();
    r.i32(epoch as i64).i32(epochs as i64).u32(local as u32).u32(steps.len() as u32);
    for &[step, id] in steps {
        r.i32(step as i64).i32(id as i64);
    }
    r.0
}

/// EVUN records belong to the event host executing the unit walk.
#[derive(Default)]
pub(crate) struct UnitSteps(Vec<[i32; 7]>);

impl UnitSteps {
    #[cfg(not(test))]
    pub(crate) fn push(&mut self, step: [i32; 7]) {
        self.0.push(step);
    }

    fn bytes(&mut self, header: [i32; 5]) -> Vec<u8> {
        let mut r = Bytes::default();
        for field in header {
            r.i32(field as i64);
        }
        r.u32(self.0.len() as u32);
        for field in self.0.drain(..).flatten() {
            r.i32(field as i64);
        }
        r.0
    }

    #[cfg(not(test))]
    pub(crate) fn commit(&mut self, owner: &capture::Recording, header: [i32; 5]) {
        if owner.active() {
            owner.commit(tag(b"EVUN"), &self.bytes(header));
        }
    }
}

/// TNWK and TNMT share a header. Media queries have no steps.
pub(super) fn capture_walk(kind: i32, player_index: i32, [a, b, result]: [i32; 3], steps: &[[i32; 2]]) -> Vec<u8> {
    let mut r = Bytes::default();
    r.i32(kind as i64).i32(player_index as i64).i32(a as i64).i32(b as i64).i32(result as i64).u32(steps.len() as u32);
    for &[id, action] in steps {
        r.i32(id as i64).i32(action as i64);
    }
    r.0
}

/// The tag of a walk's record: TNMT for the walks other threads ask too (kinds 6 and 10), else TNWK.
pub fn capture_walk_tag(kind: i32) -> u32 {
    if kind == 6 || kind == 10 {
        tag(b"TNMT")
    } else {
        tag(b"TNWK")
    }
}

// ---- CVMG: the civilization manager's and the powers' data and every query over it (was EECivCapture.cpp's
// CaptureManager; the premade civilizations' files, loaded through the C++, are the record's tail)

fn push_record<T: CivRecord>(r: &mut Bytes, v: &T) {
    v.write_le_bytes(&mut r.0);
}

/// A text as the C++'s Text: its strlen, then its bytes.
fn text(r: &mut Bytes, t: &[u8]) {
    let t = &t[..t.iter().position(|&b| b == 0).unwrap_or(t.len())];
    r.u32(t.len() as u32);
    r.0.extend_from_slice(t);
}

fn find_key(t: &civ::CivTables, rules: &ee_data::rules::Rules, key: &[u8]) -> (bool, CivUpgrade) {
    match t.find_upgrade_key(rules, key) {
        Some(u) => (true, u),
        None => (false, CivUpgrade::from_record(0xdead_beef)),
    }
}

fn civ_manager_bytes(t: &civ::CivTables, rules: &ee_data::rules::Rules) -> (Bytes, Vec<EeTechCivEntry>) {
    let mut r = Bytes::default();
    let count = t.category_count();
    r.u32(count);
    for i in 0..=count {
        // one past: GetCategory's false
        let entry = t.category(i);
        r.u32(entry.is_some() as u32);
        if let Some(e) = entry {
            push_record(&mut r, e);
        }
        r.u32(entry.is_some() as u32).i32(entry.map_or(-7, |e| e.name_id as i64));
        let levels = t.level_count(i);
        r.u32(levels);
        for k in 0..=levels + 1 {
            let (ok, v, b) = match t.category_level(i, k) {
                Some(l) => (true, l.value, l.bonus),
                None => (false, -7.0f32, -7.0f32),
            };
            r.u32(ok as u32).f32(v).f32(b);
        }
        let id = t.ids.get(i as usize).map_or(&[][..], |v| v.as_slice());
        text(&mut r, id);
    }
    let civs: &[EeTechCivEntry] = &t.civilizations;
    r.u32(civs.len() as u32);
    for c in civs {
        push_record(&mut r, c);
    }
    r.u32(t.eras.len() as u32);
    for &era in &t.eras {
        r.i32(era as i64);
        let of_type: Vec<&EeTechCivEntry> = civs.iter().filter(|c| c.era_name_id == era).collect();
        r.u32(of_type.len() as u32);
        for c in of_type {
            r.i32(c.index as i64);
        }
    }
    // the upgrades: values, costs, keys both ways, legacy ids, counts
    let upgrades = t.upgrades();
    r.u32(upgrades.len() as u32);
    for &u in &upgrades {
        r.u32(u.to_record());
    }
    let mut some: Vec<CivUpgrade> = Vec::new();
    for &u in &upgrades {
        let (ok, v, b) = match t.category_level(u.category(), u.level()) {
            Some(l) => (true, l.value, l.bonus),
            None => (false, -7.0f32, -7.0f32),
        };
        r.u32(ok as u32).f32(v).f32(b);
        r.i32(t.extra_cost(u) as i64);
        r.i32(civ::civ_count_in_category(u, &some) as i64);
        some.push(u);
        let (keyed, key) = match t.upgrade_key(rules, u) {
            Some(k) => (true, k),
            None => (false, Vec::new()),
        };
        r.u32(keyed as u32);
        text(&mut r, &key);
        let (ok, back) = find_key(t, rules, &key);
        r.u32(ok as u32).u32(back.to_record());
        let file = u.to_file();
        r.u32(u.fits_file() as u32).u32(file).u32(CivUpgrade::from_file(file).to_record());
    }
    // keys that are not upgrades
    for key in [&b""[..], b".", b"nokey", b"special_powers.", b".attack", b"x.attack", b"special_powers.x"] {
        let (ok, back) = find_key(t, rules, key);
        r.u32(ok as u32).u32(back.to_record());
    }
    // the levels: names, powers
    for level in 0..=0x50u32 {
        r.i32(civ::level_name_id(rules, level) as i64);
        r.u32(civ::is_power_level(rules, level) as u32);
        r.u32(civ::power_level(rules, CivPower::new(level as i32)));
        r.u32(t.power_upgrade(level).to_record());
        r.u32(CivUpgrade::new(level & 7, level).to_record());
    }
    // the powers
    r.u32(t.powers.len() as u32);
    for id in 0x20..=0x42 {
        let (ok, power) = match t.power(CivPower::new(id)) {
            Some(p) => (true, *p),
            None => (false, EeTechCivPower::default()),
        };
        r.u32(ok as u32);
        push_record(&mut r, &power);
    }
    (r, civs.to_vec())
}

/// The recording and the immutable civilization catalogue used by one application.
/// Neither the stream nor the world stays borrowed over file or upgrade callbacks.
#[derive(Clone)]
pub struct CivilizationFiles {
    owner: std::sync::Arc<capture::Recording>,
    tables: std::sync::Arc<civ::CivTables>,
    data: std::sync::Arc<ee_data::tables::SimulationData>,
}

impl CivilizationFiles {
    pub fn from_world(world: &crate::World) -> Self {
        Self { owner: world.shared.recording.clone(), tables: world.tech().civ.clone(), data: world.data.clone() }
    }

    /// CVMG's head, once per recording. The caller appends the premade files.
    pub fn manager(&self) -> Option<(Vec<u8>, Vec<EeTechCivEntry>)> {
        if !self.owner.claim_civ_manager() {
            return None;
        }
        let (head, entries) = civ_manager_bytes(&self.tables, self.rules());
        Some((head.0, entries))
    }

    pub fn rules(&self) -> &ee_data::rules::Rules {
        &self.data.rules
    }
    pub fn mods(&self) -> &ee_data::traits::CivilizationMods {
        &self.data.civilizations
    }
    pub fn tables(&self) -> &civ::CivTables {
        &self.tables
    }
    pub fn recording(&self) -> &capture::Recording {
        &self.owner
    }

    pub fn commit(&self, name: &[u8; 4], payload: &[u8]) {
        self.owner.commit(tag(name), payload);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rescale_record_keeps_the_unsigned_old_maximum_and_the_signed_replacement() {
        use crate::tech::effects::{MaximumChange, Rescale, RescaledValue, ScaledStat};
        let unit = crate::ids::SavedUnitId::new(0x8000_0001);
        for (stat, kind) in [(ScaledStat::HitPoints, 0), (ScaledStat::FlightTime, 1)] {
            let maximum = MaximumChange { old: u32::MAX, new: -20 };
            let change = Rescale { stat, unit_type: ClassId::new(7), maximum };
            let before = 1 << 30;
            let value = RescaledValue { change, before, amount: maximum.rescale(before), applies: true };
            let bytes = rescale_bytes(unit, value);
            assert_eq!(words(&bytes.0), [kind, i32::MIN + 1, before, -1, -20, (-5.0f32).to_bits() as i32]);
        }
    }

    #[test]
    fn the_apply_halves_of_a_player_who_does_not_play() {
        let world = crate::World::new();
        let before = UpgradeRecord::begin(
            &world,
            CivUpgrade::new(1, 2),
            PlayerId::new(16).unwrap(),
            &[ClassId::new(2), ClassId::new(3)],
        );
        let bytes = before.finish(&world, None, true);
        assert_eq!(bytes, [2, 0, 1, 0, 16, 0, 0, 0, 255, 255, 255, 255, 0, 0, 0, 0, 1, 0, 0, 0, 255, 255, 255, 255]);
    }

    fn words(b: &[u8]) -> Vec<i32> {
        b.chunks(4).map(|c| i32::from_le_bytes(c.try_into().unwrap())).collect()
    }

    #[test]
    fn civilization_files_hold_the_original_rules_tables_and_stream_across_reload() {
        let mut world = crate::World::new();
        let files = CivilizationFiles::from_world(&world);
        let owner = world.shared.recording.clone();
        world.tech_mut().civ_mut().eras.push(44);
        std::sync::Arc::make_mut(&mut world.data).rules.civ_builder.attributes.clear();
        let upgrades = [CivUpgrade::new(2, 49)];
        assert!(civ::has_power(files.rules(), &upgrades, ee_data::known::civ_power::CAMOUFLAGE));
        assert!(files.tables().eras.is_empty());
        let changed = CivilizationFiles::from_world(&world);
        assert_eq!(changed.tables().eras, [44]);
        assert!(!civ::has_power(changed.rules(), &upgrades, ee_data::known::civ_power::CAMOUFLAGE));
        drop(world);
        assert!(std::ptr::eq(files.recording(), owner.as_ref()));
        assert!(std::ptr::eq(changed.recording(), files.recording()));
    }

    #[test]
    fn civilization_upgrade_halves_keep_missing_classes_and_player_fields() {
        let mut world = crate::World::new();
        let mut p = crate::world::Player::new();
        p.rts.player_id = PlayerId::new(4).unwrap();
        p.saved.civ_upgrades_purchased = true;
        p.fields.mining_limit = 9;
        assert!(civilization_fields(Some(&p)).1);
        let player = Some(world.register_unplaced_player(Box::new(p)));
        let before = words(&civilization_upgrades(
            &world,
            player,
            &[ClassId::new(1), ClassId::new(u16::MAX)],
            UpgradePhase::Before,
        ));
        assert_eq!(before[0], 4);
        assert_eq!(&before[7..], &[9, 2, 1, 0, 65535, 0]);
        let after = words(&civilization_upgrades(
            &world,
            player,
            &[ClassId::new(1), ClassId::new(u16::MAX)],
            UpgradePhase::After,
        ));
        assert_eq!(&after[7..], &[9, 0, 0]);
        assert_eq!(words(&civilization_upgrades(&world, None, &[ClassId::new(1)], UpgradePhase::After)), [-1, 0]);
    }

    #[test]
    fn civilization_uses_the_players_tree_keys_and_catalogue() {
        let mut world = crate::World::new();
        let slot = crate::ids::PlayerId::new(1).unwrap();
        world.set_player(slot, Box::new(crate::world::Player::new()));
        let player = world.player_key(slot);
        assert!(civilization_tree(&world, player).is_empty());
        let s = world.tech_mut();
        let tree = s.new_tree();
        let epoch = s.prepare_epoch(tree, 0);
        let node = s.prepare_node(epoch);
        s.node_data_mut(node).unwrap().fields.id = TechnologyId::new(1000);
        let f = s.fields_mut(node);
        f.is_researched = true;
        f.is_obsolete = false;
        f.is_available = true;
        f.is_allowed = false;
        s.index_database_node(epoch, 0, node);
        s.lists_mut(epoch).unwrap().nodes.insert(TechnologyId::new(2000), node);
        assert_eq!(s.node_keys(tree, Some(-1)).count(), 0);
        assert_eq!(s.node_keys(tree, Some(0)).collect::<Vec<_>>(), [1000, 2000].map(TechnologyId::new));
        world.player_mut(slot).unwrap().objects.technologies = Some(tree);
        let bytes = civilization_tree(&world, player);
        assert_eq!(&words(&bytes)[5..], &[2, 1000, 21, 2000, 0]);
    }

    #[test]
    fn a_node_s_state() {
        let n = EeTechNodeFields {
            is_researched: true,
            is_allowed: true,
            prerequisite_flags: 6,
            epoch: 3,
            obsolete_epoch: 14,
            research_delay: 2,
            ..Default::default()
        };
        let mut d = EeTechNodeDataFields {
            id: TechnologyId::new(1004),
            kind: 3,
            makes_unit: true,
            researched_with_epoch: true,
            prerequisites: [1001, -1, -1, -1].map(TechnologyId::new),
            ..Default::default()
        };
        let t = EeTechTreeFields {
            current_epoch: 4,
            start_epoch: 1,
            end_epoch: 14,
            epochs_before_wonders: 1,
            ..Default::default()
        };
        let out = capture_node(&n, Some(&d), Some(&t), 15);
        assert_eq!(out.len() as u32, EE_TECH_CAPTURE_NODE_SIZE);
        assert_eq!(words(&out), [1004, 3, 14, 0x11, 2, 6, 4, 1, 14, 1, 15, 3, 9, 1001, -1, -1, -1]);
        // an epoch's prerequisite flags read 0; no record and no tree: -1s
        d.id = TechnologyId::new(2);
        let r = node_bytes(&n, Some(&d), None, 15);
        assert_eq!(words(&r.0)[5..10], [0, -1, -1, -1, -1]);
        let r = node_bytes(&n, None, None, 15);
        assert_eq!(words(&r.0)[0], -1);
        assert_eq!(words(&r.0)[11..], [-1, 0, -1, -1, -1, -1]);
        let tr = capture_tree(&t, 2);
        assert_eq!(tr.len() as u32, EE_TECH_CAPTURE_TREE_SIZE);
        assert_eq!(words(&tr), [2, 4, 1, 14, 1]);
    }

    #[test]
    fn the_collections() {
        assert_eq!(research_to_epoch_bytes(5, 15, true, &[]).len(), 16);
        let out = research_to_epoch_bytes(5, 15, true, &[[1, 3], [4, 3]]);
        assert_eq!(words(&out), [5, 15, 1, 2, 1, 3, 4, 3]);
        let mut walks = Walks::default();
        walks.begin();
        walks.step(TechnologyId::new(1004), Some(MemberAction::SetPrerequisite));
        walks.begin();
        walks.step(TechnologyId::new(17), Some(MemberAction::MakeAvailable));
        walks.step(TechnologyId::new(19), None);
        walks.step(TechnologyId::new(23), Some(MemberAction::Research));
        walks.step(TechnologyId::new(29), Some(MemberAction::Obsolete));
        assert_eq!(walks.finish(), [[17, 1], [19, 0], [23, 1], [29, 1]]);
        let b = capture_walk(3, 1, [7, 8, 9], &walks.finish());
        assert_eq!(words(&b), [3, 1, 7, 8, 9, 1, 1004, 2]);
        assert_eq!(capture_walk_tag(6), tag(b"TNMT"));
        assert_eq!(capture_walk_tag(3), tag(b"TNWK"));
    }

    #[test]
    fn simultaneous_event_hosts_drain_only_their_own_units() {
        let mut outer = UnitSteps(vec![[1, 2, 3, 4, 5, 1, 7]]);
        let mut nested = UnitSteps(vec![[8, 9, 10, 11, 12, 0, 13]]);
        let header = [2, 3, 4, 5, 6];
        assert_eq!(words(&nested.bytes(header)), [2, 3, 4, 5, 6, 1, 8, 9, 10, 11, 12, 0, 13]);
        assert_eq!(words(&outer.bytes(header)), [2, 3, 4, 5, 6, 1, 1, 2, 3, 4, 5, 1, 7]);
        assert_eq!(words(&outer.bytes(header)), [2, 3, 4, 5, 6, 0]);
    }

    #[test]
    fn the_civ_manager_head() {
        // the head starts with the category count, and each category's known flag; it always ends with the 0x23
        // powers' records (a flag and 152 bytes each). Both heads use the same empty test tables.
        let _fixture = crate::tech::civ_tests::CivFixture::empty();
        let empty = || {
            civ::catalog().category_count() == 0 && civ::premade_civilizations().is_empty() && civ::civ_era_count() == 0
        };
        assert!(empty());
        let (r, entries) = civ_manager_bytes(&civ::catalog(), &ee_data::rules::Rules::default());
        assert!(entries.is_empty());
        assert_eq!(words(&r.0[..4])[0] as u32, civ::catalog().category_count());
        assert!(r.0.len() >= 4 + 0x51 * 20 + 4 + 0x23 * (4 + std::mem::size_of::<EeTechCivPower>()));
        assert_eq!(std::mem::size_of::<EeTechCivPower>(), 152);
        assert_eq!(std::mem::size_of::<EeTechCivEntry>(), 120);
        let mut b = Bytes::default();
        text(&mut b, b"ab\0cd");
        assert_eq!(b.0, [2, 0, 0, 0, b'a', b'b']);
        assert_eq!(
            find_key(&civ::catalog(), &ee_data::rules::Rules::default(), b"nokey"),
            (false, CivUpgrade::from_record(0xdeadbeef))
        );
        let (Bytes(p), premade) = civ_manager_bytes(&civ::catalog(), &ee_data::rules::Rules::default());
        assert!(premade.is_empty());
        assert!(empty());
        assert_eq!(p, r.0);
    }
}
