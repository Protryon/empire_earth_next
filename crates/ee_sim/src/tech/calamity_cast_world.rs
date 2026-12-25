//! A cast reads the map, participants, nearby units and continents from one
//! world. Region searches and placement checks share that same borrow.
use super::calamity_cast::EeCalamityOp as Op;
use super::calamity_cast::*;
use super::calamity_class::{self as cc, ClassKey, ClassSnapshot};
use crate::astar::cm_query::PathRegion;
use crate::ids::CalamityId;
use crate::ids::{CalamityClassHandle, ClassId, UnitHandle};
use crate::tech_consts::EEAreaEffectKind;
use crate::units::rec;
use crate::world::{Map, Unit, WorldView};
use crate::World;
use ee_data::known;
use std::sync::atomic::Ordering;

fn area_on_map(map: &Map, x: u32, y: u32, radius: u32) -> bool {
    let diagonal = (f64::from(radius.wrapping_mul(radius)) * 2.0).sqrt() as f32;
    let r = ee_base::math::um::floor_unsigned(diagonal + 0.5) as u32;
    let has = |x: u32, y: u32| map.tile(x.into(), y.into()).is_some();
    has(x.wrapping_sub(r), y) && has(x.wrapping_add(r), y) && has(x, y.wrapping_sub(r)) && has(x, y.wrapping_add(r))
}

fn unit_type(w: &World, u: &Unit) -> ClassId {
    u.unit.unit_class.and_then(|id| w.class(id)).map(|c| c.fields.unit_type).unwrap_or_default()
}

fn target_facts(w: &World, caster: Option<&Unit>, target: &Unit, set: u32) -> TargetFacts {
    let cx = target.unit.complex_unit.and_then(|id| w.units().get(id)).map(|unit| &unit.complex);
    let ty = unit_type(w, target);
    let player = |unit: &Unit| unit.rts.player.and_then(|id| w.player(id));
    TargetFacts {
        on_map: target.rts.tile_node.is_some(),
        is_caster: caster.is_some_and(|unit| std::ptr::eq(unit, target)),
        same_player: caster.is_some_and(|unit| unit.rts.player == target.rts.player),
        enemy: caster
            .and_then(player)
            .zip(player(target))
            .is_some_and(|(from, to)| from.saved.enemies[to.player_id().index()] != 0),
        in_set: crate::app::unit_sets::contains_in(w, set as usize, ty),
        foundation: cx.is_some_and(|cx| cx.is_foundation),
        built: cx.is_some_and(|cx| cx.is_built),
        disabled: cx.is_some_and(|cx| cx.is_disabled),
        volcano: ty == known::unit::VOLCANO,
    }
}

#[must_use]
pub struct Cast<'a> {
    world: &'a World,
    immunity: super::area_records::AreaSearch,
    class: ClassSnapshot,
    caster: Option<UnitHandle>,
    #[cfg(not(test))]
    player: Option<crate::ids::PlayerHandle>,
    player_index: i32,
    player_id: usize,
    sees_all: bool,
    radio_man: bool,
    hit_points: i32,
    power: i32,
    target_found: bool,
    target: TargetFacts,
    sphere: f32,
    tile_size: i32,
    ids: [u32; 2],
    near: Vec<UnitHandle>,
}

