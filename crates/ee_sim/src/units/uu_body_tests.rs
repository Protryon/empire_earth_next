use super::*;
use crate::ids::{GoalId, PlayerHandle, UnitClassHandle, UnitHandle};
use std::collections::BTreeMap;

#[derive(Debug, PartialEq)]
enum Event {
    Media(u64, i32, MediaRequest),
    Create,
    Remove(u64, Removal),
    Place(u64),
}
#[derive(Default)]
struct Mock {
    world: Box<crate::World>,
    site_edits: usize,
    notifications: BTreeMap<u64, u64>,
    site_reads: std::cell::Cell<usize>,
    actions: Vec<(u64, i64)>,
    changed: Vec<(u64, u64)>,
    assigned: Vec<(u64, u64, Option<u64>)>,
    attack_goal: Option<GoalId>,
    target: u64,
    replacements: Vec<(Option<GoalId>, [u64; 2])>,
    reset: Vec<u64>,
    ignored: Vec<(u64, u64)>,
    searches: Vec<(u64, u64, [i32; 2], u8)>,
    excluded: Vec<u64>,
    relink_on_rejection: Option<u64>,
    ends: [u64; 2],
    distances: BTreeMap<u64, f32>,
    placements: BTreeMap<u64, Placement>,
    players: BTreeMap<i64, u64>,
    local: u64,
    cargo: Vec<u64>,
    emptied: Vec<u64>,
    effects: Vec<(u64, GraphicEffectHandle)>,
    classes: BTreeMap<Option<UnitClassHandle>, ClassSummary>,
    class_ids: BTreeMap<i64, UnitClassHandle>,
    unit_classes: BTreeMap<u64, Option<UnitClassHandle>>,
    source: Purchases,
    recipient: Purchases,
    grants: Vec<(u64, u32, usize)>,
    shuffled: Vec<Vec<u32>>,
    acquired: Vec<Acquisition>,
    restored: Vec<(u64, u32, usize)>,
    announcements: Vec<(u64, Acquired)>,
    copied: Vec<(u64, u64)>,
    rebuilt: Vec<u64>,
    children: Vec<(u64, u64)>,
    replanted: Vec<(u64, usize)>,
    log: Vec<Event>,
    vitals: BTreeMap<u64, Health>,
    hits: Vec<(u64, i32)>,
    spawned: BTreeMap<Option<UnitClassHandle>, u64>,
    created: Vec<Creation>,
    groups: BTreeMap<usize, Vec<u64>>,
    visited: std::cell::RefCell<Vec<usize>>,
    stats: Vec<(u64, i32)>,
    unseen: Vec<u64>,
    paid: Vec<(u64, u64)>,
    cast: Option<Cast>,
    visibility: u32,
    producers: Vec<u32>,
    replaced: Vec<(u64, [i32; 2])>,
    inspected: Vec<u64>,
    waiting: BTreeMap<u64, (u64, u64)>,
}

impl Mock {
    fn place(mut self, unit: u64, edit: impl FnOnce(&mut Placement)) -> Self {
        edit(self.placements.entry(unit).or_default());
        self
    }
    fn player(mut self, index: i64, player: u64) -> Self {
        self.players.insert(index, player);
        self
    }
    fn local(mut self, player: u64) -> Self {
        self.local = player;
        self
    }
    fn with_unit_class(mut self, unit: u64, class: Option<UnitClassHandle>) -> Self {
        self.unit_classes.insert(unit, class);
        self
    }
    fn with_class(mut self, class: ClassSummary) -> Self {
        self.classes.insert(class.handle, class);
        self
    }
    fn with_class_at(mut self, kind: i64, handle: UnitClassHandle) -> Self {
        self.class_ids.insert(kind, handle);
        self
    }
    fn with_health(mut self, unit: u64, edit: impl FnOnce(&mut Health)) -> Self {
        edit(self.vitals.entry(unit).or_default());
        self
    }
    fn spawn(mut self, class: Option<UnitClassHandle>, unit: u64) -> Self {
        self.spawned.insert(class, unit);
        self
    }
}

impl ConstructionHost for Mock {
    fn create(&mut self, request: Creation, _sim_world: &mut crate::World) -> Option<UnitHandle> {
        self.log.push(Event::Create);
        self.created.push(request);
        UnitHandle::from_u64(self.spawned.get(&request.class).copied().unwrap_or_default())
    }

    fn begin_conversion(
        &mut self,
        unit: Option<UnitHandle>,
        player_index: i64,
        conversion: bool,
        sim_world: &mut crate::World,
    ) -> Conversion {
        let plan = self.read_site(|site| ConversionPlan::read(site, unit, player_index), sim_world);
        let needs_draw = plan.needs_draw();
        plan.begin(player_index, conversion, sim_world, |upgrades, _| {
            assert_eq!(needs_draw, upgrades.len() > 1);
            self.shuffled.push(upgrades.to_vec());
            upgrades.reverse();
            true
        })
    }
    fn grant_adaptation(&mut self, grant: AdaptationGrant, kind: Acquisition, _sim_world: &mut crate::World) {
        self.acquired.push(kind);
        let upgrade = match kind {
            Acquisition::Power { .. } => 77,
            Acquisition::Upgrade(u) => u,
        };
        self.grants.push((PlayerHandle::opt_u64(grant.player), upgrade, self.log.len()));
        self.restored.push((PlayerHandle::opt_u64(grant.player), grant.points, self.log.len()));
        if PlayerHandle::from_u64(self.local) == grant.player {
            self.announcements.push((UnitHandle::opt_u64(grant.source), Acquired::Power(42)));
        }
    }
    fn copy_from(&mut self, new: Option<UnitHandle>, source: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.copied.push((UnitHandle::opt_u64(new), UnitHandle::opt_u64(source)));
    }
    fn rebuild(&mut self, complex: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.rebuilt.push(UnitHandle::opt_u64(complex));
    }
    fn replace_children(&mut self, unit: Option<UnitHandle>, new: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.children.push((UnitHandle::opt_u64(unit), UnitHandle::opt_u64(new)));
    }
}

impl SiteData for Mock {
    type SavedGroup = usize;
    fn membership(&self, slot: usize, member: SavedMember) -> Option<usize> {
        self.visited.borrow_mut().push(slot);
        self.groups.get(&slot)?.contains(&UnitHandle::opt_u64(member.unit)).then_some(slot)
    }
    fn live_unit(&self, id: u32) -> Option<UnitHandle> {
        UnitHandle::from_u64(u64::from(id))
    }
    fn calamity_cast(&self, _unit: Option<UnitHandle>) -> Option<Cast> {
        self.cast
    }

    fn part_left_out(&self, unit: Option<UnitHandle>) -> bool {
        self.excluded.contains(&UnitHandle::opt_u64(unit))
    }
    fn target_site(&self, unit: Option<UnitHandle>) -> TargetSite {
        let site = self.placement(unit);
        if site.previous.is_none() && site.next.is_none() {
            TargetSite::Single(site.tile)
        } else {
            TargetSite::Linked(site.next)
        }
    }
    fn tech_available(&self, _player: Option<PlayerHandle>, _technology: i64) -> bool {
        false
    }
    fn attack_goal(&self, _unit: Option<UnitHandle>) -> Option<GoalId> {
        self.attack_goal
    }
    fn attack_target(&self, _goal: Option<GoalId>) -> Option<UnitHandle> {
        UnitHandle::from_u64(self.target)
    }
    fn conversion_source(
        &self,
        unit: Option<UnitHandle>,
        index: i64,
    ) -> (Option<PlayerHandle>, Purchases, ClassSummary) {
        let player = PlayerHandle::from_u64(self.players[&index]);
        (player, self.purchases(player), self.unit_class(unit))
    }
    fn purchases(&self, player: Option<PlayerHandle>) -> Purchases {
        if player == PlayerHandle::from_u64(PLAYER) {
            self.recipient.clone()
        } else {
            self.source.clone()
        }
    }
    fn adaptation_source(&self, unit: Option<UnitHandle>) -> Option<AdaptationSource> {
        Some(AdaptationSource { purchases: self.purchases(self.placement(unit).player), power_count: 3, category: 5 })
    }
    fn utility_input(&self, unit: Option<UnitHandle>) -> UtilityInput {
        UtilityInput { id: if unit.is_none() { -2 } else { UnitHandle::opt_u64(unit) as i64 } }
    }
    fn class_summary(&self, handle: Option<UnitClassHandle>) -> ClassSummary {
        self.classes.get(&handle).copied().unwrap_or(ClassSummary { handle, ..Default::default() })
    }
    fn visibility(&self, _unit: Option<UnitHandle>, _player: Option<PlayerHandle>) -> u32 {
        self.visibility
    }

