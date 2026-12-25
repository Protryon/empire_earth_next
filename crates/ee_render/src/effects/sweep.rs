//! TEST ONLY (EE-SIM --effect-sweep; tools/sim_capture.py --profile effects): the effects' sweep. No gate game makes most effect kinds, so when the
//! game ends this makes each kind of [`SWEEP`] in the game's world, through each entry point that makes it, from the
//! first two graphic effects of the kind (0x43 and 0x44 have none in the data: they borrow the first blast wave's and
//! teleport's, their kind set for the creation only), on the newest unit on the map of the first player with one (A)
//! and of the next (B; A's own when none): on A, at A's position, from A to B, from A to B's position, between the two
//! positions, at A's location (a transformation) or along the line from A's position to B's; the weapon-point kinds on
//! the armed unit. Then three manager updates, the effect saved, a load-time effect of its kind loaded from those
//! bytes, its pointers repaired and saved again (the copy is left out of the manager: its resources released, the
//! object kept), forty updates more and the effect destroyed. EFSW holds one record per case: the kind, the graphic
//! effect's row, the entry, the creation's result, whether it made an effect, whether the effect lived to its save, the
//! load's and repair's results and the length and FNV-1a 64 of both saves, then the first save's bytes. Only EFSW,
//! EFST and EFMU are written, and no other thread's records while it runs.

// the C longs' widths differ by platform (a cast to the same type on Windows)

use crate::effects::reads::{self, EffectScope, Gobj, GraphicEffectId};
use crate::effects::state::{OpResult, SaveVersion, Stop};
use ee_base::math::types::{Ge3DLine, Ge3DPoint, GeTransformation, GeVector};
use ee_sim::ids::UnitHandle;
use ee_sim::world::view::{PlayerSlots, PlayerUnitScan};
use ee_sim::world::UnitView;

use crate::effects::effect::{self as obj};
use crate::effects::live_effects::{self as mgr, EffectArgs, EffectManager, EFMU, EFST};
use crate::effects::world;
use ee_sim::world::effect_store::EffectEntry;

use ee_sim::world::graphic_effects::GraphicKind;

const EFSW: u32 = mgr::tag(b"EFSW");

#[derive(Clone, Copy)]
enum Entry {
    OnUnit,
    AtPoint,
    BetweenUnits,
    UnitToPoint,
    BetweenPoints,
    Transformation,
    Line,
}

/// One case: the kind made through `entry` from the graphic effects of its own kind or the kind it `borrows`, on the
/// armed unit when `armed`.
#[derive(Clone, Copy)]
struct Case {
    kind: GraphicKind,
    entry: Entry,
    borrows: Option<GraphicKind>,
    armed: bool,
}

impl Case {
    const fn new(kind: GraphicKind, entry: Entry) -> Self {
        Self { kind, entry, borrows: None, armed: false }
    }
    const fn borrowing(self, kind: GraphicKind) -> Self {
        Self { borrows: Some(kind), ..self }
    }
    const fn armed(self) -> Self {
        Self { armed: true, ..self }
    }
    /// The kind whose graphic effects the case is made from.
    fn source(self) -> GraphicKind {
        self.borrows.unwrap_or(self.kind)
    }
}

use Entry::*;