impl<'a> Cast<'a> {
    pub(crate) fn read(
        w: &'a World,
        class: ClassSnapshot,
        caster: Option<UnitHandle>,
        target: Option<UnitHandle>,
        lookup: bool,
    ) -> Self {
        let unit = rec::unit_in(w, caster);
        let player_id = unit.and_then(|u| u.rts.player);
        let player = player_id.and_then(|id| w.player_key(id));
        let owner = player_id.and_then(|id| w.player(id));
        let player_index = WorldView::from_world(w)
            .and_then(|view| {
                (0..view.num_players() as usize).rev().find(|&i| view.player(i).map(|p| p.key()) == player)
            })
            .map_or(-1, |i| i as i32);
        let direct = rec::unit_in(w, target);
        let ids = [unit, direct].map(|u| u.map_or(u32::MAX, |u| u.rts.unit_id));
        let resolved = if lookup { rec::unit_in(w, super::calamity_record::cast_unit(w, ids[1])) } else { direct };
        let placed = class.unit_class.and_then(|id| w.class(id));
        Self {
            world: w,
            immunity: if class.cast.blocked_by_immunity {
                let source = if caster.is_none() { 0 } else { player_index as u32 };
                w.area_effects.search_in(
                    w,
                    super::area_records::Search::Immunity(EEAreaEffectKind::kAreaEffectCalamityImmunity),
                    source,
                    None,
                )
            } else {
                Default::default()
            },
            class,
            caster,
            #[cfg(not(test))]
            player: if caster.is_none() {
                crate::ids::PlayerId::new(0).and_then(|id| w.player_key(id))
            } else {
                player
            },
            player_index,
            player_id: owner.map_or(0, |p| p.player_id().index()),
            sees_all: owner.is_some_and(|p| p.rts.sees_all),
            radio_man: unit.is_some_and(|u| unit_type(w, u) == known::unit::INF10_RADIO_MAN),
            hit_points: unit.map_or(0, |u| u.unit.hit_points),
            power: unit
                .and_then(|u| u.unit.complex_unit)
                .and_then(|id| w.units().get(id))
                .map_or(0, |cx| cx.complex.power),
            target_found: resolved.is_some(),
            target: resolved.map_or(TargetFacts::default(), |t| target_facts(w, unit, t, class.unit_set)),
            sphere: placed.map_or(0.0, |c| c.fields.inner_collision_sphere),
            tile_size: placed.map_or(0, |c| c.fields.tile_size),
            ids,
            near: Vec::new(),
        }
    }

    pub(crate) fn valid_target(&mut self) -> bool {
        // Fire and plague use the contagion functor's unit set.
        if self.class.kind.is_some_and(cc::targets_by_functor) {
            return self.target.in_set;
        }
        let cast = self.class.cast;
        valid_target(self, &cast)
    }

    pub(crate) fn location(&mut self, x: u32, y: u32) -> bool {
        let cast = EeCalamityCast { x, y, has_caster: self.caster.is_some(), ..self.class.cast };
        valid_location(self, &cast)
    }
}

impl CastQueries for Cast<'_> {
    fn query(&mut self, c: &EeCalamityCall) -> EeCalamityReply {
        let mut out = EeCalamityReply::default();
        let (x, y) = (c.index as u32, c.index2 as u32);
        match c.op {
            Op::CasterPlayerIndex => out.value = self.player_index,
            Op::CasterHitPoints => out.value = self.hit_points,
            Op::CasterPower => out.value = self.power,
            Op::TileExists | Op::TileVisible | Op::TerrainType | Op::TileBlocked => {
                if let Some(tile) = self.world.map().and_then(|map| map.tile(x.into(), y.into())) {
                    out.ok = match c.op {
                        Op::TileVisible => self.sees_all || tile.visibility(self.player_id) > 0,
                        Op::TileBlocked => tile.height() < 0.0,
                        Op::TerrainType => {
                            out.value = tile.terrain_type().raw();
                            true
                        }
                        _ => true,
                    };
                }
            }
            Op::AreaEffect => {
                out.ok = self
                    .immunity
                    .find_in(self.world, ee_base::math::types::Ge2DPoint { x: c.index as f32, y: c.index2 as f32 })
                    .is_some();
            }
            Op::TargetLookup => out.ok = self.target_found,
            Op::ValidLocation => out.ok = self.location(x, y),
            Op::ValidTarget => out.ok = self.valid_target(),
            Op::TargetView => out.target = self.target,
            Op::AreaOnMap => out.ok = self.world.map().is_some_and(|m| area_on_map(m, x, y, c.value as u32)),
            Op::ValidTile => out.ok = self.world.map().is_some_and(|m| m.terrain.is_valid_tile(x, y)),
            Op::SpaceMap => out.ok = self.world.map().is_some_and(|m| m.terrain.is_space_map()),
            Op::CasterContinent | Op::TileContinent => {
                let world = self.world;
                use crate::astar::{cm_queries::unit_facts_in, continent_grid::TilePoint};
                let manager = world.continent_record.as_deref().expect("the continent manager's record is registered");
                let tile = if c.op == Op::CasterContinent {
                    unit_facts_in(world, self.caster).tile
                } else {
                    TilePoint { x: c.index, y: c.index2 }
                };
                out.value = manager.region_id_in(world, tile, PathRegion::Surface).into();
            }
            Op::InnerSphere => out.x = self.sphere,
            #[cfg(not(test))]
            Op::UnitsNear => {
                use crate::units::uu_ffi::{collect_matching, RegionFilter};
                let center = [c.x, c.y, c.z];
                let mut near = Vec::new();
                collect_matching(
                    self.world,
                    crate::units::uu_reads::near_rect(center, c.w),
                    RegionFilter::Near(center, c.w),
                    &mut near,
                );
                self.near = near;
                out.id = self.near.len() as u32;
                out.value = out.id as i32;
            }
            Op::NearStorm => {
                out.ok = rec::unit_in(self.world, self.near[c.index as usize]).is_some_and(|u| {
                    u.unit.hit_points > 0
                        && [known::unit::HURRICANE, known::unit::ANTI_MATTER_STORM].contains(&unit_type(self.world, u))
                });
            }
            Op::TileSize => out.value = self.tile_size,
            Op::EdgeTile => {
                out.ok =
                    self.world.map().is_some_and(|m| crate::terrain::ground::is_edge_tile(&m.rts, c.index, c.index2))
            }
            #[cfg(not(test))]
            Op::TileUnblocked => {
                let tile = self.world.map().and_then(|m| m.tile(x.into(), y.into())?.key());
                out.ok = crate::units::uu_ffi::is_tile_unblocked_in_world(
                    self.world,
                    (self.player, tile),
                    self.class.unit_class.unwrap_or_default(),
                );
            }
            Op::CasterIsRadioMan => out.ok = self.radio_man,
            Op::TileFree => out.ok = crate::units::uc_rest::tile_free_in_world(self.world, [c.index, c.index2]),
            #[cfg(test)]
            Op::UnitsNear | Op::TileUnblocked => unreachable!("unexpected cast operation {:?}", c.op),
        }
        out
    }
}