    fn placement(&self, unit: Option<UnitHandle>) -> Placement {
        self.placements.get(&UnitHandle::opt_u64(unit)).copied().unwrap_or_default()
    }
    fn player_id(&self, _player: Option<PlayerHandle>) -> u32 {
        0
    }
    fn unit_class(&self, unit: Option<UnitHandle>) -> ClassSummary {
        self.class_summary(self.unit_classes.get(&UnitHandle::opt_u64(unit)).copied().flatten())
    }
    fn class_at(&self, unit_type: i64) -> ClassSummary {
        self.class_ids
            .get(&unit_type)
            .map(|&handle| ClassSummary { handle: Some(handle), kind: unit_type, ..Default::default() })
            .unwrap_or_default()
    }
    fn health(&self, unit: Option<UnitHandle>) -> Health {
        self.vitals.get(&UnitHandle::opt_u64(unit)).copied().unwrap_or_default()
    }
}

impl SiteEdit for Mock {
    type Refresh = (u64, u64);
    fn set_hit_points(&mut self, unit: Option<UnitHandle>, value: i32) -> Option<Self::Refresh> {
        let unit = UnitHandle::opt_u64(unit);
        self.hits.push((unit, value));
        self.vitals.entry(unit).or_default().current = value;
        self.notifications.remove(&unit).map(|next| (unit, next))
    }
    fn raise_stat(&mut self, player: Option<PlayerHandle>, series: i32) {
        self.stats.push((PlayerHandle::opt_u64(player), series))
    }
    fn lower_death_stat(&mut self, _unit: Option<UnitHandle>) -> Option<i32> {
        None
    }
    fn replant(&mut self, unit: Option<UnitHandle>) {
        self.replanted.push((UnitHandle::opt_u64(unit), self.log.len()));
    }
    fn clear_garrison(&mut self, unit: Option<UnitHandle>) {
        self.emptied.push(UnitHandle::opt_u64(unit));
    }
}

impl UbHost for Mock {
    fn edit_site<R>(&mut self, edit: impl FnOnce(&mut Self) -> R, _sim_world: &mut crate::World) -> R {
        self.site_edits += 1;
        edit(self)
    }
    type Site = Self;
    fn read_site<R>(&self, read: impl FnOnce(&Self) -> R, _sim_world: &crate::World) -> R {
        self.site_reads.set(self.site_reads.get() + 1);
        read(self)
    }

    fn utility_result(&self, unit: Option<UnitHandle>, _sim_world: &crate::World) -> UtilityResult {
        let class = self.unit_class(unit);
        UtilityResult {
            id: if unit.is_none() { -2 } else { UnitHandle::opt_u64(unit) as i64 },
            kind: if class.handle.is_none() { -2 } else { UnitClassHandle::opt_u64(class.handle) as i64 },
            hp: self.health(unit).current,
        }
    }
    fn start_action(&mut self, unit: Option<UnitHandle>, action: i64, _sim_world: &mut crate::World) {
        self.actions.push((UnitHandle::opt_u64(unit), action));
    }
    fn action_changed(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        _sim_world: &mut crate::World,
    ) {
        self.changed.push((UnitClassHandle::opt_u64(class), UnitHandle::opt_u64(unit)));
    }
    fn restart_action(&mut self, unit: Option<UnitHandle>, action: i64, sim_world: &mut crate::World) {
        self.start_action(unit, action, sim_world);
        let class = self.unit_class(unit);
        self.action_changed(class.handle, unit, sim_world);
    }
    fn assign_farm(
        &mut self,
        worker: Option<UnitHandle>,
        farm: Option<UnitHandle>,
        repair_owner: Option<Option<PlayerHandle>>,
        _sim_world: &mut crate::World,
    ) {
        self.assigned.push((
            UnitHandle::opt_u64(worker),
            UnitHandle::opt_u64(farm),
            repair_owner.map(PlayerHandle::opt_u64),
        ));
    }

    fn replace_goal_target(
        &mut self,
        goal: Option<GoalId>,
        targets: [Option<UnitHandle>; 2],
        _sim_world: &mut crate::World,
    ) {
        self.replacements.push((goal, targets.map(UnitHandle::opt_u64)));
    }
    fn reset_path(&mut self, unit: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.reset.push(UnitHandle::opt_u64(unit));
    }
    fn ignore_target(&mut self, unit: Option<UnitHandle>, target: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.ignored.push((UnitHandle::opt_u64(unit), UnitHandle::opt_u64(target)));
    }
    type Nearby = (Option<UnitHandle>, [i32; 2], u8);
    fn prepare_nearby(
        records: &Self,
        _unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        site: TargetSite,
    ) -> Self::Nearby {
        site.center(
            target,
            |_| {
                (records.unit_class(target).category == CATEGORY_GATE)
                    .then(|| records.ends.map(|end| (UnitHandle::from_u64(end), records.distances[&end])))
            },
            |u| records.placement(u).tile,
        )
    }

    fn search_near_old(
        &mut self,
        unit: Option<UnitHandle>,
        (selected, tile, radius): Self::Nearby,
        _sim_world: &mut crate::World,
    ) {
        self.searches.push((UnitHandle::opt_u64(unit), UnitHandle::opt_u64(selected), tile, radius));
    }

    fn ignores_part(
        &mut self,
        _unit: Option<UnitHandle>,
        part: Option<UnitHandle>,
        _sim_world: &mut crate::World,
    ) -> bool {
        assert!(!self.excluded.contains(&UnitHandle::opt_u64(part)));
        if let Some(next) = self.relink_on_rejection.take() {
            self.placements.get_mut(&UnitHandle::opt_u64(part)).unwrap().next = UnitHandle::from_u64(next);
            return true;
        }
        false
    }

    fn production_classes(
        &self,
        _player: Option<PlayerHandle>,
        class: Option<UnitClassHandle>,
        _sim_world: &crate::World,
    ) -> (i32, Vec<u32>) {
        (self.class_summary(class).technology, self.producers.clone())
    }
    fn append_units(
        &mut self,
        _player: Option<PlayerHandle>,
        unit_type: u32,
        units: &mut Vec<u64>,
        _sim_world: &crate::World,
    ) -> bool {
        if unit_type == 0 {
            return false;
        }
        units.push(u64::from(unit_type));
        true
    }
    fn replace_research(&mut self, unit: Option<UnitHandle>, change: [i32; 2], _sim_world: &mut crate::World) {
        self.replaced.push((UnitHandle::opt_u64(unit), change));
    }
    fn unload_last(
        &mut self,
        container: Option<UnitHandle>,
        _sim_world: &mut crate::World,
    ) -> Option<Option<UnitHandle>> {
        assert_eq!(container, UnitHandle::from_u64(UNIT));
        self.cargo.pop().map(UnitHandle::from_u64)
    }
    fn damage_pair(&self, transfer: DamageTransfer, _sim_world: &crate::World) -> Option<DamageEffect> {
        let (source, target) = transfer.sources(|key| self.unit_class(key), |key| self.health(key).built)?;
        assert_eq!(source.raw(), 81);
        Some(DamageEffect { graphic: target, threshold: 0.5 })
    }
    fn create_damage_effect(
        &mut self,
        unit: Option<UnitHandle>,
        effect: GraphicEffectHandle,
        _sim_world: &mut crate::World,
    ) {
        self.effects.push((UnitHandle::opt_u64(unit), effect))
    }
    fn refresh_health(&mut self, (unit, next): (u64, u64), _: &mut crate::World) {
        self.placements.entry(unit).or_default().next = UnitHandle::from_u64(next);
    }
    fn deselect(&mut self, _source: Placement, _sim_world: &mut crate::World) {}
    fn update_group(
        &mut self,
        slot: usize,
        unit: Option<UnitHandle>,
        replacement: Option<Option<UnitHandle>>,
        _sim_world: &mut crate::World,
    ) {
        if let Some(group) = self.groups.get_mut(&slot) {
            let unit = UnitHandle::opt_u64(unit);
            if group.contains(&unit) {
                if let Some(new) = replacement {
                    group.push(UnitHandle::opt_u64(new))
                } else {
                    group.retain(|&u| u != unit)
                }
            }
        }
    }
    fn class_media(
        &mut self,
        player: Option<PlayerHandle>,
        unit_type: i32,
        request: MediaRequest,
        _sim_world: &mut crate::World,
    ) {
        self.log.push(Event::Media(PlayerHandle::opt_u64(player), unit_type, request))
    }
    fn swap_queues(
        &mut self,
        unit: Option<UnitHandle>,
        _new: Option<UnitHandle>,
        building: Option<Option<UnitClassHandle>>,
        _sim_world: &mut crate::World,
    ) -> (Option<UnitHandle>, bool) {
        assert!(building.is_none(), "unexpected wall restore");
        let old = self.placement(unit).complex;
        (old, self.placement(old).previous.is_none())
    }
    fn reset_production(&mut self, unit: Option<UnitHandle>, _sim_world: &mut crate::World) -> bool {
        !self.unit_class(unit).wall
    }
    fn remove(&mut self, unit: Option<UnitHandle>, reason: Removal, _sim_world: &mut crate::World) {
        self.log.push(Event::Remove(UnitHandle::opt_u64(unit), reason))
    }
    fn drop_unsuited_goals(&mut self, _unit: Option<UnitHandle>, _sim_world: &mut crate::World) {}
    fn energy_wall(&mut self, _unit: Option<UnitHandle>, _gate: bool, _sim_world: &mut crate::World) {}
    fn add_unseen(&mut self, unit: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.unseen.push(UnitHandle::opt_u64(unit))
    }
}