/// The swept cases, in the capture's order (see tools/sim_capture.py's effects profile).
const SWEEP: &[Case] = &[
    Case::new(GraphicKind::BLAST_WAVE, OnUnit),
    Case::new(GraphicKind::BLAST_WAVE, AtPoint),
    Case::new(GraphicKind::WATER_SPLASH, AtPoint),
    Case::new(GraphicKind::TRACERS, BetweenUnits),
    Case::new(GraphicKind::DISEASE, OnUnit),
    Case::new(GraphicKind::LINEAR_PROJECTILE, BetweenPoints),
    Case::new(GraphicKind::SHELLS, BetweenUnits),
    Case::new(GraphicKind::ADDITIVE_PASS, OnUnit),
    Case::new(GraphicKind::CITIZEN_BEAM, UnitToPoint),
    Case::new(GraphicKind::TELEPORT, OnUnit),
    Case::new(GraphicKind::VIRUS, OnUnit),
    Case::new(GraphicKind::PULSE_CANNON_BALL, UnitToPoint).borrowing(GraphicKind::BLAST_WAVE),
    Case::new(GraphicKind::TIME_WARP, OnUnit).borrowing(GraphicKind::TELEPORT),
    Case::new(GraphicKind::SHIELD, OnUnit),
    Case::new(GraphicKind::SCREEN_FLASH, OnUnit),
    // the other 3D kinds an entry point makes (not 0x39: its first row faults in GetMedia from its SetUp)
    Case::new(GraphicKind::HURRICANE, OnUnit),
    Case::new(GraphicKind::NUCLEAR_EXPLOSION, OnUnit),
    Case::new(GraphicKind::ENERGY_WAVE, OnUnit),
    Case::new(GraphicKind::GOAL, AtPoint),
    Case::new(GraphicKind::ICON, OnUnit),
    Case::new(GraphicKind::ICON, AtPoint),
    Case::new(GraphicKind::TRACER_BEAM, BetweenUnits),
    Case::new(GraphicKind::TRACER_BEAM, UnitToPoint),
    Case::new(GraphicKind::CONFIRMATION, OnUnit),
    Case::new(GraphicKind::CONFIRMATION, UnitToPoint),
    Case::new(GraphicKind::ENERGY_WALL, OnUnit),
    Case::new(GraphicKind::DAMAGE_VENT, OnUnit),
    Case::new(GraphicKind::FARM, OnUnit),
    Case::new(GraphicKind::SMOKE_GENERATOR, OnUnit),
    Case::new(GraphicKind::SMOKE_GENERATOR, AtPoint),
    Case::new(GraphicKind::DAMAGE_SMOKE, OnUnit),
    Case::new(GraphicKind::DESTRUCTION_SMOKE, OnUnit),
    Case::new(GraphicKind::EMITTER, OnUnit),
    Case::new(GraphicKind::EMITTER, AtPoint),
    Case::new(GraphicKind::MULTI_EFFECT, OnUnit),
    Case::new(GraphicKind::MULTI_EFFECT, AtPoint),
    Case::new(GraphicKind::VOLCANO, AtPoint),
    // the 2D kinds (not 0x09, 0x14, 0x30 on an unarmed unit: their start faults without weapon tag points)
    Case::new(GraphicKind::EXHAUST_TRAIL, OnUnit),
    Case::new(GraphicKind::EXPLOSION, OnUnit),
    Case::new(GraphicKind::FIRE, OnUnit),
    Case::new(GraphicKind::IMPACT, OnUnit),
    Case::new(GraphicKind::IMPACT_BLOOD, OnUnit),
    Case::new(GraphicKind::LIGHTNING, OnUnit),
    Case::new(GraphicKind::PLASMA_PULSE, OnUnit),
    Case::new(GraphicKind::LIGHT_GLOW, OnUnit),
    Case::new(GraphicKind::FIRE_TRAIL, OnUnit),
    Case::new(GraphicKind::SQUARE_ICONS, OnUnit),
    Case::new(GraphicKind::CIRCULAR_ICONS, OnUnit),
    Case::new(GraphicKind::SHOCKWAVE, OnUnit),
    Case::new(GraphicKind::PARTICLE_2D, OnUnit),
    Case::new(GraphicKind::PULSE_WAVE, OnUnit),
    Case::new(GraphicKind::IMPACT, AtPoint),
    Case::new(GraphicKind::LIGHTNING, AtPoint),
    Case::new(GraphicKind::SMOKE_PLUME, AtPoint),
    Case::new(GraphicKind::SHOCKWAVE, AtPoint),
    Case::new(GraphicKind::WATER_RIPPLE, AtPoint),
    Case::new(GraphicKind::PARTICLE_2D, AtPoint),
    Case::new(GraphicKind::VORTEX, AtPoint),
    Case::new(GraphicKind::DECAL, AtPoint),
    Case::new(GraphicKind::WINTER_BREATH, BetweenUnits),
    Case::new(GraphicKind::WATER_RIPPLE, Transformation),
    Case::new(GraphicKind::DECAL, Transformation),
    Case::new(GraphicKind::VELOCITY_PARTICLE, Line),
    Case::new(GraphicKind::PARTICLE_2D, Line),
    // the three weapon-point kinds on the armed unit (none: the cases are skipped)
    Case::new(GraphicKind::MUZZLE_FLASH, OnUnit).armed(),
    Case::new(GraphicKind::SMOKE_MUZZLE_BLAST, BetweenUnits).armed(),
    Case::new(GraphicKind::SMOKE_MUZZLE_BLAST, UnitToPoint).armed(),
    Case::new(GraphicKind::PROJECTILE_2D, BetweenUnits).armed(),
    Case::new(GraphicKind::PROJECTILE_2D, UnitToPoint).armed(),
    // the square marching icons with the circular ones' graphic effects
    Case::new(GraphicKind::SQUARE_ICONS, OnUnit).borrowing(GraphicKind::CIRCULAR_ICONS),
];