impl<'a> Cast<'a> {
    /// Both the class and all subsequent queries belong to this world.
    pub fn prepare(
        world: &'a World,
        class: Option<CalamityClassHandle>,
        [caster, target]: [Option<UnitHandle>; 2],
    ) -> Option<Self> {
        let class = world.calamity_classes.class(ClassKey::Handle(class))?;
        Some(Self::read(world, class, caster, target, true))
    }

    /// Ask only what every class asks (the caster, its power, the tile), not this class's rule for a target or a place.
    pub(crate) fn of_any_class(mut self) -> Self {
        self.class.cast.mode = EeCalamityCastMode::Base;
        self
    }

    pub fn check(mut self, at: &[f32; 3], [x, y]: [u32; 2], check: bool) -> CastDecision {
        let outermost = self.world.shared.environment.calamities.cast_depth.fetch_add(1, Ordering::Relaxed) == 0;
        let args = EeCalamityCast { x, y, check, has_caster: self.caster.is_some(), ..self.class.cast };
        let result = can_cast_at(&mut self, &args);
        let recording = &self.world.shared.recording;
        if outermost && recording.active() {
            let r = CastRecord::Direct.bytes(cc::kind_number(self.class.kind), self.ids, at, &args, result);
            recording.commit(super::capture_rec::tag(b"CCAS"), &r.0);
        }
        self.world.shared.environment.calamities.cast_depth.fetch_sub(1, Ordering::Relaxed);
        result
    }
}

/// CCAS uses the same payload for a direct check and its sweep record.
/// Keep the point separate from the tile to preserve the original float bits.
enum CastRecord {
    Direct,
    Sweep,
}

impl CastRecord {
    fn bytes(
        self,
        class: i32,
        ids: [u32; 2],
        at: &[f32; 3],
        args: &EeCalamityCast,
        result: CastDecision,
    ) -> super::capture_rec::Bytes {
        let mut r = super::capture_rec::Bytes::default();
        r.i32(match self {
            Self::Direct => 0,
            Self::Sweep => 1,
        })
        .i32(class.into())
        .u32(ids[0]);
        for v in at {
            r.f32(*v);
        }
        r.u32(args.x).u32(args.y).u32(args.check.into()).u32(ids[1]).i32(result.number().into());
        r
    }
}

#[derive(Clone, Copy)]
struct Participant {
    unit: UnitHandle,
    complex: Option<UnitHandle>,
    tile: [i32; 2],
}

fn living_units(world: &World, first: Option<UnitHandle>) -> impl Iterator<Item = &Unit> {
    std::iter::successors(rec::unit_in(world, first), move |u| world.units().get(u.rts.next?))
        .filter(|u| u.unit.complex_unit.is_some() && u.unit.hit_points > 0)
}