const UNIT: u64 = 10;
const NEW_UNIT: u64 = 20;
const CLASS: UnitClassHandle = UnitClassHandle::fixture(30);
const PLAYER: u64 = 40;

#[test]
fn a_flaming_archer_converts_to_the_plain_class_without_the_power() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default()
        .player(2, PLAYER)
        .with_unit_class(UNIT, Some(CLASS))
        .with_class(ClassSummary {
            handle: Some(CLASS),
            kind: UNIT_TYPE_ARCH05_COMPOSITE_BOW_FLAMING,
            ..Default::default()
        })
        .with_class_at(UNIT_TYPE_ARCH05_COMPOSITE_BOW, UnitClassHandle::fixture(31))
        .spawn(Some(UnitClassHandle::fixture(31)), NEW_UNIT)
        .with_health(UNIT, |v| {
            v.current = 1;
            v.maximum = 2;
        });
    let new = convert_unit(&mut h, UnitHandle::from_u64(UNIT), 2, false, sim_world);
    // the copy is made of the plain class; no complex unit (the mock's): nothing else of the new unit is asked
    assert_eq!(new, None);
    assert_eq!(h.created[0].class, Some(UnitClassHandle::fixture(31)));
    assert_eq!(*h.visited.borrow(), (0..20).collect::<Vec<_>>());
    assert!(h.stats.is_empty());
    // Conversion passed a unit handle to the media class lookup, selecting
    // index zero despite the unit's nonzero class. Check both ordering and slot.
    assert_eq!(
        h.log,
        [
            Event::Media(PLAYER, 0, MediaRequest::Load(0x7f)),
            Event::Create,
            Event::Media(PLAYER, 0, MediaRequest::Unload),
            Event::Remove(UNIT, Removal::Converted)
        ]
    );
}

#[test]
fn a_converted_town_center_grants_a_missing_power_and_becomes_a_settlement() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default()
        .player(1, PLAYER)
        .with_unit_class(UNIT, Some(CLASS))
        .with_class(ClassSummary { handle: Some(CLASS), kind: UNIT_TYPE_TOWN_CENTER, ..Default::default() })
        .with_health(UNIT, |v| v.built = true)
        .local(PLAYER)
        .with_class_at(UNIT_TYPE_SETTLEMENT, UnitClassHandle::fixture(32));
    h.recipient.powers.push(CIV_POWER_ADAPTATION as i32);
    h.recipient.points = 12;
    h.source.powers.push(0x27);
    convert_unit(&mut h, UnitHandle::from_u64(UNIT), 1, true, sim_world);
    assert_eq!(h.acquired, [Acquisition::Power { power: 0x27, category: 5 }]);
    assert_eq!(h.grants[0].1, 77);
    assert_eq!(h.restored, [(PLAYER, 12, h.grants[0].2)]);
    assert!(h.shuffled.is_empty());
    assert_eq!(h.announcements, [(UNIT, Acquired::Power(42))]);
    assert_eq!(h.created[0].class, Some(UnitClassHandle::fixture(32)));
    // the conversion's statistics: the new owner's series 5, then the building series of the old owner
    assert_eq!(h.stats[0], (PLAYER, 5));
    assert_eq!(h.stats[1].1, 4);
}

#[test]
fn adaptation_draws_only_for_multiple_upgrade_candidates_without_a_power() {
    let mut h = Mock::default()
        .player(1, PLAYER)
        .with_unit_class(UNIT, Some(CLASS))
        .with_class(ClassSummary { handle: Some(CLASS), kind: UNIT_TYPE_SETTLEMENT, ..Default::default() })
        .with_health(UNIT, |v| v.built = true);
    h.recipient.powers.push(CIV_POWER_ADAPTATION as i32);
    assert!(!ConversionPlan::read(&h, UnitHandle::from_u64(UNIT), 1).needs_draw());
    h.source.upgrades.push(1);
    assert!(!ConversionPlan::read(&h, UnitHandle::from_u64(UNIT), 1).needs_draw());
    h.source.upgrades.push(2);
    assert!(ConversionPlan::read(&h, UnitHandle::from_u64(UNIT), 1).needs_draw());
    h.source.powers.push(crate::tech::civ::POWER_FIRST);
    assert!(!ConversionPlan::read(&h, UnitHandle::from_u64(UNIT), 1).needs_draw());
}

#[test]
fn without_a_power_to_grant_a_shuffled_upgrade_is_given() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default()
        .player(1, PLAYER)
        .with_unit_class(UNIT, Some(CLASS))
        .with_class(ClassSummary { handle: Some(CLASS), kind: UNIT_TYPE_SETTLEMENT, ..Default::default() })
        .with_health(UNIT, |v| v.built = true);
    h.recipient.powers.push(CIV_POWER_ADAPTATION as i32);
    h.source.upgrades = vec![56, 55, 54];
    h.recipient.upgrades = vec![54];
    convert_unit(&mut h, UnitHandle::from_u64(UNIT), 1, false, sim_world);
    assert_eq!(h.shuffled, [vec![56, 55, 54]]);
    assert_eq!(h.acquired, [Acquisition::Upgrade(55)]);
    assert_eq!(h.grants[0].1, 55);
    assert!(h.announcements.is_empty());
}

#[test]
fn a_replaced_unit_keeps_its_hit_point_share_and_groups() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default()
        .spawn(Some(CLASS), NEW_UNIT)
        .place(NEW_UNIT, |p| p.complex = UnitHandle::from_u64(NEW_UNIT))
        .place(UNIT, |p| p.complex = UnitHandle::from_u64(UNIT))
        .with_health(UNIT, |v| {
            v.current = 1;
            v.maximum = 4;
        })
        .with_health(NEW_UNIT, |v| v.maximum = 10)
        .place(UNIT, |p| p.player = PlayerHandle::from_u64(PLAYER))
        .place(NEW_UNIT, |p| p.player = PlayerHandle::from_u64(PLAYER));
    h.groups.insert(3, vec![9, UNIT]);
    let new = replace_unit(&mut h, UnitHandle::from_u64(UNIT), 1, Some(CLASS), sim_world);
    assert_eq!(new, UnitHandle::from_u64(NEW_UNIT));
    // The health transfer reads both units in the same edit that sets the new health.
    // The group addition releases the first scan before checking the remaining slots.
    assert_eq!((h.site_reads.get(), h.site_edits), (5, 1));
    // lrintf(10 * 0.25) = 2 (round half to even)
    assert_eq!(h.hits, [(NEW_UNIT, 2)]);
    assert_eq!(h.groups[&3], [9, UNIT, NEW_UNIT]);
    assert_eq!(h.log.last(), Some(&Event::Remove(UNIT, Removal::Replaced)));
    assert_eq!(h.copied, [(NEW_UNIT, UNIT)]);
    assert_eq!(h.children, [(UNIT, NEW_UNIT)]);
}

#[test]
fn a_detached_gate_child_does_not_replace_its_siblings() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default()
        .spawn(Some(CLASS), NEW_UNIT)
        .place(NEW_UNIT, |p| p.complex = UnitHandle::from_u64(NEW_UNIT))
        .place(UNIT, |p| p.complex = UnitHandle::from_u64(UNIT));
    assert_eq!(
        replace(
            &mut h,
            Replacement { unit: UnitHandle::from_u64(UNIT), player: 1, class: Some(CLASS) },
            false,
            sim_world
        ),
        UnitHandle::from_u64(NEW_UNIT)
    );
    assert!(h.children.is_empty());
}

