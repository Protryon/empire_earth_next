use super::*;
use crate::ids::{PlayerHandle, UnitClassHandle, UnitHandle};
use std::collections::BTreeMap;

/// A world of one player, its unit class and upgrade, the effect table and the units (fake handles), recording
/// every statement.
#[derive(Default)]
struct Fake {
    effects: Vec<EeScenarioEvEffect>,
    player: Box<EeUnitsPlayerFields>,
    class: Box<EeUnitsUnitClassFields>,
    upgrade: Box<EeUnitsUnitClassUpgradeFields>,
    upgrade_slot: Option<crate::ids::StatsHandle>,
    events: Vec<Vec<i32>>,
    pending: Vec<u64>,
    upgrades: Vec<(PlayerHandle, usize)>,
    group_class: Option<UnitClassHandle>,
    group_first: u64,
    node: Option<TechNodeId>,
    button: usize,
    replacement: u64,
    hp: Vec<(u64, i32)>,
    sight: Vec<(u64, bool)>,
    buttons: Vec<(TechNodeId, u32)>,
    media: Vec<(crate::ids::StatsHandle, MediaSlot, usize)>,
    groups: Vec<usize>,
    paths: Vec<u32>,
    path_members: Vec<u32>,
    copies: Vec<(Option<crate::ids::StatsHandle>, Option<crate::ids::StatsHandle>)>,
    queued: Vec<(PlayerHandle, u64, i32)>,
    replaced: Vec<(Option<UnitHandle>, i32, u64)>,
    restored: Vec<(u64, usize)>,
    carried: Option<u64>,
    /// unit handle -> (hit points, complex, next)
    units: BTreeMap<u64, (u64, bool, u64)>,
    unit_reads: std::cell::RefCell<Vec<u64>>,
    capture: bool,
    player_edits: usize,
    player_number: u32,
    unit_number: Option<u32>,
    enabled: bool,
    names: Vec<(Option<crate::ids::StatsHandle>, f32)>,

    next_event: Option<Vec<i32>>,
    records: Vec<Record>,
    steps: Vec<(u32, bool, i32)>,
    walks: Vec<[i32; 5]>,
    rescales: Vec<(i32, u32, i32)>,
    of_type: Vec<u64>,
    class_sets: BTreeMap<u32, Vec<Option<UnitClassHandle>>>,
    visited_classes: Vec<u64>,
}

const PLAYER: PlayerHandle = PlayerHandle::fixture(0x1000);
const CLASS: UnitClassHandle = UnitClassHandle::fixture(0x2000);
const UPGRADE: Option<crate::ids::StatsHandle> = crate::ids::StatsHandle::from_raw(0x3000);

impl Fake {
    fn new() -> Fake {
        let class = EeUnitsUnitClassFields {
            mUnitType: 7,
            mAttack: 10,
            mHitPoints: 100,
            mTechnology: 55,
            ..Default::default()
        };
        let upgrade = EeUnitsUnitClassUpgradeFields { mAttack: 12.0, mMaxHitPoints: 100, ..Default::default() };
        Fake {
            player_number: 2,
            class: Box::new(class),
            upgrade: Box::new(upgrade),
            upgrade_slot: UPGRADE,
            ..Default::default()
        }
    }
}
impl EventEffects for Fake {
    fn loading(&mut self, _: &crate::World) -> bool {
        false
    }
    fn published_player(&self, _index: i32, _: &crate::World) -> Option<Option<PlayerHandle>> {
        Some(Some(PLAYER))
    }
    fn current_player(&mut self, _: &crate::World) -> Option<PlayerHandle> {
        Some(PLAYER)
    }
    fn research(&mut self, _target: TreeTarget<TechNodeId>, _sim_world: &mut crate::World) -> i32 {
        0
    }
    fn make_area_effects(&mut self, _unit: UnitHandle, _sim_world: &mut crate::World) {}
    fn sight(&mut self, unit: UnitHandle, on: bool, _sim_world: &mut crate::World) {
        self.sight.push((unit.raw_u64(), on))
    }
    fn set_flight(&mut self, _unit: UnitHandle, _value: i32, _sim_world: &mut crate::World) {}
    fn set_hit_points(&mut self, unit: UnitHandle, value: i32, _sim_world: &mut crate::World) {
        self.hp.push((unit.raw_u64(), value))
    }
    fn class_media(
        &mut self,
        upgrade: crate::ids::StatsHandle,
        slot: MediaSlot,
        value: NonZeroUsize,
        _sim_world: &mut crate::World,
    ) {
        self.media.push((upgrade, slot, value.get()))
    }
    fn refresh_group(&mut self, group: usize, _: &mut crate::World) {
        self.groups.push(group)
    }
    fn background(&mut self, _: &mut crate::World) {}
    fn swap_graphic(
        &mut self,
        _progress: AnimationProgress,
        _old: u64,
        _model: NonZeroUsize,
        _sim_world: &mut crate::World,
    ) {
    }
    fn obsolete(&mut self, _target: TreeTarget<i32>, _sim_world: &mut crate::World) {}
    fn prerequisite(&mut self, _target: TreeTarget<i32>, _id: i32, _sim_world: &mut crate::World) {}
    fn replace_queued(
        &mut self,
        player: PlayerHandle,
        class: Option<UnitClassHandle>,
        technology: i32,
        _sim_world: &mut crate::World,
    ) {
        self.queued.push((player, UnitClassHandle::opt_u64(class), technology))
    }
    fn replace_unit(
        &mut self,
        request: crate::units::uu_body::Replacement,
        _sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        self.replaced.push((request.unit, request.player as i32, UnitClassHandle::opt_u64(request.class)));
        UnitHandle::from_u64(self.replacement)
    }
}