fn participants(world: &World, first: Option<UnitHandle>) -> [Option<Participant>; 4] {
    let mut living = living_units(world, first).filter_map(|u| {
        Some(Participant {
            unit: u.key()?,
            complex: u.unit.complex_unit.and_then(|id| world.units().key_of(id)),
            tile: u.rts.tile_or_far(),
        })
    });
    std::array::from_fn(|_| living.next())
}

struct Probe {
    units: [Option<UnitHandle>; 2],
    tile: [i32; 2],
    check: bool,
}

impl Probe {
    fn run(self, world: &World, class: &ClassSnapshot, recording: &crate::app::capture::Recording) {
        let [caster, target] = self.units;
        let [x, y] = self.tile;
        let at = [x as f32 + 0.5, y as f32 + 0.5, 0.0];
        let coords = self.tile.map(|v| v as u32);
        let result = Cast::prepare(world, class.handle, [caster, target])
            .map_or(CastDecision::Refused, |cast| cast.check(&at, coords, self.check));
        // Cast::check emits the direct record first, including for nature.
        let ids = self.units.map(|u| rec::unit_in(world, u).map_or(u32::MAX, |u| u.rts.unit_id));
        let args = EeCalamityCast { x: coords[0], y: coords[1], check: self.check, ..class.cast };
        let r = CastRecord::Sweep.bytes(cc::kind_number(class.kind), ids, &at, &args, result);
        recording.commit(super::capture_rec::tag(b"CCAS"), &r.0);
    }
}

/// Each player casts at six points with four targets. Repeat the first
/// two enemy checks without cost checks and probe nature for global classes.
fn probes(
    size: i32,
    own: [Option<Participant>; 4],
    other: [Option<Participant>; 4],
    global: bool,
    mut visit: impl FnMut(Probe),
) {
    let Some(caster) = own[0] else { return };
    let center = [size / 2, size / 2];
    let [x, y] = caster.tile;
    let points = [
        caster.tile,
        other[0].map_or(center, |u| u.tile),
        center,
        [x + 3, y - 2],
        other[3].map_or([1, size / 2], |u| u.tile),
        [size + 5, size + 5],
    ];
    let targets = [None, other[0], own[0], own[1]].map(|u| u.map(|v| v.unit));
    for (i, tile) in points.into_iter().enumerate() {
        for (t, target) in targets.into_iter().enumerate() {
            let units = [caster.complex, target];
            visit(Probe { units, tile, check: true });
            if t == 1 && i < 2 {
                visit(Probe { units, tile, check: false });
            }
            if t == 0 && global {
                visit(Probe { units: [None, None], tile, check: true });
            }
        }
    }
}

/// The five-minute CCAS sweep follows the published roster, which can
/// differ from the installed slots during loading.
pub fn capture_sweep(world: &World) {
    let db = &world.calamity_classes;
    let recording = &world.shared.environment.calamities.recording;
    if !db.loaded() {
        return;
    }
    let Some(view) = WorldView::from_world(world) else { return };
    let Some(map) = view.map() else { return };
    let size = map.size() as i32;
    let players: Vec<_> = (1..view.num_players() as usize)
        .map(|p| view.player(p).map(|pl| participants(world, pl.player().objects.first_unit)))
        .collect();
    for id in db.ids() {
        let Some(class) = db.class(ClassKey::Index(id)).filter(|c| c.handle.is_some()) else { continue };
        let global = class.kind.map(cc::target_kind) == Some(cc::TargetKind::Global);
        for (player, other) in players.iter().zip(players.iter().cycle().skip(1)) {
            if let (Some(own), Some(other)) = (player, other) {
                probes(size, *own, *other, global, |probe| probe.run(world, &class, recording));
            }
        }
    }
}

/// EE-SIM schedules one scripted cast sweep every five game minutes.
/// Only the driver and explicit replays of its --calamities runs use this
/// clock. The orders are absent from the recorded command batches.
pub struct CastSchedule {
    completed: Option<i32>,
}

impl CastSchedule {
    pub fn new_game() -> Self {
        Self { completed: Some(0) }
    }

    /// A load aligns on the first advancing batch. A sweep that was
    /// already due at that boundary belongs to the source run.
    pub fn loaded_game() -> Self {
        Self { completed: None }
    }