#[test]
fn payment_and_replant_read_the_class_on_their_own_side_of_placement() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default()
        .with_class_at(UNIT_TYPE_FARM, CLASS)
        .spawn(Some(CLASS), UNIT)
        .with_unit_class(UNIT, Some(CLASS))
        .with_class(ClassSummary { handle: Some(CLASS), kind: UNIT_TYPE_FARM, ..Default::default() });
    make_building(
        &mut h,
        PlayerHandle::from_u64(PLAYER).unwrap(),
        UNIT_TYPE_FARM,
        1,
        2,
        |_, _, _, _sim_world| panic!("farm construction must skip payment"),
        |h, _, paid_site, _sim_world| {
            assert_eq!(paid_site, None);
            h.classes.get_mut(&Some(CLASS)).unwrap().kind = UNIT_TYPE_GRANARY;
            h.log.push(Event::Place(PLAYER));
        },
        sim_world,
    );
    assert_eq!(h.replanted, [(UNIT, h.log.len())]);
    assert_eq!((h.site_reads.get(), h.site_edits), (1, 2));
}

#[test]
fn an_airport_site_sets_every_part_to_one_hit_point() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock { visibility: 1, ..Default::default() }
        .with_class_at(UNIT_TYPE_AIRPORT, CLASS)
        .spawn(Some(CLASS), UNIT)
        .place(UNIT, |p| p.next = UnitHandle::from_raw(11))
        .place(11, |p| p.next = UnitHandle::from_raw(12))
        .with_unit_class(UNIT, Some(CLASS))
        .with_class(ClassSummary { handle: Some(CLASS), kind: UNIT_TYPE_GRANARY, ..Default::default() });
    make_building(
        &mut h,
        PlayerHandle::from_u64(PLAYER).unwrap(),
        UNIT_TYPE_AIRPORT,
        3,
        4,
        |h, player, class, _sim_world| h.paid.push((player.raw_u64(), UnitClassHandle::opt_u64(class))),
        |h, player, paid_site, _sim_world| {
            assert_eq!(paid_site, Some(UNIT));
            assert_eq!(h.paid, [(player.raw_u64(), CLASS.raw_u64())]);
            h.log.push(Event::Place(player.raw_u64()))
        },
        sim_world,
    );
    assert_eq!(h.hits, [(UNIT, 1), (11, 1), (12, 1)]);
    assert_eq!(h.unseen, [UNIT]);
    assert_eq!((h.site_reads.get(), h.site_edits), (1, 3));
    assert_eq!(h.paid, [(PLAYER, CLASS.raw_u64())]);
    assert_eq!(h.log.last(), Some(&Event::Place(PLAYER)));
    assert_eq!(h.replanted, [(UNIT, h.log.len())]);
    assert!(h.created[0].foundation);
    assert_eq!(h.created[0].tile, [3, 4]);
}

#[test]
fn airport_health_notifications_resume_at_the_live_next_part() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock { notifications: BTreeMap::from([(UNIT, 11), (11, 13)]), ..Default::default() }
        .place(UNIT, |p| p.next = UnitHandle::from_raw(10))
        .place(11, |p| p.next = UnitHandle::from_raw(12))
        .place(13, |p| p.next = UnitHandle::from_raw(14));
    initialize_site(&mut h, UnitHandle::from_u64(UNIT), PlayerHandle::from_u64(PLAYER), true, sim_world);
    assert_eq!(h.hits, [(UNIT, 1), (11, 1), (13, 1), (14, 1)]);
    assert_eq!(h.site_edits, 3);
}

#[test]
fn find_target_near_searches_the_ceiling_radius_when_enemies_are_near() {
    let profile = TargetProfile { range: 2.2, sight: 1.5, player_id: 7, attacks: true, ..Default::default() };
    let plan = profile.search(Some([10, 20]), 1., |player, area| {
        assert_eq!((player, area), (7, [23, 7, 13, 17]));
        true
    });
    assert_eq!(plan, Some(TargetSearch::Regions { tile: [10, 20], area: [23, 7, 13, 17], scale: 1. }));
    assert_eq!(profile.search(Some([10, 20]), 1., |_, _| false), None);
}

#[test]
fn a_unit_without_attack_searches_nothing() {
    let profile = TargetProfile { range: 2., ..Default::default() };
    assert_eq!(profile.search(Some([1, 1]), 1., |_, _| panic!("no influence lookup")), None);
}

#[test]
fn anti_air_search_uses_the_list_only_for_nearby_queries() {
    let mut class = crate::world::UnitClass::new();
    class.fields.mAmmoType = AMMO_ANTI_AIR as i32;
    class.fields.mCategory = CATEGORY_BUILDING_PRIEST as u32;
    let mut u = crate::world::Unit::new(true);
    u.rts.mTileX = 10;
    u.rts.mTileY = 20;
    u.complex.mSight = 2.;
    let profile = TargetProfile::read(&crate::World::new(), &u, Some(&class));
    assert_eq!(profile.search(None, 1., |_, _| panic!("no influence lookup")), Some(TargetSearch::AlongList([10, 20])));
    assert_eq!(
        profile.search(Some([1, 2]), 1., |_, _| panic!("no influence lookup")),
        Some(TargetSearch::Regions { tile: [1, 2], area: [2, 1, 1, 2], scale: 1. })
    );
}

#[test]
fn tile_update_writes_a_snapped_model_before_movement_and_uses_the_live_waypoint() {
    use crate::units::step::UnitStep;
    use crate::units::waypoints::{EeUnitsWaypoint, EeUnitsWaypoints};
    use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, WorldView};
    let mut world = crate::World::new();
    let mut map = Box::new(crate::world::Map::new(1.));
    map.rts.mSize = 8;
    map.terrain.create_flat_mesh(4, 4);
    world.name_map(&mut map);
    map.reserve_tiles(64);
    map.reset_grid(64);
    for x in 0..8 {
        for y in 0..8 {
            let (index, _) = map.take_next_tile(0.).unwrap();
            map.set_grid_slot(x, y, Some(index));
        }
    }
    let (_, x, y) = crate::terrain::ground::closest_tile_in(&map, [-1.5, 2.5, 7.]);
    let mut header = Box::new(FakeWorld::default());
    header.rts.mMap = world.install_map(map) as usize;
    GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
    let class = crate::ids::ClassId::new(4);
    let mut aircraft = crate::world::UnitClass::new();
    aircraft.fields.mDomains = MOVEMENT_AIR as _;
    let class_handle = world.unit_classes_mut().insert(class, aircraft);
    let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    let u = world.units_mut().get_mut(id).unwrap();
    u.unit.mUnitClass = Some(class);
    u.rts.mTileX = 6;
    u.rts.mTileY = 6;
    let original = u.physical_model.location.m;
    let mut matrix = ee_base::math::types::GeTransformation::IDENTITY.m;
    matrix[0][3] = 1.5;
    matrix[1][3] = 2.5;
    matrix[2][3] = 7.;
    {
        let (update, movement) = TileUpdate::prepare(&mut UnitStep::for_tick(&mut world, unit), &matrix);
        assert_eq!(update.tile, [1, 2]);
        assert!(matches!(movement, TileMove::Transform));
        assert_eq!(world.units().get(id).unwrap().physical_model.location.m, original);
    }
    matrix[0][3] = -1.5;
    let (update, movement) = TileUpdate::prepare(&mut UnitStep::for_tick(&mut world, unit), &matrix);
    assert_eq!(update.tile, [x, y]);
    let TileMove::Snap(origin) = movement else { panic!("expected cross-tile snap") };
    assert_eq!(origin.coords, (6, 6));
    assert_eq!(world.units().get(id).unwrap().physical_model.location.m, matrix);
    assert_eq!(TileUpdate::flight_waypoint(&world, UnitHandle::from_u64(unit)), None);
    let point = [4., 5., 6.];
    let mut list = EeUnitsWaypoints::default();
    list.push_back(EeUnitsWaypoint { location: point, ..Default::default() });
    world.units_mut().get_mut(id).unwrap().waypoints = Some(Box::new(list));
    assert_eq!(TileUpdate::flight_waypoint(&world, UnitHandle::from_u64(unit)), Some((Some(class_handle), point)));
    world.class_mut(class).unwrap().fields.mDomains = 0;
    assert_eq!(TileUpdate::flight_waypoint(&world, UnitHandle::from_u64(unit)), None);
    update.capture_result(&world, UnitHandle::from_u64(unit));

    // The nearest tile is already occupied by this unit. The pose still
    // changes, but no second movement or collision callbacks are needed.
    let u = world.units_mut().get_mut(id).unwrap();
    u.rts.mTileX = x;
    u.rts.mTileY = y;
    matrix[0][0] = 0.5;
    let (same, movement) = TileUpdate::prepare(&mut UnitStep::for_tick(&mut world, unit), &matrix);
    assert!(matches!(movement, TileMove::Snapped));
    assert_eq!(same.tile, [x, y]);
    assert_eq!(world.units().get(id).unwrap().physical_model.location.m, matrix);
    same.capture_result(&world, UnitHandle::from_u64(unit));
}