/// A swept unit: on the map, alive, with stats (and a tile node), its complex unit placed.
fn placed(world: &ee_sim::World, u: &UnitView<'_>) -> bool {
    let Some(c) = u.complex_unit_in(world) else { return false };
    u.hit_points() > 0 && u.stats().is_some() && c.has_tile_node() && c.tile_xy().is_some()
}

/// The simulation is stopped for the entire sweep. Model lookups and effect
/// callbacks run after collecting the candidates, outside the world borrow.
#[derive(Clone, Copy)]
struct Endpoint {
    handle: Option<UnitHandle>,
    position: Option<Ge3DPoint>,
    location: GeTransformation,
}

#[derive(Default)]
struct SweepUnits {
    units: [Option<Endpoint>; 2],
    candidates: Vec<(Endpoint, usize, u32)>,
}

impl PlayerUnitScan for SweepUnits {
    fn player<'a>(&mut self, sim_world: &'a ee_sim::World, _slot: usize, chain: impl Iterator<Item = UnitView<'a>>) {
        let mut newest = None;
        for u in chain {
            if !placed(sim_world, &u) {
                continue;
            }
            let c = u.complex_unit_in(sim_world).expect("a placed unit's complex unit");
            let source = Endpoint {
                handle: Some(u.key()),
                position: reads::try_unit_position_in(sim_world, &u),
                location: reads::physical(&c).location,
            };
            newest = Some(source);
            self.candidates.push((source, reads::animation(&c), c.complex_fields().weapon_tag_point));
        }
        if let Some(slot) = self.units.iter_mut().find(|slot| slot.is_none()) {
            *slot = newest;
        }
    }
}

/// Run after the simulation stops, on the game's own manager.
pub fn sweep(m: &EffectManager, world: &ee_sim::world::WorldRead, sim_world: &mut ee_sim::World) {
    let session = m.session();
    let token = EffectScope { graphics: &m.graphics, world, session: &session };
    let tags = [EFSW, EFST, EFMU];
    let recording = &session.recording;
    recording.only(&tags);
    recording.exclusive(true);
    let mut scan = SweepUnits::default();
    assert!(
        ee_sim::world::WorldRead::borrowed(sim_world).scan_player_units(PlayerSlots::Installed, 1, &mut scan),
        "the world"
    );
    let SweepUnits { units, candidates } = scan;
    let mut armed = None;
    for (source, anim, weapon) in candidates {
        let model = ee_sim::units::uu_body::unit_graphic(sim_world, source.handle);
        if model.is_none() {
            continue;
        }
        if let Some(list) = Gobj::of(session.graphics.active(), model).as_ref().and_then(|g| g.weapon_tags(anim)) {
            if (weapon as usize) < list.len() {
                armed = Some(source);
            }
        }
    }
    if let Some(first) = units[0] {
        let b = units[1].unwrap_or(first);
        token.session.graphic_effects.with_capture_detail(|| {
            for case in SWEEP {
                let a = if case.armed {
                    let Some(armed) = armed else { continue };
                    armed
                } else {
                    first
                };
                let mut rows = 0;
                let count = token.session.graphic_effects.count();
                let mut row = 0u32;
                while row < count && rows < 2 {
                    let g = token.session.graphic_effects.id(row);
                    if g.is_none() || GraphicKind(token.graphic(g).fields().kind) != case.source() {
                        row += 1;
                        continue;
                    }
                    rows += 1;
                    sweep_case(token, m, case.kind, case.entry, g, row, [a, b], sim_world);
                    row += 1;
                }
            }
        });
    }
    recording.exclusive(false);
    recording.only(&[]);
}