    /// Once per advancing batch, after the checksum. At most one sweep
    /// runs at a time even if a large step crossed several boundaries.
    pub fn after_tick(&mut self, elapsed_ms: i32) -> Option<CastSweep> {
        const INTERVAL_MS: i32 = 300_000;
        let due = elapsed_ms.max(0) / INTERVAL_MS;
        let completed = self.completed.get_or_insert(due);
        if *completed >= due {
            return None;
        }
        let orders = CastSweep::new(*completed);
        *completed += 1;
        Some(orders)
    }
}

/// The active --calamities exercise begins at slot two, unlike the
/// five-minute checks. Preserve the initial slot count and class order,
/// but resolve both live units again after every Start callback.
pub struct CastSweep {
    first_call: bool,
    rows: std::iter::StepBy<std::ops::Range<u16>>,
    count: Option<usize>,
    class: CalamityId,
    kind: Option<cc::TargetKind>,
    slots: std::ops::Range<usize>,
}

impl CastSweep {
    pub fn new(sweep_index: i32) -> Self {
        let first = (sweep_index % 8) as u16;
        Self {
            first_call: sweep_index == 0,
            rows: (first..64).step_by(8),
            count: None,
            class: CalamityId::new(0),
            kind: None,
            slots: 0..0,
        }
    }

    /// The capture driver records the class table only at call zero.
    pub fn is_first(&self) -> bool {
        self.first_call
    }

    fn next(&mut self, world: &World) -> Option<super::calamity_record::CastOrder> {
        use super::calamity_record::{CastOrder, CastTarget};
        // A standalone replay has the same installed seats without the
        // game's published header. Keep gaps in the slot order in both cases.
        let view = WorldView::from_world(world);
        let n = *self.count.get_or_insert_with(|| match view {
            Some(view) => view.num_players() as usize,
            None => world.players().last().map_or(0, |(id, _)| id.index() + 1),
        });
        let seat = |slot| match view {
            Some(view) => view.player(slot),
            None => {
                world.player(crate::ids::PlayerId::from_index(slot)?).map(crate::world::view::PlayerView::from_player)
            }
        };
        let living = |slot| living_units(world, seat(slot)?.player().objects.first_unit).next();
        loop {
            for p in self.slots.by_ref() {
                let next = if p + 1 < n { p + 1 } else { 2 };
                let (Some(player), Some(caster), Some(target)) = (seat(p), living(p), living(next)) else {
                    continue;
                };
                let target = match self.kind {
                    Some(cc::TargetKind::Unit) => CastTarget::Unit(target.rts.unit_id),
                    Some(cc::TargetKind::Location) => {
                        let [x, y] = target.rts.tile_or_far();
                        CastTarget::Location(x, y)
                    }
                    Some(cc::TargetKind::Global) => CastTarget::Global,
                    None => continue,
                };
                return Some(CastOrder { class: self.class, caster: caster.rts.unit_id, player: player.id(), target });
            }
            let id = CalamityId::new(self.rows.next()?);
            let Some(class) = world.calamity_classes.class(ClassKey::Index(id)).filter(|c| c.handle.is_some()) else {
                continue;
            };
            self.class = id;
            self.kind = class.kind.map(cc::target_kind);
            self.slots = 2..n;
        }
    }