#[test]
fn recompute_area_effects_skips_the_pending_list() {
    use crate::tech::area_effect::{EeAreaEffectFields, EE_AREA_EFFECT_MORALE_FROM_BUILDINGS};
    use crate::units::player_lists::{EeUnitsPlayerLists, PlayerList};
    use crate::units::player_objects::UnitPtrHandle;
    let mut world = crate::World::new();
    let (id, handle) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let pending = world.units_mut().get_mut(id).unwrap();
    pending.unit.mComplexUnit = Some(id);
    let effect = world.area_effects.effects.insert(crate::world::heads::AreaEffectHead {
        count: crate::tech::area_effect::EeAreaEffectCount { mReferenceCount: 1 },
        template: None,
        fields: EeAreaEffectFields { mKind: EE_AREA_EFFECT_MORALE_FROM_BUILDINGS, ..Default::default() },
    });
    crate::units::uc_body::UnitEdit::AddGeneratedEffect(effect).apply_in(&mut world, handle).unwrap();
    let mut owner = Box::new(crate::world::Player::new());
    let mut lists = Box::<EeUnitsPlayerLists>::default();
    lists[PlayerList::Pending].push(handle);
    owner.lists = Some(lists);
    let player = world.register_unplaced_player(owner);
    mark_generated(&mut world, Some(player));

    assert!(!world.area_effects.fields(effect).mDirty);

    // The same effect becomes eligible on the owner's active chain.
    let owner = world.player_by_handle_mut(player).unwrap();
    owner.lists.as_mut().unwrap()[PlayerList::Pending].clear();
    owner.objects.mFirstUnit = UnitPtrHandle::from_raw(handle as usize);
    owner.objects.mLastUnit = owner.objects.mFirstUnit;
    mark_generated(&mut world, Some(player));
    assert!(world.area_effects.fields(effect).mDirty);
}

fn health_world() -> (crate::World, u64) {
    use crate::ids::ClassId;
    use crate::world::{unit_class_upgrade::UnitClassUpgrade, UnitClass};
    let mut world = crate::World::new();
    let class = ClassId::new(4);
    let mut row = UnitClass::new();
    row.fields.mUnitType = 3;
    row.fields.mHitPoints = 100;
    world.unit_classes_mut().insert(class, row);
    let upgrade = world.register_upgrade(UnitClassUpgrade::new(Some(class)));
    world.upgrade_mut(upgrade).unwrap().fields.mMaxHitPoints = 200;
    (world, upgrade.raw_u64())
}

#[test]
fn the_hit_point_upgrade_changes_the_maximum_even_without_a_player() {
    let (mut world, upgrade) = health_world();
    assert!(HealthUpgrade::begin(&mut world, upgrade, 3, 0.5, None).is_none());
    assert_eq!(world.upgrade(upgrade).unwrap().fields.mMaxHitPoints, 250);
}

#[test]
fn upgrade_uses_the_unrounded_ratio_and_skips_absent_base() {
    let mut maximum = 10;
    assert_eq!(raise_max_hp(0, &mut maximum, 1.), None);
    assert_eq!(maximum, 10);
    assert_eq!(raise_max_hp(1, &mut maximum, 0.5), Some(1.05));
    assert_eq!(maximum, 10);
    assert_eq!(raise_max_hp(20, &mut maximum, -1.), Some(-1.));
    assert_eq!(maximum, 1);
}

#[test]
fn citizen_health_is_independent_of_research_replay_order() {
    // The 30% civilization upgrade and the 70% research effect on a
    // 65 HP worker. In single precision the former gives 19.499998.
    let mut bought = 65;
    let mut restored = 65 + 45;
    let factor = 30.0_f32 * 0.01;
    let ratio = raise_max_hp(65, &mut bought, factor).unwrap();
    bought += 45;
    raise_max_hp(65, &mut restored, factor).unwrap();
    assert_eq!(bought, 129);
    assert_eq!(restored, bought);
    assert_eq!(ratio, (65. + 65. * factor) / 65.);
}

#[test]
fn health_walk_scales_live_then_pending_and_skips_dead_foundation_and_other_types() {
    use crate::ids::ClassId;
    use crate::units::player_lists::{EeUnitsPlayerLists, PlayerList};
    use crate::units::player_objects::UnitPtrHandle;
    use crate::world::{Player, Unit};
    let (mut world, upgrade) = health_world();
    let mut insert = |hp, class, foundation| {
        let (id, handle) = world.units_mut().insert(Box::new(Unit::new(true)), true);
        let u = world.units_mut().get_mut(id).unwrap();
        u.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        u.unit.mUnitClass = Some(ClassId::new(class));
        u.unit.mComplexUnit = Some(id);
        u.unit.mHitPoints = hp;
        u.complex.mIsFoundation = foundation;
        (id, handle)
    };
    let (first, head) = insert(8, 4, false);
    let (second, _) = insert(2, 4, false);
    let (dead, a) = insert(0, 4, false);
    let (site, b) = insert(8, 4, true);
    let (other, c) = insert(8, 5, false);
    let (pending, d) = insert(4, 4, false);
    world.units_mut().get_mut(first).unwrap().rts.mNext = Some(second);
    let mut player = Box::new(Player::new());
    player.objects.mFirstUnit = UnitPtrHandle::from_raw(head as usize);
    let mut lists = Box::<EeUnitsPlayerLists>::default();
    lists[PlayerList::Pending].extend([0, a, b, c, d, head]);
    player.lists = Some(lists);
    let player = world.register_unplaced_player(player);
    assert!(HealthUpgrade::begin(&mut world, upgrade, 3, 0.5, Some(player)).is_none());
    let hp = |id| world.units().get(id).unwrap().unit.mHitPoints;
    // Head is intentionally also pending. Round each visit independently.
    assert_eq!([first, second, dead, site, other, pending].map(hp), [12, 2, 0, 8, 8, 5]);

    // A notification on the preceding pending entry resumes at index four.
    // Re-resolve the tail after the notification, without walking live links again.
    let post = HealthUpgrade {
        walk: HealthWalk { player, unit_type: 3, ratio: 2., previous: UnitHandle::from_u64(head), pending: Some(4) },
        ui: crate::world::ui_posts::IconRefresh::new(),
    };
    let owner = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
    (&owner as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| post.apply(&owner, sim_world));
    let world = owner.0.into_inner().unwrap();
    let hp = |id| world.units().get(id).unwrap().unit.mHitPoints;
    assert_eq!([first, second, pending].map(hp), [24, 2, 10]);
}

impl WaitingWorkers for Mock {
    fn waiting_resource(&mut self, unit: Option<UnitHandle>) -> Option<(Option<UnitHandle>, Option<UnitHandle>)> {
        self.inspected.push(UnitHandle::opt_u64(unit));
        let &(complex, resource) = self.waiting.get(&UnitHandle::opt_u64(unit))?;
        Some((UnitHandle::from_u64(complex), UnitHandle::from_u64(resource)))
    }
}

#[test]
fn the_waiting_gatherer_is_the_first_waiting_gather_goal_on_the_unit() {
    let mut h =
        Mock { waiting: BTreeMap::from([(1, (11, NEW_UNIT)), (2, (12, UNIT)), (3, (13, UNIT))]), ..Default::default() };
    assert_eq!(waiting_gatherer(&mut h, UnitHandle::from_u64(UNIT), vec![1, 2, 3], 1.25), UnitHandle::from_raw(13));
    assert_eq!(h.inspected, [1, 3]);
    assert_eq!(waiting_gatherer(&mut h, UnitHandle::from_u64(UNIT), Vec::new(), 1.25), None);
}

#[test]
fn production_revisits_accumulated_units_only_after_a_successful_search() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock { producers: vec![1, 0, 2], ..Default::default() }.with_class(ClassSummary {
        handle: Some(CLASS),
        technology: 66,
        ..Default::default()
    });
    replace_queued_technology(&mut h, PlayerHandle::from_u64(PLAYER), Some(CLASS), 84, sim_world);
    assert_eq!(h.replaced, [(1, [66, 84]), (1, [66, 84]), (2, [66, 84])]);
}