/// One case's creation, steps, save, copy, destruction and record.
#[allow(clippy::too_many_arguments)]
fn sweep_case(
    token: EffectScope<'_>,
    m: &EffectManager,
    kind: GraphicKind,
    entry: Entry,
    g: Option<GraphicEffectId>,
    row: u32,
    [a, b]: [Endpoint; 2],
    sim_world: &mut ee_sim::World,
) {
    // As in the live constructors, only a selected endpoint needs a tile.
    let at = a.position.expect("the unit's tile");
    let to = b.position.expect("the unit's tile");
    let location = a.location;
    let (a, b) = (a.handle, b.handle);
    let mut handle = 0u32;
    token.graphic(g).lend_kind(Some(kind));
    let mut args = EffectArgs { graphic_effect: g, ..EffectArgs::default() };
    match entry {
        OnUnit => {
            args.entry = EffectEntry::Unit;
            args.unit = a;
        }
        AtPoint => {
            args.entry = EffectEntry::Placed;
            args.at = at;
        }
        BetweenUnits => {
            args.entry = EffectEntry::BetweenUnits;
            args.unit = a;
            args.to_unit = b;
        }
        UnitToPoint => {
            args.entry = EffectEntry::UnitToPoint;
            args.unit = a;
            args.at = to;
        }
        Transformation => {
            args.entry = EffectEntry::Transformation;
            args.transformation = location;
        }
        Line => {
            args.entry = EffectEntry::Line;
            args.line = Ge3DLine { start: at, direction: GeVector { x: to.x - at.x, y: to.y - at.y, z: to.z - at.z } };
        }
        BetweenPoints => {
            args.entry = EffectEntry::Between;
            args.at = at;
            args.to = to;
        }
    }
    let (result, made) = m.create_in(token, &args, None, sim_world);
    if let Some(made) = made {
        handle = made;
    }
    token.graphic(g).lend_kind(None);
    for _ in 0..3 {
        m.update(token.world, world::tick(token, sim_world), sim_world);
    }
    let made = m.find(handle).map(|id| m.effect(id));
    let (mut load, mut repair) = (-1i32, -1i32);
    let mut lengths = [0u32; 2];
    let mut hashes = [mgr::FNV_START; 2];
    let mut bytes = Vec::new();
    if let Some(made) = made {
        let mut first = mgr::memory_file();
        let _ = made.save(token, &mut first, SaveVersion::CURRENT, sim_world);
        let copy = obj::EffectRef::new_loaded(
            world::regions(sim_world),
            made.with(|fx| obj::units_of(fx)),
            token.graphics,
            kind,
        );
        let mut second = mgr::memory_file();
        if let Some(copy) = copy {
            first.rewind();
            load = code(copy.load(token, &mut first, SaveVersion::CURRENT, sim_world).map_err(Stop::from));
            repair = code(copy.repair(token, sim_world));
            let _ = copy.save(token, &mut second, SaveVersion::CURRENT, sim_world);
            copy.release_resources(sim_world);
        }
        for (i, f) in [&first, &second].into_iter().enumerate() {
            let data = f.contents();
            lengths[i] = data.len() as u32;
            hashes[i] = mgr::fnv(mgr::FNV_START, data);
            if i == 0 {
                bytes = data.to_vec();
            }
        }
    }
    for _ in 0..40 {
        m.update(token.world, world::tick(token, sim_world), sim_world);
    }
    if handle != 0 {
        m.destroy(handle);
    }
    m.update(token.world, world::tick(token, sim_world), sim_world);
    let mut words = vec![
        kind.0 as u32,
        row,
        entry as u32,
        code(result) as u32,
        u32::from(handle != 0),
        u32::from(made.is_some()),
        load as u32,
        repair as u32,
    ];
    for i in 0..2 {
        words.extend_from_slice(&[lengths[i], hashes[i] as u32, (hashes[i] >> 32) as u32]);
    }
    token.session.recording.commit(EFSW, &mgr::capture_payload(&words, &bytes));
}

/// An operation's result as the capture's word.
fn code(result: OpResult) -> i32 {
    result.map_or_else(Stop::code, |()| 0)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// The cases as (kind, entry, borrowed kind, armed).
    pub(crate) fn cases() -> Vec<(i32, u32, i32, bool)> {
        SWEEP.iter().map(|c| (c.kind.0, c.entry as u32, c.borrows.map_or(0, |k| k.0), c.armed)).collect()
    }
}