    /// Return None only when the sweep is exhausted. Finish each admission
    /// outside this borrow since rejected orders can also emit capture records.
    pub fn advance(&mut self, world: &mut World) -> Option<super::calamity_record::CastAdmission> {
        let order = self.next(world)?;
        Some(order.issue(world))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game_ids::EECalamityEnum as Calamity;

    #[test]
    fn scripted_casts_use_the_completed_batch_clock_and_skip_past_orders_on_load() {
        let mut start = CastSchedule::new_game();
        assert!(start.after_tick(299_999).is_none());
        let initial = start.after_tick(300_000).unwrap();
        assert!(initial.is_first());
        assert_eq!(initial.rows.collect::<Vec<_>>(), [0, 8, 16, 24, 32, 40, 48, 56]);
        assert!(start.after_tick(300_001).is_none());
        assert_eq!(start.after_tick(900_000).unwrap().rows.next(), Some(1));
        assert_eq!(start.after_tick(900_001).unwrap().rows.next(), Some(2));
        assert!(start.after_tick(900_002).is_none());
        let mut restored = CastSchedule::loaded_game();
        assert!(restored.after_tick(2_400_000).is_none());
        assert!(restored.after_tick(2_699_999).is_none());
        let mut next = restored.after_tick(2_700_000).unwrap();
        assert!(!next.is_first());
        assert_eq!(next.rows.next(), Some(0));
        assert!(restored.after_tick(2_700_000).is_none());
    }

    #[test]
    fn sweep_keeps_linked_caster_and_target_distinct_and_repeats_checks_in_place() {
        let caster = Participant { unit: UnitHandle::fixture(3), complex: Some(UnitHandle::fixture(4)), tile: [2, 1] };
        let enemy = Participant { unit: UnitHandle::fixture(7), complex: Some(UnitHandle::fixture(8)), tile: [8, 9] };
        let mut checks = Vec::new();
        probes(40, [Some(caster), None, None, None], [Some(enemy), None, None, None], true, |p| {
            checks.push((p.units, p.tile, p.check))
        });
        assert_eq!(checks.len(), 32);
        let unit = |tag| Some(UnitHandle::fixture(tag));
        assert_eq!(checks[0], ([unit(4), None], [2, 1], true));
        assert_eq!(checks[1], ([None, None], [2, 1], true));
        assert_eq!(checks[2], ([unit(4), unit(7)], [2, 1], true));
        assert_eq!(checks[3], ([unit(4), unit(7)], [2, 1], false));
        assert_eq!(checks[4], ([unit(4), unit(3)], [2, 1], true));
        assert_eq!(checks[9], ([unit(4), unit(7)], [8, 9], false));
        assert_eq!(checks[17], ([unit(4), None], [5, -1], true));
        assert_eq!(checks[22], ([unit(4), None], [1, 20], true));
        assert_eq!(checks[31], ([unit(4), None], [45, 45], true));
    }

    #[test]
    fn sweep_writes_direct_then_sweep_with_the_same_signed_tile_and_missing_ids() {
        use crate::app::capture::{record_bytes, tests::recorded_on};
        let mut world = World::new();
        let fields = cc::EeCalamityClassFields { class_enum: Some(Calamity::kCalamityCloaking), ..Default::default() };
        let class = ClassSnapshot::read(Some(CalamityClassHandle::fixture(8)), &fields);
        let db = &world.shared.environment.calamities;
        world.calamity_classes.replace_classes(vec![Some(class)]);
        let bytes = recorded_on("CCAS", world.shared.recording.clone(), |_| {
            Probe { tile: [4, -2], units: [None, None], check: true }.run(&world, &class, &db.recording);
        });
        let expected = [0, 1].map(|record| {
            let words = [
                record,
                Calamity::kCalamityCloaking as u32,
                u32::MAX,
                4.5f32.to_bits(),
                (-1.5f32).to_bits(),
                0,
                4,
                (-2i32) as u32,
                1,
                u32::MAX,
                0,
            ];
            record_bytes(
                u32::from_le_bytes(*b"CCAS"),
                &words.into_iter().flat_map(u32::to_le_bytes).collect::<Vec<_>>(),
            )
        });
        assert_eq!(bytes, expected.concat());
    }

    #[test]
    fn cast_sweep_wraps_at_slot_two_and_rereads_surviving_units() {
        use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, Player};
        let mut world = World::new();
        let mut header = FakeWorld::default();
        header.rts.num_players = 4;
        let (first, h) = world.units_mut().insert(Box::new(Unit::new(true)), false);
        let (second, h2) = world.units_mut().insert(Box::new(Unit::new(true)), false);
        for (slot, id, handle) in [(2, first, h), (3, second, h2)] {
            let unit = world.units_mut().get_mut(id).unwrap();
            unit.rts.unit_id = slot as u32 + 40;
            unit.unit.hit_points = 10;
            unit.unit.complex_unit = Some(id);
            let mut player = Box::new(Player::new());
            player.rts.player_id = crate::ids::PlayerId::from_index(slot).unwrap();
            player.objects.first_unit = Some(handle);
            header.rts.players[slot] = Some(world.name_player(&mut player));
            world.set_player(crate::ids::PlayerId::new(slot as u8).unwrap(), player);
        }
        let fields = cc::EeCalamityClassFields { class_enum: Some(Calamity::kCalamityCloaking), ..Default::default() };
        let class = ClassSnapshot::read(Some(CalamityClassHandle::fixture(8)), &fields);
        let env = world.shared.environment.clone();
        let db = &env.calamities;
        world.calamity_classes.replace_classes(vec![None, Some(class)]);
        // Native replay keeps the player slots without publishing a game
        // header. It must wrap at the same slot, even with gaps before it.
        let mut replay = CastSweep::new(9);
        assert_eq!(replay.next(&world).unwrap().caster, 42);
        assert_eq!(replay.next(&world).unwrap().caster, 43);
        assert!(replay.next(&world).is_none());
        GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
        assert!(CastSweep::new(0).next(&world).is_none());
        let mut sweep = CastSweep::new(9);
        let first_order = sweep.next(&world).unwrap();
        assert_eq!((first_order.caster, first_order.player, first_order.class), (42, 2, CalamityId::new(1)));
        world.units_mut().get_mut(second).unwrap().rts.unit_id = 55;
        assert_eq!(sweep.next(&world).unwrap().caster, 55);
        assert!(sweep.next(&world).is_none());

        // Without a map neither volcano can resolve its location. A refusal
        // for the first player must still let the next player attempt a cast.
        let fields = cc::EeCalamityClassFields { class_enum: Some(Calamity::kCalamityVolcano), ..Default::default() };
        world
            .calamity_classes
            .replace_classes(vec![None, Some(ClassSnapshot::read(Some(CalamityClassHandle::fixture(8)), &fields))]);
        let mut sweep = CastSweep::new(9);
        for _ in 0..2 {
            assert!(!sweep.advance(&mut world).expect("attempt for a living caster").accepted());
        }
        assert!(sweep.advance(&mut world).is_none());
    }