#[test]
fn the_class_graphic_follows_the_tile_size() {
    let mut w = crate::World::new();
    let mut p = Box::new(crate::world::Player::new());
    let id = crate::ids::PlayerId::new(1).unwrap();
    for index in [FOUNDATION_1, FOUNDATION_2, FOUNDATION_3, UNIT_TYPE_FOUNDATION6X6, UNIT_TYPE_FOUNDATION_AIRPORT] {
        let mut stats = crate::world::UnitClassUpgrade::new(None);
        stats.links.mModel = GraphicObjectHandle::from_raw(index as usize);
        let slot = index as usize;
        if p.objects.upgrades.len() <= slot {
            p.objects.upgrades.resize(slot + 1, 0);
        }
        p.objects.upgrades[slot] = w.register_upgrade(stats).raw_u64();
    }
    w.set_player(id, p);
    let mut class = crate::world::UnitClass::new();
    for (size, upgrade) in
        [(1, FOUNDATION_1), (2, FOUNDATION_2), (3, FOUNDATION_3), (4, FOUNDATION_3), (5, UNIT_TYPE_FOUNDATION6X6)]
    {
        class.fields.mTileSize = size;
        assert_eq!(foundation_graphic(&w, Some(id), Some(&class)).raw(), upgrade as usize);
    }
    class.fields.mUnitType = UNIT_TYPE_AIRPORT as u32;
    assert_eq!(foundation_graphic(&w, Some(id), Some(&class)).raw(), UNIT_TYPE_FOUNDATION_AIRPORT as usize);
    assert!(foundation_graphic(&w, None, Some(&class)).is_null());
    class.fields.mUnitType = UNIT_TYPE_ROBOTIC_FARM as u32;
    let mut fallow = crate::world::UnitClass::new();
    fallow.links.mModel = GraphicObjectHandle::from_raw(21);
    w.unit_classes_mut().insert(crate::ids::ClassId::new(UNIT_TYPE_SPACE_FALLOW_FARM as u16), fallow);
    assert_eq!(foundation_graphic(&w, None, Some(&class)).raw(), 21);
}

#[test]
fn a_linked_target_hands_the_attack_to_its_next_live_piece() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock { attack_goal: Some(GoalId::fixture(70)), target: 60, ..Default::default() }
        .place(60, |p| p.next = UnitHandle::from_raw(61))
        .place(61, |p| p.next = UnitHandle::from_raw(62));
    find_new_target_near_old(&mut h, UnitHandle::from_u64(UNIT), UnitHandle::from_raw(60), sim_world);
    assert_eq!(h.ignored, [(UNIT, 60)]);
    assert_eq!(h.replacements, [(GoalId::tagged(70), [60, 61])]);
    assert_eq!(h.actions, [(UNIT, ACTION_CHECK_RANGE)]);
    assert_eq!(h.reset, [UNIT]);
    assert!(h.searches.is_empty());
}

#[test]
fn a_lone_target_searches_two_tiles_around_it() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().place(60, |p| p.tile = [5, 6]);
    find_new_target_near_old(&mut h, UnitHandle::from_u64(UNIT), UnitHandle::from_raw(60), sim_world);
    assert_eq!(h.searches, [(UNIT, 60, [5, 6], 2)]);
}

#[test]
fn skipped_gate_part_searches_around_the_closer_end_preferring_first_on_ties() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock {
        excluded: vec![61],
        ends: [71, 72],
        distances: BTreeMap::from([(71, 4.), (72, 1.)]),
        ..Default::default()
    }
    .with_unit_class(60, Some(CLASS))
    .with_class(ClassSummary { handle: Some(CLASS), category: CATEGORY_GATE, ..Default::default() })
    .place(60, |p| p.next = UnitHandle::from_raw(61))
    .place(61, |p| p.next = UnitHandle::from_raw(62))
    .place(71, |p| p.tile = [1, 2])
    .place(72, |p| p.tile = [3, 4]);
    find_new_target_near_old(&mut h, UnitHandle::from_u64(UNIT), UnitHandle::from_raw(60), sim_world);
    h.distances.insert(72, 4.);
    find_new_target_near_old(&mut h, UnitHandle::from_u64(UNIT), UnitHandle::from_raw(60), sim_world);
    assert_eq!(h.searches, [(UNIT, 72, [3, 4], 1), (UNIT, 71, [1, 2], 1)]);
    assert_eq!(h.site_reads.get(), 2);
}

#[test]
fn rejected_target_reloads_the_link_before_preparing_the_search() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock { relink_on_rejection: Some(63), ..Default::default() }
        .place(60, |p| p.next = UnitHandle::from_raw(61))
        .place(61, |p| p.next = UnitHandle::from_raw(62))
        .place(62, |p| p.tile = [2, 3])
        .place(63, |p| p.tile = [7, 8]);
    find_new_target_near_old(&mut h, UnitHandle::from_u64(UNIT), UnitHandle::from_raw(60), sim_world);
    assert_eq!(h.searches, [(UNIT, 63, [7, 8], 1)]);
    assert_eq!(h.site_reads.get(), 2);
}

#[test]
fn the_constants_are_the_headers() {
    // CIV_POWER_* are checked here (header_consts.rs does not know the prefix)
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/tech_consts.rs")).unwrap();
    for (name, value) in [
        ("kCivPowerFlamingArrows", CIV_POWER_FLAMING_ARROWS),
        ("kCivPowerCrusaders", CIV_POWER_CRUSADERS),
        ("kCivPowerEmissaries", CIV_POWER_EMISSARIES),
        ("kCivPowerAdaptation", CIV_POWER_ADAPTATION),
    ] {
        let line = text.lines().find(|l| l.trim_start().starts_with(&format!("{name} ="))).unwrap();
        let v = line.split('=').nth(1).unwrap().split(',').next().unwrap().trim();
        let parsed = if let Some(hex) = v.strip_prefix("0x") {
            i64::from_str_radix(hex, 16).unwrap()
        } else {
            v.parse().unwrap()
        };
        assert_eq!(parsed, value, "{name}");
    }
}

#[test]
fn priest_destination_preserves_the_callers_point_until_a_technology_is_available() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default();
    let mut out = [4., 5., 6.];
    helicopter_priest_destination(&mut h, UnitHandle::from_u64(UNIT), &mut out, sim_world);
    assert_eq!(out, [4., 5., 6.]);
    h.cast = Some(Cast { target: [2., 4., 7.], origin: [2., -14., 7.], range: 10 });
    helicopter_priest_destination(&mut h, UnitHandle::from_u64(UNIT), &mut out, sim_world);
    assert_eq!(out, [2., -5., 7.]);
    assert_eq!(h.site_reads.get(), 2);
}

#[test]
fn complex_link_follows_changes_to_the_list_between_callbacks() {
    use crate::world::unit::Unit;
    let mut w = crate::World::new();
    let units = w.units_mut();
    let (first, start) = units.insert(Box::new(Unit::new(false)), false);
    let (next, linked) = units.insert(Box::new(Unit::new(false)), false);
    let (target, complex) = units.insert(Box::new(Unit::new(true)), true);
    units.get_mut(first).unwrap().rts.mNext = Some(next);
    units.get_mut(next).unwrap().unit.mComplexUnit = Some(target);
    let next = |world: &crate::World| {
        let mut walk = HealthWalk {
            player: PlayerHandle::fixture(999),
            unit_type: 0,
            ratio: 1.,
            previous: UnitHandle::from_u64(start),
            pending: None,
        };
        let unit = walk.next(world)?;
        Some((unit, HealthWalk::linked_unit(world, unit).map_or(0, Unit::as_handle)))
    };
    assert_eq!(next(&w), Some((UnitHandle::from_u64(linked), complex)));
    w.units_mut().remove(target);
    assert_eq!(next(&w), Some((UnitHandle::from_u64(linked), 0)));
    w.units_mut().get_mut(first).unwrap().rts.mNext = None;
    assert_eq!(next(&w), None);
}

#[test]
fn influence_regions_use_search_order_and_signed_truncation() {
    let area = [31, -7, 20, 4];
    let rect = influence_rect(area, 4).unwrap();
    assert_eq!([rect.left, rect.top, rect.right, rect.bottom], [-1, 1, 5, 7]);
    assert!(influence_rect(area, 0).is_none());
    assert!(influence_rect(area, -1).is_none());
}

#[test]
fn an_upgrade_splits_into_its_category_and_level() {
    assert_eq!(split_upgrade(0x0003_0002), (3, 2));
}

#[test]
fn passengers_transfer_last_first_with_the_receiving_player() {
    let sim_world = &mut crate::World::new();
    let mut host = Mock { cargo: vec![47, 75], ..Default::default() };
    let mut transfers = Vec::new();
    move_passengers(
        &mut host,
        PlayerHandle::from_u64(PLAYER),
        UnitHandle::from_u64(UNIT),
        |_, passenger, player, _sim_world| transfers.push((passenger, player)),
        sim_world,
    );
    let player = PlayerHandle::from_u64(PLAYER);
    assert_eq!(transfers, [(UnitHandle::from_raw(75), player), (UnitHandle::from_raw(47), player)]);
}