impl EvHost for Fake {
    fn capturing(&mut self) -> bool {
        self.capture
    }
    fn record(&self, tag: u32) -> Record {
        Record::for_recording(tag, Default::default())
    }
    fn commit(&mut self, record: &Record) {
        self.records.push(record.clone());
        if let Some(row) = self.next_event.take() {
            self.events[0] = row;
            self.player_number = 6;
            self.unit_number = Some(37);
        }
    }
    fn unit_step(&mut self, unit: EventUnit, applies: bool, value: i32) {
        self.steps.push((unit.id, applies, value));
    }
    fn unit_walk(&mut self, record: WalkRecord) {
        self.walks.push(record.fields());
    }
    fn rescale(&mut self, what: i32, unit: u32, value: i32, _old: u32, _new: i32, _amount: f32) {
        self.rescales.push((what, unit, value));
    }
    fn units_of_type(&mut self, _unit_type: i32, _index: i32, _sim_world: &crate::World) -> Vec<UnitHandle> {
        UnitHandle::list(self.of_type.clone())
    }
    type Records = Self;
    fn read_targets<R>(&mut self, read: impl FnOnce(EventTargets<'_, Self>) -> R, _sim_world: &crate::World) -> R {
        read(EventTargets::new(self))
    }
    fn edit_event<R>(&mut self, edit: impl FnOnce(EventMutation<'_, Self>) -> R, _sim_world: &mut crate::World) -> R {
        edit(EventMutation::new(self))
    }
}
impl Fake {
    fn upgrade(&mut self, player: PlayerHandle, index: usize) -> Option<crate::ids::StatsHandle> {
        self.upgrades.push((player, index));
        self.upgrade_slot
    }
}
impl EventRoster for Fake {
    fn conversion_owner(
        &self,
        _: i32,
        _: Option<PlayerHandle>,
        published: Option<Option<PlayerHandle>>,
    ) -> Option<Option<PlayerHandle>> {
        published
    }
    fn button_asset(&self, _index: u32) -> Option<NonZeroUsize> {
        NonZeroUsize::new(self.button)
    }
    fn attribute_classes(&self, _: PlayerHandle, e: &EeScenarioEvEffect) -> Vec<Option<UnitClassHandle>> {
        if e.mUnitClass != -1 {
            vec![Some(CLASS)]
        } else {
            self.class_sets.get(&(e.mUnitSet as u32)).cloned().unwrap_or_default()
        }
    }
    fn event_context(&self, player: Option<PlayerHandle>, _index: i32) -> EventContext {
        EventContext { player: player.or(Some(PLAYER)), loading: false }
    }
    fn tree_node(&self, _player: PlayerHandle, _technology: i32) -> Option<TechNodeId> {
        self.node
    }
    fn research_target(&self, _player: PlayerHandle, _technology: i32) -> Option<TreeTarget<TechNodeId>> {
        None
    }
    fn active_target(&self, _player: PlayerHandle, _technology: i32) -> Option<TreeTarget<i32>> {
        None
    }
    fn media_target(&self, _player: PlayerHandle, _effect: &EeScenarioEvEffect, _id: i32) -> Option<EventMedia> {
        None
    }
    fn unit_number(&self, unit: UnitHandle) -> u32 {
        self.unit_number.unwrap_or((unit.raw_u64() & 0xff) as u32)
    }
    fn event_slot(&self, event: i32, index: usize) -> (usize, Option<EventStep>) {
        let Some(row) = self.events.get(event as usize) else { return (0, None) };
        (
            row.len(),
            row.get(index).map(|&id| EventStep {
                key: id as u32,
                effect: self.effects.get(id as u32 as usize).copied(),
                enabled: self.enabled,
            }),
        )
    }

    fn unit_state(&self, unit: UnitHandle) -> EventUnit {
        let unit = unit.raw_u64();
        self.unit_reads.borrow_mut().push(unit);
        let (hp, complex, next) = self.units.get(&unit).copied().unwrap_or_default();
        EventUnit {
            id: (unit & 0xff) as u32,
            next: UnitHandle::from_u64(next),
            class: self.group_class,
            complex: complex.then(|| UnitHandle::from_u64(unit + 1)).flatten(),
            view: EeTechUnitView {
                unit_type: 7,
                hit_points: hp as i32,
                flags: EE_TECH_UNIT_ON_TILE
                    | if Some(unit) == self.carried { EE_TECH_UNIT_CARRIED } else { 0 }
                    | if complex { EE_TECH_UNIT_BUILT | EE_TECH_UNIT_COMPLEX } else { 0 },
                flight_time: 0,
            },
        }
    }
    fn first_unit(&self, _player: PlayerHandle) -> Option<UnitHandle> {
        UnitHandle::from_u64(*self.units.keys().next()?)
    }
    fn unit_handles(&self, player: PlayerHandle) -> Vec<UnitHandle> {
        std::iter::successors(self.first_unit(player), |unit| UnitHandle::from_u64(self.units.get(&unit.raw_u64())?.2))
            .collect()
    }
    fn pending(&self, _player: PlayerHandle, index: usize) -> Option<UnitHandle> {
        UnitHandle::from_u64(*self.pending.get(index)?)
    }
    fn group_starts_with(&self, target: GroupClass, _index: usize) -> bool {
        self.group_first != 0 && self.group_class == Some(target.class)
    }
    fn model_progress(
        &self,
        unit: UnitHandle,
        class: UnitClassHandle,
        upgrade: StatsHandle,
    ) -> Option<AnimationProgress> {
        (self.unit_state(unit).class == Some(class)
            && self.upgrade_slot == Some(upgrade)
            && self.upgrade.mMediaCount != 0)
            .then_some(AnimationProgress { unit: Some(unit), state: 0, frame: 0 })
    }
}
impl EventEdits for Fake {
    fn sound_handle(&self, _index: i32) -> Option<NonZeroUsize> {
        None
    }
    fn queue_sound(&mut self, _: NonZeroUsize) {
        panic!("missing sound")
    }
    fn advance_button(&mut self, change: &mut EventButton) -> ButtonStep {
        self.buttons.push((change.node, change.index));
        assert_eq!(change.player, PLAYER);
        ButtonStep::Complete(Some(ClassMedia {
            class: EventClass { handle: CLASS, unit_type: self.class.mUnitType },
            active: self.upgrade_slot,
        }))
    }
    fn set_tree_media(&mut self, _player: PlayerHandle, _media: i32) {}
    fn conversion_source(&self, _player: PlayerHandle, _source: ConversionSource) -> Option<(u32, bool)> {
        None
    }

    fn player_number(&self, _: PlayerHandle) -> u32 {
        self.player_number
    }
    fn class_data(
        &mut self,
        player: PlayerHandle,
        class: Option<UnitClassHandle>,
    ) -> (EeUnitsUnitClassFields, Option<crate::ids::StatsHandle>) {
        self.visited_classes.push(UnitClassHandle::opt_u64(class));
        let fields = *self.class;
        (fields, self.upgrade(player, fields.mUnitType as usize))
    }
    fn change_max_hp(
        &mut self,
        upgrade: Option<crate::ids::StatsHandle>,
        base: i32,
        values: &EeTechEffectValues,
    ) -> (u32, i32) {
        change_max_hp(upgrade.map(|_| self.upgrade.as_mut()), base, 1., values)
    }

    fn player_fields(&mut self, _player: PlayerHandle) -> Option<&mut EeUnitsPlayerFields> {
        self.player_edits += 1;
        Some(&mut self.player)
    }

    fn advance_conversion(&mut self, walk: &mut ConversionWalk) -> Option<(UnitHandle, EventUnit)> {
        if walk.start.take().is_some() {
            walk.class = Some(CLASS);
        }
        if let Some(unit) = walk.restore.take() {
            self.restored.push((unit.raw_u64(), self.unit_reads.borrow().len()));
        }
        walk.units.next().map(|u| (u, self.unit_state(u)))
    }
    fn convert_levels(&mut self, source: ClassTarget, to: u32) -> (Option<UnitClassHandle>, i32) {
        let destination = self.upgrade(source.player, to as usize);
        let origin = self.upgrade(source.player, source.unit_type as usize);
        self.copies.push((origin, destination));
        (Some(CLASS), self.class.mTechnology)
    }

    fn fields(&mut self, upgrade: Option<crate::ids::StatsHandle>) -> Option<&mut EeUnitsUnitClassUpgradeFields> {
        upgrade.map(|_| self.upgrade.as_mut())
    }
    fn class_upgrade(&mut self, target: ClassTarget) -> Option<crate::ids::StatsHandle> {
        if target.unit_type < 10 {
            self.upgrade(target.player, target.unit_type as usize)
        } else {
            None
        }
    }
    fn set_range(&mut self, _upgrade: Option<crate::ids::StatsHandle>, _value: f32) {}
    fn set_velocity(&mut self, _upgrade: Option<crate::ids::StatsHandle>, _value: f32) {}
    fn unit_types_in_set(&mut self, set: u32) -> Vec<u32> {
        self.paths.push(set);
        self.path_members.clone()
    }
    fn set_name(&mut self, upgrade: Option<crate::ids::StatsHandle>, id: f32) {
        self.names.push((upgrade, id));
    }
}

fn effect(kind: i32, attribute: i32) -> EeScenarioEvEffect {
    EeScenarioEvEffect { mKind: kind, mAttribute: attribute, mUnitClass: 3, mUnitSet: -1, ..Default::default() }
}

#[test]
fn the_effect_record_is_the_dbeffects_row() {
    assert_eq!(std::mem::size_of::<EeScenarioEvEffect>(), 88);
    assert_eq!(std::mem::offset_of!(EeScenarioEvEffect, mRunOnLoad), 0x44);
    let mut raw = [0u8; 88];
    raw[8..12].copy_from_slice(&1.5f32.to_le_bytes());
    raw[20..24].copy_from_slice(&42i32.to_le_bytes());
    raw[32..36].copy_from_slice(&2i32.to_le_bytes());
    raw[68] = 1;
    raw[70..72].copy_from_slice(&0x1234u16.to_le_bytes());
    raw[84..88].copy_from_slice(&(-7i32).to_le_bytes());
    let decoded = EeScenarioEvEffect::from_le_bytes(&raw);
    assert_eq!(decoded.mValue, 1.5);
    assert_eq!(decoded.mUnitClass, 42);
    assert_eq!(decoded.mKind, 2);
    assert_eq!(decoded.mRunOnLoad, 1);
    assert_eq!(decoded.mUnused4, 0x1234);
    assert_eq!(decoded.mUnused8, -7);
}

#[test]
fn the_upgrade_block_zeroes_the_media_counts() {
    let f = EeUnitsUnitClassUpgradeFields { mMediaCount: 5, mButtonLoadCount: 6, mAttack: 2.0, ..Default::default() };
    let b = upgrade_bytes(&f);
    let size = 228usize; // C ABI offset of mIsInitialized (30*f32 + 26*i32/u32 + 4*bool)
    assert_eq!(b.len(), size + 4);
    assert_eq!(u32::from_le_bytes(b[0..4].try_into().unwrap()) as usize, size);
    // mMediaCount and mButtonLoadCount sit at C ABI offsets 208 and 212 (after 30 f32 + 22 i32)
    let media = 4 + (30 + 22) * 4;
    assert!(b[media..media + 8].iter().all(|&x| x == 0));
    // mAttack is the 22nd f32 (index 21)
    let attack = 4 + 21 * 4;
    assert_eq!(&b[attack..attack + 4], &2.0f32.to_le_bytes());
    // Changing media counts does not change the serialized bytes
    assert_eq!(b, upgrade_bytes(&EeUnitsUnitClassUpgradeFields { mAttack: 2.0, ..Default::default() }));
}

#[test]
fn an_attack_effect_changes_the_upgrade_and_records_evat_then_evrn() {
    let sim_world = &mut crate::World::new();
    let mut h = Fake::new();
    h.effects = vec![effect(9, 0), EeScenarioEvEffect { mOffset: 3.0, ..effect(2, 1) }];
    h.events = vec![vec![1]];
    h.capture = true;
    assert_eq!(trigger(&mut h, 0, 4, 77, None, None, sim_world), 0);
    assert_eq!(h.upgrade.mAttack, 15.0); // the upgrade's 12 plus the offset
    let tags: Vec<u32> = h.records.iter().map(|r| r.tag).collect();
    assert_eq!(tags, vec![tag(b"EVAT"), tag(b"EVAT"), tag(b"EVRN")]);
    // the class record: 1, effect 1, type 7, the block before and after, the result 0 between them
    let class = &h.records[0].data;
    assert_eq!(&class[0..12], &[1, 0, 0, 0, 1, 0, 0, 0, 7, 0, 0, 0]);
    // the call record: 0, effect 1, attribute 1, the player index 4, the player block (id 2, bonus 0, fee 0, flag
    // 0), the class count, the result, the player block again
    let call = &h.records[1].data;
    let words: Vec<i32> = call.chunks(4).map(|c| i32::from_le_bytes(c.try_into().unwrap())).collect();
    assert_eq!(words, vec![0, 1, 1, 4, 2, 0, 0, 0, 1, 0, 2, 0, 0, 0]);
    let run: Vec<i32> = h.records[2].data.chunks(4).map(|c| i32::from_le_bytes(c.try_into().unwrap())).collect();
    assert_eq!(run, vec![1, 2, 1, 4, 77, -1, 0, 0]);
}

#[test]
fn a_missing_upgrade_records_both_empty_blocks_without_mutating_stats() {
    let sim_world = &mut crate::World::new();
    let mut h = Fake::new();
    h.upgrade_slot = None;
    h.effects = vec![EeScenarioEvEffect { mOffset: 3.0, ..effect(2, 1) }];
    h.events = vec![vec![0]];
    h.capture = true;
    assert_eq!(trigger(&mut h, 0, 4, 77, None, None, sim_world), 0);
    assert_eq!(h.upgrade.mAttack, 12.0);
    let tags: Vec<_> = h.records.iter().map(|r| r.tag).collect();
    assert_eq!(tags, [tag(b"EVAT"), tag(b"EVAT"), tag(b"EVRN")]);
    // Class, effect, unit type, empty before, status, empty after.
    let expected: Vec<_> = [1i32, 0, 7, 0, 0, 0].into_iter().flat_map(i32::to_le_bytes).collect();
    assert_eq!(h.records[0].data, expected);
}

#[test]
fn tribute_fee_capture_contains_both_sides_of_one_player_edit() {
    let sim_world = &mut crate::World::new();
    let mut h = Fake::new();
    h.capture = true;
    h.player.mPopulationLimitBonus = 7;
    h.player.mTributeFee = 0.5;
    h.player.mBB44 = true;
    h.effects = vec![EeScenarioEvEffect { mFactor: 0.25, ..effect(2, 38) }];
    h.events = vec![vec![0]];
    assert_eq!(trigger(&mut h, 0, 1, 0, Some(PLAYER), None, sim_world), 0);
    assert_eq!(h.player_edits, 1);
    assert_eq!(h.records[0].tag, tag(b"EVAT"));
    let words = [0, 0, 38, 2, 2, 7, 0.5f32.to_bits(), 1, 0, 0, 2, 7, 0.25f32.to_bits(), 1];
    let expected: Vec<_> = words.into_iter().flat_map(u32::to_le_bytes).collect();
    assert_eq!(h.records[0].data, expected);
    assert_eq!(h.records[1].tag, tag(b"EVRN"));
}

#[test]
fn without_capture_no_record_and_the_player_attributes_apply_once() {
    let sim_world = &mut crate::World::new();
    let mut h = Fake::new();
    h.effects = vec![EeScenarioEvEffect { mFactor: 0.25, ..effect(2, 38) }];
    h.events = vec![vec![0]];
    trigger(&mut h, 0, 1, 0, Some(PLAYER), None, sim_world);
    assert_eq!(h.player.mTributeFee, 0.25);
    assert!(h.records.is_empty());
    assert!(h.upgrades.is_empty());
}

#[test]
fn a_bad_event_or_effect_runs_nothing() {
    let sim_world = &mut crate::World::new();
    let mut h = Fake::new();
    h.events = vec![vec![5]];
    assert_eq!(trigger(&mut h, -1, 0, 0, None, None, sim_world), 0);
    assert_eq!(trigger(&mut h, 3, 0, 0, None, None, sim_world), 0);
    assert_eq!(trigger(&mut h, 0, 0, 0, None, None, sim_world), 9); // effect 5 is not in the table
}

#[test]
fn reentrant_research_uses_the_replacement_tree_for_the_next_event_slot() {
    use crate::scenario::world_views::TestOwner;
    use crate::tech::nodes::TreeRecords;

    let owner = TestOwner::new();
    let slot = crate::ids::PlayerId::new(1).unwrap();
    let install = |world: &mut crate::World| {
        let store = world.tech_mut();
        let tree = store.new_tree();
        let epoch = store.new_node(true);
        let data = store.new_data();
        store.data_mut(data).unwrap().fields.mID = 0;
        store.fields_mut(epoch).mData = Some(data);
        store.fields_mut(epoch).mTree = Some(tree);
        store.tree_fields_mut(tree).epochs_mut().push(epoch);
        world.player_mut(slot).unwrap().objects.mTechnologies = Some(tree);
        (tree, epoch)
    };
    let (player, first) = owner.update(|world| {
        world.set_player(slot, Box::new(crate::world::Player::new()));
        EvTable::from_records(
            vec![EeScenarioEvent { effects: vec![0, 0], mNumEffects: 2, mID: 0 }],
            vec![effect(10, 0)],
        )
        .install_in(world.tech_mut());
        (world.player_key(slot), install(world))
    });
    let key = EventKey { event: 0, id: 0 };
    let mut actor = EventActor { player, player_index: 1, unit: None, unit_number: -1 };
    let mut read = |index| {
        let (count, step) =
            owner.update(|sim_world| owner.scene().edit(|edit| edit.event().slot(&mut actor, key, index), sim_world));
        assert_eq!(count, 2);
        let EventAction::Research(target) = step.unwrap().action else { panic!("expected research") };
        let mut walk = target.tree.walk_in(&owner);
        assert_eq!(owner.update(|sim_world| walk.node(0, sim_world)), Some(target.technology));
        (walk.tree().0, target.technology)
    };
    assert_eq!(read(0), first);
    let second = owner.update(|world| {
        world.tech_mut().remove_tree(first.0);
        world.tech_mut().remove_node(first.1);
        install(world)
    });
    assert_ne!(first, second);
    assert_eq!(read(1), second);
}

#[test]
fn only_a_standalone_tree_linked_in_both_directions_can_supply_an_event_actor_by_slot() {
    let mut world = crate::World::new();
    let tree = world.tech_mut().new_tree();
    world.tech_mut().tree_fields_mut(tree).mPlayerIndex = 1;
    let mut player = Box::new(crate::world::Player::new());
    player.rts.mPlayerID = 1;
    player.objects.mTechnologies = Some(tree);
    let slot = crate::ids::PlayerId::new(1).unwrap();
    world.set_player(slot, player);
    let actor = |w: &crate::World| EventActor::from_tree(w, tree, None).player;
    assert_eq!(actor(&world), None);
    world.set_standalone_rate(16, 1.);
    assert_eq!(actor(&world), world.player_key(slot));
    world.player_mut(slot).unwrap().objects.mTechnologies = None;
    assert_eq!(actor(&world), None);
    world.player_mut(slot).unwrap().objects.mTechnologies = Some(tree);
    let header = crate::world::view_tests::FakeWorld::default();
    crate::world::game_hooks::GameSession::publish(
        &mut world,
        crate::world::WorldView::fixture(&header).fixture_records(),
    );
    assert_eq!(actor(&world), None);
}

#[test]
fn tree_events_resolve_staged_players_and_reject_stale_units() {
    let mut world = crate::World::new();
    let tree = world.tech_mut().new_tree();
    world.tech_mut().tree_fields_mut(tree).mPlayerIndex = 5;
    let actor = EventActor::from_tree(&world, tree, None);
    assert_eq!((actor.player_index, actor.player, actor.unit), (5, None, None));
    let mut player = Box::new(crate::world::Player::new());
    player.rts.mPlayerID = 2;
    let player = world.register_unplaced_player(player);
    world.tech_mut().tree_fields_mut(tree).mPlayer =
        crate::units::player_objects::HumanPlayerHandle::from_raw(player.raw());
    let (id, handle) = world.units_mut().insert(Box::new(crate::world::unit::Unit::new(false)), false);
    let pending = PendingEvent::prepare(&mut world, tree, 12, 17, Some(id));
    assert_eq!((pending.key.event, pending.key.id), (12, 17));
    assert_eq!(
        (pending.actor.player_index, pending.actor.player, pending.actor.unit),
        (2, Some(player), UnitHandle::from_u64(handle))
    );
    assert_eq!(pending.first.0, 0);
    assert!(pending.first.1.is_none());
    let session = Arc::downgrade(&world.shared);
    assert!(Arc::ptr_eq(&pending.recording, &world.shared.recording));
    assert!(pending.publication.header().is_none());
    world.units_mut().remove(id);
    world.units_mut().insert(Box::new(crate::world::unit::Unit::new(false)), false);
    assert_eq!(PendingEvent::prepare(&mut world, tree, 12, 17, Some(id)).actor.unit, None);
    drop(world);
    assert!(session.upgrade().is_none());
}

#[test]
fn standalone_conversion_targets_only_the_attached_seat_and_respects_retained_publications() {
    use crate::world::{Player, UnitClass, UnitClassUpgrade};
    let mut world = crate::World::new();
    world.set_standalone_rate(16, 1.);
    let slot = crate::ids::PlayerId::new(1).unwrap();
    let tree = world.tech_mut().new_tree();
    world.tech_mut().tree_fields_mut(tree).mPlayerIndex = 1;
    let id = crate::ids::ClassId::new(0);
    let mut class = UnitClass::new();
    class.fields.mTechnology = 203;
    let class_handle = world.unit_classes_mut().insert(id, class);
    let upgrade = world.register_upgrade(UnitClassUpgrade::new(Some(id)));
    let mut player = Box::new(Player::new());
    player.rts.mPlayerID = 1;
    player.objects.mTechnologies = Some(tree);
    player.objects.upgrades = vec![upgrade, upgrade];
    world.set_player(slot, player);
    let actor = EventActor::from_tree(&world, tree, None);
    let change = EeScenarioEvEffect { mUnitClass: 0, mNewUnitClass: 1, ..effect(19, 0) };
    let plan = |w: &mut crate::World, published| EventMutation::new(w).conversion(&change, &actor, published, 0);
    let target = plan(&mut world, None).unwrap();
    assert_eq!(target.player, world.player_key(slot));
    assert_eq!(target.queued, Some((Some(class_handle), 203)));
    let published = PlayerHandle::from_u64(world.register_unplaced_player(Box::new(Player::new())).raw_u64());
    assert_eq!(plan(&mut world, Some(published)).unwrap().player, published);
    assert_eq!(plan(&mut world, Some(None)).unwrap().player, None);
    let _old = world.set_player(slot, Box::new(Player::new()));
    assert!(plan(&mut world, None).is_none());
    assert_eq!(world.conversion_owner(1, None, None), None);
}

#[test]
fn conversion_uses_live_class_links_even_for_unplaced_players_and_stale_slots() {
    use crate::world::{Player, UnitClass, UnitClassUpgrade};
    let mut world = crate::World::new();
    let id = crate::ids::ClassId::new(0);
    let mut class = UnitClass::new();
    class.fields.mTechnology = 203;
    let class_handle = world.unit_classes_mut().insert(id, class);
    let handle = world.register_upgrade(UnitClassUpgrade::new(Some(id)));
    let mut player = Box::new(Player::new());
    player.objects.upgrades = vec![handle, handle];
    let player = world.register_unplaced_player(player);
    let source = ClassTarget { player, unit_type: 0 };
    assert_eq!(world.convert_levels(source, 1), (Some(class_handle), 203));
    assert_eq!(world.convert_levels(source, 2), (Some(class_handle), 0));
    assert_eq!(world.convert_levels(ClassTarget { player, unit_type: 2 }, 0), (None, 203));
    let _removed = world.remove_upgrade(handle);
    assert_eq!(world.convert_levels(source, 1), (None, 0));
}

#[test]
fn only_kind_three_research_resolves_the_original_unit_type() {
    let mut world = crate::World::new();
    let slot = crate::ids::PlayerId::new(1).unwrap();
    let mut player = Box::new(crate::world::Player::new());
    let store = world.tech_mut();
    let tree = store.new_tree();
    let epoch = store.new_node(true);
    let data = store.new_data();
    store.data_mut(data).unwrap().fields.mID = 0;
    store.fields_mut(epoch).mData = Some(data);
    store.tree_fields_mut(tree).epochs_mut().push(epoch);
    player.objects.mTechnologies = Some(tree);
    world.set_player(slot, player);
    let handle = world.player_handle(slot);
    let mut class = crate::world::UnitClass::new();
    class.fields.mUnitType = 42;
    let class_id = crate::ids::ClassId::new(2);
    world.unit_classes_mut().insert(class_id, class);
    let mut unit = Box::new(crate::world::unit::Unit::new(false));
    unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_UNIT;
    unit.unit.mUnitClass = Some(class_id);
    let (_, unit) = world.units_mut().insert(unit, false);
    let source = || ConversionSource { technology: 0, unit: UnitHandle::from_u64(unit), set: 0 };
    world.tech_mut().data_mut(data).unwrap().fields.mKind = 2;
    assert_eq!(source().read(&world, PlayerHandle::from_u64(handle)), None);
    world.tech_mut().data_mut(data).unwrap().fields.mKind = 3;
    assert_eq!(source().read(&world, PlayerHandle::from_u64(handle)), Some((42, false)));
}

#[test]
fn single_conversions_delay_research_and_mass_conversions_move_queued_improvements() {
    use crate::world::{Player, UnitClass};
    let mut world = crate::World::new();
    let mut class = UnitClass::new();
    class.fields.mTechnology = 0;
    let handle = world.unit_classes_mut().insert(crate::ids::ClassId::new(2), class);
    let store = world.tech_mut();
    let tree = store.new_tree();
    let epoch = store.new_node(true);
    let data = store.new_data();
    store.data_mut(data).unwrap().fields.mID = 0;
    store.fields_mut(epoch).mData = Some(data);
    store.fields_mut(epoch).mResearchDelay = i32::MAX;
    store.tree_fields_mut(tree).mEpochs = Some(Box::new(vec![epoch]));
    let mut p = Box::new(Player::new());
    p.objects.mTechnologies = Some(tree);
    *p.fields.mQueued.entry(1) = (4.0, vec![7, 8]);
    let player = world.register_unplaced_player(p);
    let single = effects::conversion(true, true, true, 0);
    assert_eq!(prepare_conversion(&mut world, (Some(player), 1), 2, single), Some(handle));
    assert_eq!(world.tech().fields(epoch).mResearchDelay, i32::MIN);
    assert_eq!(world.player_by_handle(player).unwrap().fields.mQueued.first_improvement(1), 7);
    let mass = effects::conversion(false, false, true, 0);
    assert_eq!(prepare_conversion(&mut world, (Some(player), 1), 2, mass), Some(handle));
    assert_eq!(world.tech().fields(epoch).mResearchDelay, i32::MIN);
    assert_eq!(prepare_conversion(&mut world, (Some(player), 2), 3, mass), None);
    let queue = &world.player_by_handle(player).unwrap().fields.mQueued;
    assert_eq!(queue.map.len(), 1);
    assert_eq!(queue.map[&3], (4.0, vec![7, 8]));
}

#[test]
fn roster_resolves_the_snapshot_and_first_record_under_the_same_world_guard() {
    let sim_world = &mut crate::World::new();
    use crate::scenario::world_views::{read_world, write_world};
    let f = crate::world::view_tests::fixture(sim_world);
    let player = PlayerHandle::from_raw(f.player_addr).unwrap();
    let mut snapshot = RosterWalk::Snapshot { player: Some(player), handles: None };
    let mut linked = RosterWalk::Linked { player, previous: None };
    read_world(|world| {
        assert_eq!(snapshot.next(world).unwrap().handle, UnitHandle::from_u64(f.tree_addr as u64).unwrap());
        assert_eq!(linked.next(world).unwrap().handle, UnitHandle::from_u64(f.tree_addr as u64).unwrap());
    });
    write_world(|world| {
        world.units_mut().get_mut(f.tree_id).unwrap().rts.mNext = None;
        world.units_mut().get_mut(f.soldier_id).unwrap().unit.mHitPoints = 43;
    });
    read_world(|world| {
        assert!(linked.next(world).is_none());
        let unit = snapshot.next(world).unwrap();
        assert_eq!((unit.handle, unit.state.view.hit_points), (UnitHandle::from_raw(f.soldier_addr).unwrap(), 43));
    });
}

#[test]
fn event_targets_sample_current_units_between_capture_steps() {
    let owner = crate::scenario::world_views::TestOwner::new();
    let (id, handle) = owner.update(|world| {
        let mut u = Box::new(crate::world::Unit::new(false));
        u.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_UNIT;
        u.unit.mHitPoints = 18;
        world.units_mut().insert(u, false)
    });
    let sample = || {
        owner.update(|sim_world| {
            owner
                .scene()
                .records(|r| r.event_targets().state(UnitHandle::from_u64(handle).unwrap()).view.hit_points, sim_world)
        })
    };
    assert_eq!(sample(), 18);
    owner.update(|world| world.units_mut().get_mut(id).unwrap().unit.mHitPoints = 9);
    assert_eq!(sample(), 9);
    owner.update(|world| {
        world.units_mut().remove(id).unwrap();
    });
    assert_eq!(sample(), 0);
}

#[test]
fn model_progress_comes_from_the_same_class_and_loaded_upgrade() {
    let mut world = crate::World::new();
    let class_id = crate::ids::ClassId::new(3);
    let class = world.unit_classes_mut().insert(class_id, crate::world::UnitClass::new());
    let mut upgrade = crate::world::UnitClassUpgrade::new(Some(class_id));
    upgrade.fields.mMediaCount = 1;
    let upgrade = crate::ids::StatsHandle::from_u64(world.register_upgrade(upgrade)).unwrap();
    let mut u = Box::new(crate::world::Unit::new(true));
    u.unit.mUnitClass = Some(class_id);
    u.complex.mAnimation = 4;
    u.physical_model.frame = 35;
    let (key, unit) = world.units_mut().insert(u, true);
    assert!(world
        .model_progress(UnitHandle::from_u64(unit).unwrap(), UnitClassHandle::fixture(0x7777), upgrade)
        .is_none());
    let first = world.model_progress(UnitHandle::from_u64(unit).unwrap(), class, upgrade).unwrap();
    world.units_mut().get_mut(key).unwrap().physical_model.frame = 36;
    assert_eq!((first.unit, first.state, first.frame), (crate::ids::UnitHandle::from_u64(unit), 4, 35));
    assert_eq!(world.model_progress(UnitHandle::from_u64(unit).unwrap(), class, upgrade).unwrap().frame, 36);
    world.upgrade_mut(upgrade.raw_u64()).unwrap().fields.mMediaCount = 0;
    assert!(world.model_progress(UnitHandle::from_u64(unit).unwrap(), class, upgrade).is_none());
}

#[test]
fn model_walk_refreshes_live_links_and_media_after_each_swap() {
    let mut records = Fake::new();
    records.group_class = Some(CLASS);
    records.upgrade.mMediaCount = 1;
    records.units.insert(10, (10, false, 20));
    records.units.insert(20, (10, true, 30));
    records.units.insert(30, (10, true, 0));
    records.units.insert(40, (10, true, 30));
    let mut walk = RosterWalk::Linked { player: PLAYER, previous: None };
    let upgrade = UPGRADE.unwrap();
    assert_eq!(walk.next_model(&records, CLASS, upgrade).map(|p| p.unit), Some(crate::ids::UnitHandle::from_raw(21)));
    records.units.get_mut(&20).unwrap().2 = 40;
    assert_eq!(walk.next_model(&records, CLASS, upgrade).map(|p| p.unit), Some(crate::ids::UnitHandle::from_raw(41)));
    records.upgrade.mMediaCount = 0;
    assert_eq!(walk.next_model(&records, CLASS, upgrade), None);
}

#[test]
fn sight_keeps_its_order_but_pending_rechecks_each_slot_and_both_read_live_state() {
    let mut records = Fake::new();
    records.units.insert(10, (10, true, 20));
    records.units.insert(20, (15, true, 0));
    records.units.insert(30, (17, true, 0));
    records.pending = vec![10, 20];
    let mut snapshot = RosterWalk::Snapshot { player: Some(PLAYER), handles: None };
    let mut pending = RosterWalk::Pending { player: PLAYER, index: 0 };
    assert_eq!(snapshot.next(&records).unwrap().handle, UnitHandle::fixture(10));
    assert_eq!(pending.next(&records).unwrap().handle, UnitHandle::fixture(10));
    records.units.get_mut(&10).unwrap().2 = 30;
    records.units.get_mut(&20).unwrap().0 = 23;
    records.pending[1] = 30;
    let unit = snapshot.next(&records).unwrap();
    assert_eq!((unit.handle, unit.state.view.hit_points), (UnitHandle::fixture(20), 23));
    assert_eq!(pending.next(&records).unwrap().handle, UnitHandle::fixture(30));
    assert!(pending.next(&records).is_none());
    assert!(snapshot.next(&records).is_none());
}

#[test]
fn sparse_rescale_emits_misses_only_when_capturing() {
    let sim_world = &mut crate::World::new();
    for capture in [false, true] {
        let mut records = Fake::new();
        records.capture = capture;
        records.units.insert(10, (0, true, 20));
        records.units.insert(20, (40, true, 30));
        records.units.insert(30, (0, true, 0));
        let change = Rescale { flight: false, unit_type: 7, old: 100, new: 200 };
        Ev { h: &mut records }.rescale_units(PLAYER, change, capture, 1, sim_world);
        assert_eq!(records.hp, [(20, 80)]);
        if capture {
            assert_eq!(records.steps, [(10, false, 0), (20, true, 80), (30, false, 0)]);
            assert_eq!(records.rescales, [(0, 20, 40)]);
        } else {
            assert!(records.steps.is_empty());
            assert!(records.rescales.is_empty());
        }
    }
}

#[test]
fn max_hit_points_rescale_the_units_then_the_pending_ones() {
    let sim_world = &mut crate::World::new();
    let mut h = Fake::new();
    h.effects = vec![EeScenarioEvEffect { mOffset: 100.0, ..effect(2, 6) }];
    h.events = vec![vec![0]];
    h.pending.push(0x20);
    h.units.insert(0x20, (25, true, 0));
    h.units.insert(0x10, (50, true, 0));
    h.capture = true;
    trigger(&mut h, 0, 1, 0, Some(PLAYER), None, sim_world);
    assert_eq!(h.upgrade.mMaxHitPoints, 200);
    assert_eq!(h.hp, [(0x10, 100), (0x20, 50)]);
    assert_eq!(h.rescales, [(0, 0x10, 50), (0, 0x20, 25)]);
    assert_eq!(h.walks.iter().map(|w| w[0]).collect::<Vec<_>>(), vec![2, 3]);
    assert_eq!(h.walks[0][3..], [100, 200]);
}

#[test]
fn line_of_sight_turns_sight_off_changes_it_and_on_again() {
    let sim_world = &mut crate::World::new();
    let mut h = Fake::new();
    h.effects = vec![EeScenarioEvEffect { mValue: 9.0, ..effect(2, 4) }];
    h.events = vec![vec![0]];
    h.units.insert(0x10, (50, false, 0));
    trigger(&mut h, 0, 1, 0, Some(PLAYER), None, sim_world);
    assert_eq!(h.sight, [(0x10, false), (0x10, true)]);
    assert_eq!(h.upgrade.mLineOfSight, 9.0);
}

#[test]
fn event_edits_use_the_owned_class_and_projectile_and_preserve_the_last_name() {
    use crate::world::{UnitClass, UnitClassUpgrade};
    let mut world = crate::World::new();
    let own = crate::ids::ClassId::new(0);
    let projectile = crate::ids::ClassId::new(1);
    let mut class = UnitClass::new();
    class.fields.mMaxVelocity = 4.;
    class.fields.mAcceleration = 6.;
    class.links.mProjectileClass = Some(projectile);
    world.unit_classes_mut().insert(own, class);
    let mut shot = UnitClass::new();
    shot.fields.mAcceleration = 2.;
    world.unit_classes_mut().insert(projectile, shot);
    let handle = world.register_upgrade(UnitClassUpgrade::new(Some(own)));
    let slot = crate::ids::StatsHandle::from_u64(handle);
    world.set_velocity(slot, 2.);
    world.set_range(slot, 8.);
    let fields = world.fields(slot).unwrap();
    assert_eq!(fields.mAcceleration, 3.);
    assert_eq!(fields.mRange, 8.);
    assert!((fields.mLaunchSpeed - 4.).abs() < 0.0001);
    world.scenario_ev_text = b"Remembered\0".to_vec();
    let missing = (0..=u16::MAX).find(|&id| ee_base::util::strings::resource_string(id).is_none()).unwrap();
    world.set_name(slot, f32::from(missing));
    assert_eq!(world.upgrade(handle).unwrap().name().bytes(), b"Remembered");
    world.remove_upgrade(handle);
    world.set_range(slot, 12.);
    assert!(world.fields(slot).is_none());
}

#[test]
fn terrain_changes_the_mask_and_walks_the_set() {
    let sim_world = &mut crate::World::new();
    let mut h = Fake::new();
    h.effects = vec![EeScenarioEvEffect { mValue: 1.0, mTerrainType: 3, mUnitSet: 4, ..effect(2, 42) }];
    h.events = vec![vec![0]];
    trigger(&mut h, 0, 1, 0, Some(PLAYER), None, sim_world);
    assert_eq!(h.upgrade.mTerrainMask as u32, effects::terrain_mask(0, 3, true));
    assert_eq!(h.paths, [4]);
    // Visit every member in order, skipping missing upgrades without stopping.
    h.path_members = vec![2, 12, 1];
    h.upgrades.clear();
    h.effects[0].mValue = 2.0;
    trigger(&mut h, 0, 1, 0, Some(PLAYER), None, sim_world);
    assert_eq!(h.paths, [4, 4]);
    assert_eq!(h.upgrades, [(PLAYER, 7), (PLAYER, 2), (PLAYER, 1)]);
    // A nonzero value enables the class, but set members require exactly 1.0.
    assert_eq!(h.upgrade.mTerrainMask, 0);
}

#[test]
fn the_button_refreshes_the_local_players_groups_of_the_class() {
    let sim_world = &mut crate::World::new();
    let mut h = Fake::new();
    h.effects = vec![EeScenarioEvEffect { mButton: 4, mTechnology: 9, ..effect(1, 0) }];
    h.events = vec![vec![0]];
    let node = TechNodeId::from_parts(0x50, 0x8000_0001);
    h.node = Some(node);
    h.button = 0x60;
    h.group_first = 0x10;
    h.group_class = Some(CLASS);
    assert_eq!(trigger(&mut h, 0, 1, 0, Some(PLAYER), None, sim_world), 0);
    assert_eq!(h.buttons, [(node, 4)]);
    assert_eq!(h.media.len(), 1);
    assert_eq!(Some(h.media[0].0), UPGRADE);
    assert_eq!((h.media[0].1, h.media[0].2), (MediaSlot::Button, 0x60));
    assert_eq!(h.groups, (1..=20).collect::<Vec<_>>());
    h.button = 0;
    assert_eq!(trigger(&mut h, 0, 1, 0, Some(PLAYER), None, sim_world), 9);
    h.node = None;
    h.button = 0x60;
    assert_eq!(trigger(&mut h, 0, 1, 0, Some(PLAYER), None, sim_world), 9);
    assert_eq!(h.buttons.len(), 1);
    assert_eq!(h.media.len(), 1);
    assert_eq!(h.groups.len(), 20);
}

#[test]
fn a_conversion_of_every_unit_copies_the_levels_and_replaces_them() {
    let sim_world = &mut crate::World::new();
    let mut h = Fake::new();
    h.effects = vec![EeScenarioEvEffect { mNewUnitClass: 5, ..effect(19, 0) }];
    h.events = vec![vec![0]];
    h.enabled = true;
    h.replacement = 0x99;
    h.units.insert(0x10, (50, true, 0));
    h.capture = true;
    h.of_type = vec![0x10];
    assert_eq!(trigger(&mut h, 0, 1, 0, None, None, sim_world), 0);
    assert_eq!(*h.unit_reads.borrow(), [0x10]);
    assert_eq!(h.steps, [(0x10, true, 0)]);
    assert_eq!(h.copies, [(UPGRADE, UPGRADE)]);
    assert_eq!(h.queued, [(PLAYER, CLASS.raw_u64(), 55)]);
    assert_eq!(h.replaced, [(UnitHandle::from_u64(0x10), 1, CLASS.raw_u64())]);
    assert_eq!(h.walks, vec![[7, 0, 3, 0, 5]]);
    h.of_type.clear();
    h.walks.clear();
    assert_eq!(trigger(&mut h, 0, 1, 0, None, None, sim_world), 3);
    assert_eq!(h.walks, vec![[7, 0, 3, 4, 5]]);
}

#[test]
fn conversion_restores_the_last_replacement_before_the_next_read_and_at_the_end() {
    let sim_world = &mut crate::World::new();
    let mut h = Fake::new();
    h.effects = vec![EeScenarioEvEffect { mNewUnitClass: 5, ..effect(19, 0) }];
    h.events = vec![vec![0]];
    h.enabled = true;
    h.capture = true;
    h.replacement = 0x99;
    h.carried = Some(0x12);
    h.of_type = vec![0x10, 0x11, 0x12, 0x13];
    for id in [0x10, 0x12, 0x13] {
        h.units.insert(id, (50, true, 0));
    }
    assert_eq!(trigger(&mut h, 0, 1, 0x413, None, None, sim_world), 0);
    assert_eq!(*h.unit_reads.borrow(), h.of_type);
    assert_eq!(
        h.replaced,
        [(UnitHandle::from_u64(0x10), 1, CLASS.raw_u64()), (UnitHandle::from_u64(0x13), 1, CLASS.raw_u64())]
    );
    // A dead unit skips the write. A carried unit keeps the previous replacement.
    assert_eq!(h.restored, [(0x99, 1), (0x99, 3), (0x99, 4)]);
    assert_eq!(h.steps, [(0x10, true, 0), (0x11, false, 0), (0x12, false, 1), (0x13, true, 1)]);
    assert_eq!(h.walks, [[7, 0, 3, 8, 5]]);
}

#[derive(Default)]
struct File {
    opened: bool,
    length: Option<u32>,
    numbers: std::collections::VecDeque<(u32, i32)>,
    blocks: std::collections::VecDeque<(Vec<u8>, i32)>,
}

impl EventFile for File {
    fn open_read(&mut self) {
        assert!(!self.opened);
        self.opened = true;
    }
    fn length_or(&self, fallback: u32) -> u32 {
        assert!(self.opened);
        self.length.unwrap_or(fallback)
    }
    fn number(&mut self) -> ee_base::fs::Result<u32> {
        let (value, status) = self.numbers.pop_front().unwrap();
        ee_base::fs::Error::check(status).map(|()| value)
    }
    fn block(&mut self, out: &mut [u8]) -> ee_base::fs::Result<()> {
        let (data, status) = self.blocks.pop_front().unwrap();
        out.copy_from_slice(&data);
        ee_base::fs::Error::check(status)
    }
}

#[test]
fn event_databases_keep_length_fallback_empty_rows_and_last_read_status() {
    let mut effects = File { length: Some(216), blocks: [(vec![0; 176], 9)].into(), ..Default::default() };
    let mut events = File {
        numbers: [(7, 0), (0, 4), (8, 0), (0, 5)].into(),
        blocks: [(vec![0; 100], 1), (vec![0; 100], 2)].into(),
        ..Default::default()
    };
    let (table, status) = EvTable::load(&mut events, &mut effects);
    assert_eq!(status, Err(ee_base::fs::Error::AlreadyOpen));
    assert_eq!(table.effects.len(), 2);
    assert_eq!(table.events.len(), 2);
    let ev = table.event_by_id(1).unwrap();
    assert_eq!((ev.mID, ev.mNumEffects), (8, 0));
    assert!(ev.effects.is_empty());
    assert!(table.event_by_id(-1).is_none() && table.event_by_id(2).is_none());
}

#[test]
fn event_block_reads_keep_the_file_status_and_little_endian_record_order() {
    let mut data = vec![0; 176];
    data[96..100].copy_from_slice(&1.25_f32.to_le_bytes());
    let mut effects = File { length: Some(176), blocks: [(data, 8)].into(), ..Default::default() };
    let mut events = File {
        length: Some(116),
        numbers: [(7, 0), (2, 0)].into(),
        blocks: [(vec![0; 100], 0), (vec![1, 0, 0, 0, 255, 255, 255, 255], 7)].into(),
        ..Default::default()
    };
    let (table, status) = EvTable::load(&mut events, &mut effects);
    assert_eq!(status, Err(ee_base::fs::Error::NoMoreFiles));
    let row = table.event_by_id(0).unwrap();
    assert_eq!((row.mID, row.mNumEffects), (7, 2));
    assert_eq!(row.effects, [1, -1]);
    assert_eq!(table.effect_by_index(0).unwrap().mValue, 0.);
    assert_eq!(table.effect_by_index(1).unwrap().mValue, 1.25);
    assert!(table.effect_by_index(2).is_none());
    let (count, first) = table.event_step(0, Some(0), None);
    let _paused = table.suppress();
    let second = table.event_step(0, Some(1), None).1.unwrap();
    assert_eq!(count, 2);
    assert!(first.unwrap().enabled);
    assert_eq!(first.unwrap().effect.unwrap().mValue, 1.25);
    assert!(!second.enabled);
    assert_eq!(second.key, u32::MAX);
    assert!(second.effect.is_none());
    assert!(table.event_step(0, Some(2), None).1.is_none());
    // The tech walk's fallback only applies to an absent slot, never an invalid key.
    assert!(table.event_step(0, Some(1), Some(1)).1.unwrap().effect.is_none());
    assert_eq!(table.event_step(0, Some(2), Some(1)).1.unwrap().effect.unwrap().mValue, 1.25);
    assert_eq!(table.event_step(0, None, None).0, 2);
}

#[test]
fn attribute_uses_the_set_snapshot_in_order_and_skips_empty_sets() {
    let sim_world = &mut crate::World::new();
    let mut h = Fake::new();
    h.effects = vec![EeScenarioEvEffect { mOffset: 3.0, mUnitClass: -1, mUnitSet: 4, ..effect(2, 1) }];
    h.events = vec![vec![0]];
    assert_eq!(trigger(&mut h, 0, 1, 0, Some(PLAYER), None, sim_world), 0);
    assert!(h.visited_classes.is_empty());
    assert_eq!(h.upgrade.mAttack, 12.0);
    h.class_sets.insert(4, vec![UnitClassHandle::from_u64(CLASS.raw_u64() + 2), Some(CLASS)]);
    assert_eq!(trigger(&mut h, 0, 1, 0, Some(PLAYER), None, sim_world), 0);
    assert_eq!(h.visited_classes, [CLASS.raw_u64() + 2, CLASS.raw_u64()]);
    assert_eq!(h.upgrade.mAttack, 18.0);
}

#[test]
fn event_dispatch_resolves_the_next_slot_after_callbacks_but_keeps_the_original_bound() {
    let sim_world = &mut crate::World::new();
    let mut h = Fake::new();
    h.capture = true;
    h.enabled = true;
    h.effects = vec![effect(7, 0)];
    h.events = vec![vec![0, 0]];
    h.next_event = Some(vec![0, -1, 0]);
    assert_eq!(trigger(&mut h, 0, 1, 0, Some(PLAYER), Some(UnitHandle::fixture(11)), sim_world), 9);
    assert_eq!(h.records.len(), 2);
    assert_eq!(&h.records[1].data[..4], &u32::MAX.to_le_bytes());
    // The same callback changed the bound player's ID. Each EVRN uses the ID for its own slot.
    assert_eq!(&h.records[0].data[12..16], &2i32.to_le_bytes());
    assert_eq!(&h.records[1].data[12..16], &6i32.to_le_bytes());
    assert_eq!(&h.records[0].data[20..24], &11i32.to_le_bytes());
    assert_eq!(&h.records[1].data[20..24], &37i32.to_le_bytes());
}

#[test]
fn absent_research_slot_releases_the_event_gate_on_early_return() {
    fn first_slot(world: &mut crate::World) -> Option<EventStep> {
        let _paused = world.tech().events.suppress();
        let slot = world.tech().events.event_step(0, Some(0), None).1?;
        assert!(!slot.enabled);
        Some(slot)
    }
    let mut world = crate::World::new();
    assert!(first_slot(&mut world).is_none());
    assert!(world.tech().events.enabled());
    world.tech_mut().events.events.push(EeScenarioEvent { mNumEffects: 1, effects: vec![0], ..Default::default() });
    assert!(first_slot(&mut world).is_some());
    assert!(world.tech().events.enabled());
}

#[test]
fn event_suppression_is_local_to_the_world() {
    let mut first = crate::World::new();
    let second = crate::World::new();
    assert!(first.tech().events.enabled());
    let paused = first.tech().events.suppress();
    assert!(!first.tech().events.enabled());
    assert!(second.tech().events.enabled());
    {
        let _inner = first.tech().events.suppress();
        assert!(!first.tech().events.enabled());
    }
    assert!(!first.tech().events.enabled());
    let mut replacement = EvTable::default();
    replacement.events.push(EeScenarioEvent { mID: 88, ..Default::default() });
    replacement.install_in(first.tech_mut());
    first.clear();
    assert_eq!(first.tech().events.event_by_id(0).unwrap().mID, 88);
    assert!(!first.tech().events.enabled());
    drop(paused);
    assert!(first.tech().events.enabled());
    assert!(second.tech().events.event_by_id(0).is_none());
}

#[test]
fn event_media_uses_the_class_type_slot_and_requires_a_player_tree() {
    use crate::world::{Player, UnitClass, UnitClassUpgrade};
    let mut world = crate::World::new();
    let id = crate::ids::ClassId::new(0);
    let mut class = UnitClass::new();
    class.fields.mUnitType = 2;
    let class_handle = world.unit_classes_mut().insert(id, class);
    let upgrade = world.register_upgrade(UnitClassUpgrade::new(Some(id)));
    let slot = crate::ids::PlayerId::new(1).unwrap();
    let mut player = Box::new(Player::new());
    player.objects.upgrades = vec![0, 0, upgrade];
    world.set_player(slot, player);
    let handle = world.player_key(slot).unwrap();
    let effect = EeScenarioEvEffect { mUnitClass: 0, mKind: 6, ..Default::default() };
    let target = || MediaTarget { effect: &effect, id: 1000 };
    assert!(target().read(&world, Some(handle)).is_none());
    let tree = world.tech_mut().new_tree();
    world.player_mut(slot).unwrap().objects.mTechnologies = Some(tree);
    world.install_data(Arc::new(ee_data::tables::SimulationData { media: vec![171], ..Default::default() }));
    let media = target().read(&world, Some(handle)).unwrap();
    world.install_data(Arc::new(ee_data::tables::SimulationData { media: vec![191], ..Default::default() }));
    assert_eq!(media.model.map(NonZeroUsize::get), Some(171));
    assert_eq!(target().read(&world, Some(handle)).unwrap().model.map(NonZeroUsize::get), Some(191));
    assert_eq!(media.target.class.handle, class_handle);
    assert_eq!(Some(media.upgrade), crate::ids::StatsHandle::from_u64(upgrade));
    assert!(media.target.active.is_none()); // Sparse class table, unit type 2 is outside its current range.
    world.unit_classes_mut().insert(crate::ids::ClassId::new(1), UnitClass::new());
    world.unit_classes_mut().insert(crate::ids::ClassId::new(2), UnitClass::new());
    assert_eq!(target().read(&world, Some(handle)).unwrap().target.active, crate::ids::StatsHandle::from_u64(upgrade));
    world.native_restore = true;
    let run = |world: &mut crate::World, kind, run_on_load| {
        let context = world.event_context(Some(handle), 1);
        assert!(context.loading);
        let row = EeScenarioEvEffect { mKind: kind, mRunOnLoad: run_on_load, ..effect };
        EventStep { key: 0, enabled: true, effect: Some(row) }.prepare(world, context, 1000).action
    };
    assert!(matches!(run(&mut world, 6, 1), EventAction::UnitModel(_, m) if m.upgrade.raw_u64() == upgrade));
    assert!(matches!(run(&mut world, 6, 0), EventAction::Return(9)));
    assert!(matches!(run(&mut world, 15, 1), EventAction::Return(9)));
    world.player_mut(slot).unwrap().objects.upgrades[2] = 0;
    assert!(target().read(&world, Some(handle)).is_none());
}

#[test]
fn class_edit_records_both_upgrade_snapshots_from_the_staged_player() {
    use crate::world::{Player, UnitClass, UnitClassUpgrade};
    let mut world = crate::World::new();
    let id = crate::ids::ClassId::new(0);
    let mut class = UnitClass::new();
    class.fields.mUnitType = 0;
    let handle = world.unit_classes_mut().insert(id, class);
    let stats = world.register_upgrade(UnitClassUpgrade::new(Some(id)));
    world.upgrade_mut(stats).unwrap().fields.mAttack = 12.;
    let before = upgrade_bytes(&world.upgrade(stats).unwrap().fields);
    let mut player = Box::new(Player::new());
    player.objects.upgrades = vec![stats];
    let player = world.register_unplaced_player(player);
    let effect = EeScenarioEvEffect { mUnitClass: 0, mOffset: 3., ..effect(2, 1) };
    assert_eq!(world.attribute_classes(PlayerHandle::fixture(1), &effect), [Some(handle)]);
    let mut record = Record::for_recording(tag(b"EVAT"), Default::default());
    let mut result = 0;
    let values = EeTechEffectValues { value: 0., offset: effect.mOffset, factor: 0. };
    let input = ClassTargetInput { class: Some(handle), player, effect: &effect, key: 42 };
    let follow = apply_class(&mut world, input, &values, &mut result, Some(&mut record));
    assert!(follow.is_none());
    let after = &world.upgrade(stats).unwrap().fields;
    assert_eq!(after.mAttack, 15.);
    assert_eq!(&record.data[12..12 + before.len()], before.as_slice());
    assert_eq!(&record.data[16 + before.len()..], upgrade_bytes(after).as_slice());
}

#[test]
fn event_buttons_keep_the_class_list_but_refresh_the_owner_and_node_after_media_callbacks() {
    use crate::units::player_objects::HumanPlayerHandle;
    use crate::world::unit_class_fields::ButtonHandle;
    use ee_data::db_tables::Button;
    use std::sync::Mutex;

    struct Asset(usize, Arc<Mutex<Vec<(usize, bool)>>>);
    impl Button for Asset {
        fn fields(&self) -> ee_data::tables::EeDataButtonFields {
            Default::default()
        }
        fn name(&self) -> &std::ffi::CStr {
            c"button"
        }
        fn count(&self) -> u32 {
            0
        }
        fn load_media(&self, load: bool) -> i32 {
            self.1.lock().unwrap().push((self.0, load));
            0
        }
    }

    let owner = crate::scenario::world_views::TestOwner::new();
    let log = Arc::new(Mutex::new(Vec::new()));
    let buttons: [Arc<dyn Button>; 3] = [10, 20, 30].map(|id| Arc::new(Asset(id, log.clone())) as Arc<dyn Button>);
    let (node, player, second, second_upgrade) = owner.update(|world| {
        world.install_data(Arc::new(ee_data::tables::SimulationData {
            buttons: buttons.iter().zip([10, 20, 30]).map(|(b, id)| Some((id, Arc::downgrade(b)))).collect(),
            ..Default::default()
        }));
        let mut install = |slot| {
            let id = crate::ids::ClassId::new(slot);
            let mut class = crate::world::UnitClass::new();
            class.fields.mUnitType = u32::from(slot);
            world.unit_classes_mut().insert(id, class);
            let mut stats = crate::world::UnitClassUpgrade::new(Some(id));
            stats.fields.mButtonLoadCount = 1;
            let stats = world.register_upgrade(stats);
            let mut p = Box::new(crate::world::Player::new());
            p.objects.mHumanPlayer = HumanPlayerHandle::from_raw(world.name_player(&mut p).raw());
            p.objects.upgrades = vec![0, 0];
            p.objects.upgrades[slot as usize] = stats;
            (world.register_unplaced_player(p), stats)
        };
        let (player, _) = install(0);
        let (second, second_upgrade) = install(1);
        let store = world.tech_mut();
        let tree = store.new_tree();
        store.tree_fields_mut(tree).mPlayer = HumanPlayerHandle::from_raw(player.raw());
        let node = store.new_node(false);
        let data = store.new_data();
        store.data_mut(data).unwrap().classes.classes = vec![u32::MAX, 0, 1];
        store.data_mut(data).unwrap().fields.mUnitClass = 0;
        let fields = store.fields_mut(node);
        fields.mTree = Some(tree);
        fields.mData = Some(data);
        fields.mButton = ButtonHandle::from_raw(10);
        (node, player, second, second_upgrade)
    });

    let mut event = EventButton { node, player, index: 1, classes: Default::default() };
    let ButtonStep::Swap(swap) = owner.update(|world| world.advance_button(&mut event)) else { panic!("first class") };
    swap.apply();
    assert_eq!(*log.lock().unwrap(), [(10, false)]);
    // The old button's callback replaces the object behind the already
    // selected handle. Only the replacement should receive the load.
    let replacement: Arc<dyn Button> = Arc::new(Asset(21, log.clone()));
    owner.update(|world| {
        let mut data = world.data().as_ref().clone();
        data.buttons[1] = Some((20, Arc::downgrade(&replacement)));
        world.install_data(Arc::new(data));
    });
    let ButtonStep::Swap(load) = owner.update(|world| world.advance_button(&mut event)) else { panic!("first load") };
    load.apply();
    owner.update(|world| {
        let store = world.tech_mut();
        let tree = store.fields(node).mTree.unwrap();
        assert_eq!(store.fields(node).mButton.raw(), 10);
        store.tree_fields_mut(tree).mPlayer = HumanPlayerHandle::from_raw(second.raw());
        store.fields_mut(node).mButton = ButtonHandle::from_raw(30);
        store.node_data_mut(node).unwrap().classes.classes.clear();
        world.player_by_handle_mut(player).unwrap().objects.upgrades[0] = second_upgrade;
    });
    let ButtonStep::Swap(swap) = owner.update(|world| world.advance_button(&mut event)) else { panic!("second class") };
    swap.apply();
    let ButtonStep::Swap(load) = owner.update(|world| world.advance_button(&mut event)) else { panic!("second load") };
    load.apply();
    let ButtonStep::Complete(Some(media)) = owner.update(|world| world.advance_button(&mut event)) else {
        panic!("finished button")
    };
    assert_eq!(media.active, crate::ids::StatsHandle::from_u64(second_upgrade));
    assert_eq!(owner.inspect(|w| w.tech().fields(node).mButton.raw()), 20);
    assert_eq!(*log.lock().unwrap(), [(10, false), (21, true), (30, false), (21, true)]);
}

#[test]
fn loading_refuses_a_tree_media_edit_before_the_background_refresh() {
    let mut world = crate::World::new();
    let tree = world.tech_mut().new_tree();
    world.tech_mut().tree_fields_mut(tree).mMediaID = 2;
    let mut player = Box::new(crate::world::Player::new());
    player.objects.mTechnologies = Some(tree);
    let handle = Some(world.name_player(&mut player));
    world.set_player(crate::ids::PlayerId::new(1).unwrap(), player);
    let step =
        EventStep { key: 0, enabled: true, effect: Some(EeScenarioEvEffect { mMediaIndex: 19, ..effect(12, 0) }) };
    let run =
        |world: &mut crate::World, loading| step.prepare(world, EventContext { player: handle, loading }, 0).action;
    assert!(matches!(run(&mut world, true), EventAction::Return(9)));
    assert_eq!(world.tech().tree_fields(tree).mMediaID, 2);
    assert!(matches!(run(&mut world, false), EventAction::RefreshBackground));
    assert_eq!(world.tech().tree_fields(tree).mMediaID, 19);
}

#[test]
fn event_sound_is_queued_once_with_the_selected_slots_catalog() {
    use crate::world::outputs::Output;
    use std::sync::Arc;
    let mut world = crate::World::new();
    let row = Arc::new(crate::units::audio::SoundRecord::new(Default::default()));
    world.shared.sounds.replace([(27, Arc::downgrade(&row), b"event.wav".as_slice())].into_iter());
    let step = EventStep { key: 0, effect: Some(effect(11, 0)), enabled: true };
    let run = |world: &mut crate::World, loading| step.prepare(world, EventContext { player: None, loading }, 0).action;
    world.native_restore = true;
    let context = world.event_context(None, 0);
    assert!(context.loading);
    assert!(matches!(step.prepare(&mut world, context, 0).action, EventAction::Return(9)));
    assert!(!world.has_outputs());
    world.native_restore = false;
    assert!(!world.event_context(None, 0).loading);
    assert!(matches!(run(&mut world, true), EventAction::Return(9)));
    assert!(matches!(run(&mut world, false), EventAction::Return(0)));
    world.shared.sounds.replace(std::iter::empty());
    assert!(matches!(run(&mut world, false), EventAction::Return(9)));
    let outputs = world.take_outputs().unwrap();
    assert!(matches!(&outputs[..], [Output::ScenarioSound(sound)] if sound.get() == 27));
}

fn compiled_event(id: u32, indices: &[i32]) -> Vec<u8> {
    let mut bytes = vec![0; 100];
    bytes.extend_from_slice(&id.to_le_bytes());
    bytes.extend_from_slice(&(indices.len() as u32).to_le_bytes());
    for index in indices {
        bytes.extend_from_slice(&index.to_le_bytes());
    }
    bytes
}

#[test]
fn compiled_events_keep_sparse_rows_repeated_effects_and_fresh_suppression_state() {
    let mut effects = [0; 176];
    effects[96..100].copy_from_slice(&(-3.25f32).to_le_bytes());
    effects[156] = 1;
    let rows = [compiled_event(0, &[]), compiled_event(27, &[1, 0, 1])].concat();
    let mut world = crate::World::new();
    let gate = world.tech().events.suppress();
    EvTable::from_compiled(&rows, &effects).unwrap().install_in(world.tech_mut());
    let table = &world.tech().events;
    assert!(!table.enabled());
    drop(gate);
    assert!(table.enabled());
    assert_eq!(table.event_by_id(0).unwrap().mNumEffects, 0);
    let event = table.event_by_id(1).unwrap();
    assert_eq!((event.mID, event.mNumEffects), (27, 3));
    assert_eq!(event.effects, [1, 0, 1]);
    assert!(table.event_by_id(27).is_none());
    let effect = table.effect_by_index(1).unwrap();
    assert_eq!((effect.mValue, effect.mRunOnLoad), (-3.25, 1));
}

#[test]
fn compiled_events_reject_partial_rows_unbounded_lists_and_out_of_table_indices() {
    let mut effects = [0; 88];
    let mut row = compiled_event(0, &[0]);
    for n in 0..row.len() {
        assert!(EvTable::from_compiled(&row[..n], &effects).is_err());
    }
    for n in 0..effects.len() {
        assert!(EvTable::from_compiled(&row, &effects[..n]).is_err());
    }
    for bad in [-1, 1, i32::MAX] {
        assert!(EvTable::from_compiled(&compiled_event(1, &[0, bad]), &effects).is_err());
    }
    effects[68] = 2;
    assert!(EvTable::from_compiled(&row, &effects).is_err());
    effects[68] = 0;
    effects[8..12].copy_from_slice(&f32::NAN.to_le_bytes());
    assert!(EvTable::from_compiled(&row, &effects).is_err());
    effects[8..12].fill(0);
    row[104..108].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(EvTable::from_compiled(&row, &effects).is_err());
}