    #[test]
    fn diagonal_extent_requires_all_four_tiles_and_rejects_wrapped_edges() {
        let mut map = Map::new(1.0);
        map.rts.size = 7;
        map.reserve_tiles(4);
        map.reset_grid(49);
        for (i, (x, y)) in [(3, 0), (3, 6), (0, 3), (6, 3)].into_iter().enumerate() {
            map.set_grid_slot(x, y, Some(i as u32));
        }
        assert!(area_on_map(&map, 3, 3, 2));
        assert!(!area_on_map(&map, 0, 3, 2));
        map.set_grid_slot(3, 6, None);
        assert!(!area_on_map(&map, 3, 3, 2));
    }

    #[test]
    fn resolved_cast_keeps_placement_fields_and_target_state() {
        let mut world = World::new();
        let (id, h) = world.units_mut().insert(Box::new(Unit::new(true)), false);
        let t = world.units_mut().get_mut(id).unwrap();
        t.rts.unit_id = 43;
        t.unit.complex_unit = Some(id);
        t.complex.power = 48;
        t.complex.is_built = true;
        t.complex.is_disabled = true;
        let fields = cc::EeCalamityClassFields {
            class_enum: Some(Calamity::kCalamityHurricane),
            area: 7,
            over_water: true,
            is_blocked_by_immunity: true,
            cost: 49,
            ..Default::default()
        };
        let class = ClassSnapshot::read(Some(CalamityClassHandle::fixture(15)), &fields);
        let other = World::new();
        let map = world.install_map(Box::new(Map::new(1.0)));
        let host = Cast::read(&world, class, Some(h), Some(h), false);
        let other_cast = Cast::read(&other, class, None, None, false);
        assert_eq!(host.world.map().and_then(Map::key), Some(map));
        assert!(other_cast.world.map().is_none());
        assert_eq!(host.ids, [43, 43]);
        assert_eq!(host.power, 48);
        let args = EeCalamityCast { x: 10, y: 21, check: true, ..class.cast };
        let expected = [
            0u32,
            Calamity::kCalamityHurricane as u32,
            43,
            10.5f32.to_bits(),
            21.125f32.to_bits(),
            (-0.0f32).to_bits(),
            10,
            21,
            1,
            43,
            2,
        ];
        assert_eq!(
            CastRecord::Direct
                .bytes(cc::kind_number(host.class.kind), host.ids, &[10.5, 21.125, -0.0], &args, CastDecision::Immune)
                .0,
            expected.into_iter().flat_map(u32::to_le_bytes).collect::<Vec<_>>()
        );
        assert!(host.target.is_caster && host.target.built && host.target.disabled);
        assert_eq!(class.cast.mode, EeCalamityCastMode::Location);
        assert!(class.cast.over_water && class.cast.blocked_by_immunity);
        assert_eq!((class.cast.area, class.cast.cost), (7, 49));
    }
}