#[test]
fn replacement_uses_old_damage_threshold_and_new_effect_only_when_built() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default()
        .with_unit_class(UNIT, Some(CLASS))
        .with_unit_class(NEW_UNIT, Some(UnitClassHandle::fixture(32)))
        .with_class(ClassSummary {
            handle: Some(CLASS),
            damage_effect: GraphicEffectHandle::from_raw(81),
            ..Default::default()
        })
        .with_class(ClassSummary {
            handle: Some(UnitClassHandle::fixture(32)),
            damage_effect: GraphicEffectHandle::from_raw(82),
            ..Default::default()
        });
    damage_effect(
        &mut h,
        UnitHandle::from_u64(UNIT),
        UnitHandle::from_u64(NEW_UNIT),
        UnitHandle::from_u64(UNIT),
        0.1,
        sim_world,
    );
    h = h.with_health(UNIT, |v| v.built = true);
    damage_effect(
        &mut h,
        UnitHandle::from_u64(UNIT),
        UnitHandle::from_u64(NEW_UNIT),
        UnitHandle::from_u64(UNIT),
        0.5,
        sim_world,
    );
    assert!(h.effects.is_empty());
    damage_effect(
        &mut h,
        UnitHandle::from_u64(UNIT),
        UnitHandle::from_u64(NEW_UNIT),
        UnitHandle::from_u64(UNIT),
        0.49,
        sim_world,
    );
    assert_eq!(h.effects, [(NEW_UNIT, GraphicEffectHandle::from_raw(82))]);
}

#[test]
fn conversion_clears_only_the_new_queue_even_without_a_source_wall() {
    use crate::units::step::UnitStep;
    use crate::world::Unit;
    let mut world = crate::World::new();
    let mut create = || {
        let mut u = Box::new(Unit::new(true));
        u.complex.mBuildQueue.push(Default::default());
        world.units_mut().insert(u, true).1
    };
    let old = create();
    let new = create();
    assert_eq!(UnitStep::new(&mut world, new, false).conversion_state(UnitHandle::from_u64(old), None), None);
    assert_eq!(world.units().get_by_handle(old).unwrap().complex.mBuildQueue.len(), 1);
    assert!(world.units().get_by_handle(new).unwrap().complex.mBuildQueue.is_empty());
}

#[test]
fn standalone_target_search_builds_influence_when_needed_and_tracks_region_changes() {
    use crate::cp::influence::InfluenceChange;
    use crate::ids::{ClassId, PlayerId, TileNodeHandle, TilePos};
    use crate::world::{Map, Player, Unit, UnitClass};
    let mut world = crate::World::new();
    let other = PlayerId::new(5).unwrap();
    let mut player = Box::new(Player::new());
    player.rts.mPlayerID = 5;
    world.set_player(other, player);
    let class = ClassId::new(2);
    let mut row = UnitClass::new();
    row.fields.mInfluence = 7;
    world.unit_classes_mut().insert(class, row);
    let mut map = Box::new(Map::new(1.));
    map.rts.mSize = 18;
    map.reserve_tiles(1);
    map.reset_grid(18 * 18);
    let (idx, _) = map.take_next_tile(0.).unwrap();
    map.set_grid_slot(2, 2, Some(idx));
    map.init_unit_regions(6, 3);
    let mut unit = Box::new(Unit::new(true));
    unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    unit.rts.mIsValid = true;
    unit.rts.mPlayer = Some(other);
    unit.rts.mTile = Some(TilePos::new(2, 2));
    unit.rts.mTileNode = TileNodeHandle::from_u64(1);
    unit.rts.mTileX = 2;
    unit.rts.mTileY = 2;
    unit.unit.mUnitClass = Some(class);
    let (_, handle) = world.units_mut().insert(unit, false);
    map.unit_regions_mut().unwrap().add(0, 0, UnitHandle::from_u64(handle));
    world.install_map(map);

    let profile = TargetProfile { tile: [3, 2], player_id: 1, range: 2., attacks: true, ..Default::default() };
    assert_eq!(profile.search_in(&mut world, None, 1.), None);
    world.set_standalone_rate(2, 1.);
    let air = TargetProfile { anti_air: true, ..profile };
    assert_eq!(air.search_in(&mut world, None, 1.), Some(TargetSearch::AlongList([3, 2])));
    assert!(world.map().unwrap().standalone_influence.is_none());
    assert_eq!(
        profile.search_in(&mut world, None, 1.),
        Some(TargetSearch::Regions { tile: [3, 2], area: [4, 1, 5, 0], scale: 1. })
    );
    let own = TargetProfile { player_id: 5, ..profile };
    assert_eq!(own.search_in(&mut world, None, 1.), None);
    assert!(InfluenceChange::Leave.apply_in(&mut world, handle));
    assert!(InfluenceChange::Enter(11, 2).apply_in(&mut world, handle));
    assert_eq!(profile.search_in(&mut world, None, 1.), None);
    assert!(profile.search_in(&mut world, Some([11, 2]), 1.).is_some());
}

#[test]
fn inactive_influence_skips_the_walk_but_nearby_anti_air_still_uses_the_list() {
    let mut profile = TargetProfile { attacks: true, range: 2., tile: [1, -2], ..Default::default() };
    assert_eq!(
        profile.search(None, 1.5, |_, area| {
            assert_eq!(area, [1, -2, 4, -5]);
            false
        }),
        None
    );
    profile.attacks = false;
    profile.anti_air = true;
    assert_eq!(profile.search(None, 1., |_, _| panic!("no influence test")), Some(TargetSearch::AlongList([1, -2])));
    assert_eq!(profile.search(Some([1, -2]), 1., |_, _| panic!("no influence test")), None);
}

#[test]
fn gate_walk_rejects_a_reused_predecessor_and_compares_the_live_ends() {
    let mut world = crate::World::new();
    let mut insert = |x: f32| {
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.physical_model.location.m[0][3] = x;
        world.units_mut().insert(unit, true)
    };
    let (_, origin) = insert(0.);
    let (first, _) = insert(1.);
    let (middle, carrier) = insert(4.);
    let (last, tail) = insert(3.);
    let units = world.units_mut();
    units.get_mut(first).unwrap().complex.mNextPart = Some(middle);
    units.get_mut(middle).unwrap().complex.mPreviousPart = Some(first);
    units.get_mut(middle).unwrap().complex.mNextPart = Some(last);
    units.get_mut(last).unwrap().complex.mPreviousPart = Some(middle);
    assert!(
        matches!(TargetSite::read(&world,UnitHandle::from_u64(tail)),TargetSite::Linked(next) if next==UnitHandle::from_u64(carrier))
    );
    assert_eq!(
        crate::units::uu_cases::gate_candidates(&world, world.units().get(last).unwrap(), UnitHandle::from_u64(origin)),
        [(UnitHandle::from_u64(carrier), 16.), (UnitHandle::from_u64(tail), 9.)]
    );
    world.units_mut().get_mut(last).unwrap().rts.mTileX = 6;
    world.units_mut().get_mut(middle).unwrap().rts.mTileY = 7;
    assert_eq!(
        TargetSite::Linked(UnitHandle::from_u64(carrier)).search(
            &world,
            UnitHandle::from_u64(origin),
            UnitHandle::from_u64(tail)
        ),
        (UnitHandle::from_u64(carrier), [0, 7], 1, None)
    );
    let gate = crate::ids::ClassId::new(1);
    let mut class = crate::world::UnitClass::new();
    class.fields.mCategory = CATEGORY_GATE as u32;
    world.unit_classes_mut().insert(gate, class);
    world.units_mut().get_mut(last).unwrap().unit.mUnitClass = Some(gate);
    assert_eq!(
        TargetSite::Linked(UnitHandle::from_u64(tail)).search(
            &world,
            UnitHandle::from_u64(origin),
            UnitHandle::from_u64(tail)
        ),
        (UnitHandle::from_u64(tail), [6, 0], 1, None)
    );
    world.units_mut().get_mut(middle).unwrap().physical_model.location.m[0][3] = 2.;
    assert_eq!(
        TargetSite::Linked(UnitHandle::from_u64(tail)).search(
            &world,
            UnitHandle::from_u64(origin),
            UnitHandle::from_u64(tail)
        ),
        (UnitHandle::from_u64(carrier), [0, 7], 1, None)
    );
    world.units_mut().remove(first).unwrap();
    world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    let unit = world.units().get(last).unwrap();
    assert_eq!(crate::units::cu_inline::outermost_carrier(world.units(), unit).as_handle(), tail);
}

#[test]
fn adaptation_restores_the_recipient_even_if_the_source_loses_its_owner() {
    let mut world = crate::World::new();
    let owner = crate::ids::PlayerId::new(1).unwrap();
    let mut player = Box::new(crate::world::Player::new());
    player.names.mName = crate::wide_text::WideText::from_bytes(b"after");
    player.objects.mColor.red = 0.25;
    let recipient = world.name_player(&mut player);
    world.set_player(owner, player);
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.mPlayer = Some(owner);
    let (id, handle) = world.units_mut().insert(unit, false);
    let grant = AdaptationGrant { source: UnitHandle::from_u64(handle), player: Some(recipient), points: 42 };
    let (colour, name) =
        grant.sender(&crate::units::step::UnitStep::new(&mut world, handle, false), Some(recipient)).unwrap();
    assert_eq!((colour[0], name), (0.25, b"after".to_vec()));
    assert!(grant.sender(&crate::units::step::UnitStep::new(&mut world, handle, false), None).is_none());
    let kind = Acquisition::Upgrade(1);
    let (acquired, ready) = grant.advance(&mut world, kind, None).unwrap();
    assert!(ready.is_some());
    assert_eq!(acquired, Acquired::Unknown);
    let civ = &mut world.player_mut(owner).unwrap().civilization;
    assert_eq!(civ.mPurchasedUpgrades.as_slice(), &[1]);
    // A nested effect can change the budget and remove the source owner.
    civ.mUnchanged = true;
    civ.mAvailablePoints = 19;
    world.units_mut().get_mut(id).unwrap().rts.mPlayer = None;
    assert!(grant.advance(&mut world, kind, Some((acquired, true))).is_none());
    assert!(!world.player(owner).unwrap().civilization.mUnchanged);
    assert_eq!(world.player(owner).unwrap().civilization.mAvailablePoints, 42);
    assert!(grant.sender(&crate::units::step::UnitStep::new(&mut world, handle, false), Some(recipient)).is_none());
}

#[test]
fn conversion_preserves_a_staged_recipient_and_the_original_unit_class() {
    use crate::units::player::PlayerQuery;
    use crate::world::{Player, Unit, UnitClass};
    let mut world = crate::World::new();
    let id = crate::ids::ClassId::new(2);
    let mut class = UnitClass::new();
    class.fields.mTechnology = 73;
    world.unit_classes_mut().insert(id, class);
    let mut unit = Box::new(Unit::new(false));
    unit.unit.mUnitClass = Some(id);
    let unit = world.units_mut().insert(unit, false).1;
    let mut recipient = Box::new(Player::new());
    recipient.civilization.mAvailablePoints = 17;
    let staged = world.register_unplaced_player(recipient);
    let (player, purchases, source) = ConversionSource(UnitHandle::from_u64(unit)).read(&world, Some(staged));
    assert_eq!(player, Some(staged));
    assert_eq!(purchases.unwrap().points, 17);
    assert_eq!(source.technology, 73);
    assert_eq!(Producers(source.handle).read(&world, Some(staged)), (73, Vec::new()));
    assert_eq!(Producers(None).read(&world, None), (0, Vec::new()));
}

#[test]
fn conversion_transfers_the_citizen_death_count_and_credits_the_final_owner() {
    use crate::ids::{ClassId, PlayerId};
    use crate::world::{Player, Unit, UnitClass};
    let mut world = crate::World::new();
    let owner = PlayerId::new(1).unwrap();
    let recipient = PlayerId::new(2).unwrap();
    let mut original = Box::new(Player::new());
    original.stats_store.set(14, 3, 0, 0);
    world.set_player(owner, original);
    world.set_player(recipient, Box::new(Player::new()));
    let destination = world.player_handle(recipient);
    let mut class = UnitClass::new();
    class.fields.mCategory = 6;
    class.fields.mUnitType = 42;
    let class_id = ClassId::new(2);
    world.unit_classes_mut().insert(class_id, class);
    let mut unit = Box::new(Unit::new(true));
    unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    unit.rts.mPlayer = Some(owner);
    unit.unit.mUnitClass = Some(class_id);
    let (_, handle) = world.units_mut().insert(unit, true);
    record_conversion(&mut world, UnitHandle::from_u64(handle), PlayerHandle::from_u64(destination));
    let previous = &world.player(owner).unwrap().stats_store;
    let next = &world.player(recipient).unwrap().stats_store;
    assert_eq!((previous.last(14), previous.last(4)), (2, 1));
    assert_eq!((next.last(14), next.last(5)), (1, 1));
}

#[test]
fn a_copy_without_a_class_override_uses_the_source_class_and_foundation_tile() {
    use crate::ids::ClassId;
    use crate::world::{Unit, UnitClass};
    let mut world = crate::World::new();
    let id = ClassId::new(1);
    world.unit_classes_mut().insert(id, UnitClass::new());
    let mut unit = Box::new(Unit::new(true));
    unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    unit.unit.mUnitClass = Some(id);
    unit.rts.mTileX = 12;
    unit.rts.mTileY = 17;
    unit.complex.mIsFoundation = true;
    let (_, unit) = world.units_mut().insert(unit, true);
    let copy = Creation::copy(&world, &Replacement { unit: UnitHandle::from_u64(unit), player: 3, class: None });
    assert_eq!(
        copy,
        Creation { class: Some(world.class(id).unwrap().as_handle()), tile: [12, 17], player: 3, foundation: true }
    );
}

#[test]
fn farm_assignment_uses_the_owner_only_for_building_and_repair() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().place(60, |p| p.player = PlayerHandle::from_u64(PLAYER)).with_health(60, |v| {
        v.built = true;
        v.maximum = 8;
        v.current = 7;
    });
    work_farm(&mut h, 60, UNIT as u32, sim_world);
    h.vitals.get_mut(&60).unwrap().current = 8;
    work_farm(&mut h, 60, UNIT as u32, sim_world);
    assert_eq!(h.assigned, [(UNIT, 60, Some(PLAYER)), (UNIT, 60, None)]);
    assert_eq!(h.actions, [(UNIT, ACTION_MOVE_TO_REPAIR_SITE), (UNIT, ACTION_MOVE_TO_RESOURCE)]);
    assert_eq!(h.site_reads.get(), 2);
    assert_eq!(h.changed.len(), 2);
}

#[test]
fn attack_decision_follows_the_complex_link_and_rejects_a_retired_goal() {
    use crate::combat::goal_attack::EeCombatAttackGoal;
    use crate::world::{goal::GoalKind, Unit};
    let mut world = crate::World::new();
    let (attacker, unit) = world.units_mut().insert(Box::new(Unit::new(true)), true);
    let (piece, target) = world.units_mut().insert(Box::new(Unit::new(true)), true);
    let (root, complex) = world.units_mut().insert(Box::new(Unit::new(true)), true);
    let id = world.goals_mut().alloc(crate::unit_ids::EEUnitGoalKind::kGoalAttackUnit as u8, false, 0);
    world.goals_mut().set_kind_state(
        id,
        GoalKind::AttackUnit(EeCombatAttackGoal { target: UnitHandle::from_u64(target), ..Default::default() }),
    );
    world.units_mut().get_mut(attacker).unwrap().complex.mActiveGoal = Some(id);
    world.units_mut().get_mut(piece).unwrap().unit.mComplexUnit = Some(root);
    assert_eq!(world.attack_goal(UnitHandle::from_u64(unit)), Some(id));
    assert_eq!(world.attack_target(Some(id)), UnitHandle::from_u64(complex));
    world.goals_mut().remove(id);
    assert_eq!(world.attack_goal(UnitHandle::from_u64(unit)), None);
    assert_eq!(world.attack_target(Some(id)), None);
}

#[test]
fn group_transfer_skips_foreign_owners_and_resumes_after_each_matching_slot() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().place(UNIT, |p| p.player = PlayerHandle::from_u64(PLAYER));
    h.groups.insert(1, vec![UNIT]);
    h.groups.insert(19, vec![UNIT]);
    transfer_groups(&mut h, UnitHandle::from_u64(UNIT), Some(UnitHandle::from_u64(NEW_UNIT)), sim_world);
    assert!(h.visited.borrow().is_empty());
    h = h.place(NEW_UNIT, |p| p.player = PlayerHandle::from_u64(PLAYER));
    transfer_groups(&mut h, UnitHandle::from_u64(UNIT), Some(UnitHandle::from_u64(NEW_UNIT)), sim_world);
    assert_eq!(h.site_reads.get(), 3);
    assert_eq!(*h.visited.borrow(), (0..20).collect::<Vec<_>>());
    assert_eq!(h.groups[&1], [UNIT, NEW_UNIT]);
    assert_eq!(h.groups[&19], [UNIT, NEW_UNIT]);
}

#[test]
fn refused_adaptation_yields_only_for_pending_outputs() {
    let mut world = crate::World::new();
    let grant = AdaptationGrant { source: None, player: None, points: 42 };
    let kind = Acquisition::Upgrade(1);
    assert!(grant.advance(&mut world, kind, None).is_none());
    world.announce_result(false, vec![]);
    let (acquired, ready) = grant.advance(&mut world, kind, None).unwrap();
    assert!(ready.is_none());
    assert!(grant.advance(&mut world, kind, Some((acquired, false))).is_none());
}
