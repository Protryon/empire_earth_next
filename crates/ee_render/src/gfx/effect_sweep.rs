//! TEST ONLY (EE-SIM --effect-sweep; tools/sim_capture.py --profile effects): the effects' sweep (R4.4, fourteenth
//! round; in Rust since the graphics + LLE cluster's second round). No gate game makes most effect kinds, so when the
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
#![allow(clippy::unnecessary_cast)]

use crate::gfx::effect_reads::{EffectScope, GraphicEffectId};
use crate::gfx::effect_state::{OpResult, Stop};
use ee_base::math::types::{Ge3DLine, Ge3DPoint, GeTransformation, GeVector};
use ee_sim::ids::UnitHandle;
use ee_sim::world::view::{PlayerSlots, PlayerUnitScan};
use ee_sim::world::UnitView;

use crate::gfx::effect_obj::{self as obj};
use crate::gfx::effect_reads::{self, Gobj};
use crate::gfx::manager_obj::{self as mgr, EeGfxEffectArgs, EeGfxEffectManager, EFMU, EFST};
use ee_sim::world::effect_store::EffectEntry;

use crate::gfx::effect_kinds::EffectKind;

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
    kind: EffectKind,
    entry: Entry,
    borrows: Option<EffectKind>,
    armed: bool,
}

impl Case {
    const fn new(kind: i32, entry: Entry) -> Self {
        Self { kind: EffectKind(kind), entry, borrows: None, armed: false }
    }
    const fn borrowing(self, kind: i32) -> Self {
        Self { borrows: Some(EffectKind(kind)), ..self }
    }
    const fn armed(self) -> Self {
        Self { armed: true, ..self }
    }
    /// The kind whose graphic effects the case is made from.
    fn source(self) -> EffectKind {
        self.borrows.unwrap_or(self.kind)
    }
}

use Entry::*;

/// The swept cases, in the capture's order (see tools/sim_capture.py's effects profile).
const SWEEP: &[Case] = &[
    Case::new(0x18, OnUnit),
    Case::new(0x18, AtPoint),
    Case::new(0x1b, AtPoint),
    Case::new(0x21, BetweenUnits),
    Case::new(0x23, OnUnit),
    Case::new(0x25, BetweenPoints),
    Case::new(0x26, BetweenUnits),
    Case::new(0x27, OnUnit),
    Case::new(0x33, UnitToPoint),
    Case::new(0x3f, OnUnit),
    Case::new(0x42, OnUnit),
    Case::new(0x43, UnitToPoint).borrowing(0x18),
    Case::new(0x44, OnUnit).borrowing(0x3f),
    Case::new(0x45, OnUnit),
    Case::new(0x46, OnUnit),
    // the other 3D kinds an entry point makes (not 0x39: its first row faults in GetMedia from its SetUp)
    Case::new(0x24, OnUnit),
    Case::new(0x28, OnUnit),
    Case::new(0x47, OnUnit),
    Case::new(0x3c, AtPoint),
    Case::new(0x02, OnUnit),
    Case::new(0x02, AtPoint),
    Case::new(0x40, BetweenUnits),
    Case::new(0x40, UnitToPoint),
    Case::new(0x41, OnUnit),
    Case::new(0x41, UnitToPoint),
    Case::new(0x34, OnUnit),
    Case::new(0x35, OnUnit),
    Case::new(0x29, OnUnit),
    Case::new(0x2b, OnUnit),
    Case::new(0x2b, AtPoint),
    Case::new(0x2c, OnUnit),
    Case::new(0x1e, OnUnit),
    Case::new(0x3a, OnUnit),
    Case::new(0x3a, AtPoint),
    Case::new(0x3b, OnUnit),
    Case::new(0x3b, AtPoint),
    Case::new(0x20, AtPoint),
    // the 2D kinds (not 0x09, 0x14, 0x30 on an unarmed unit: their start faults without weapon tag points)
    Case::new(0x03, OnUnit),
    Case::new(0x04, OnUnit),
    Case::new(0x05, OnUnit),
    Case::new(0x06, OnUnit),
    Case::new(0x07, OnUnit),
    Case::new(0x08, OnUnit),
    Case::new(0x0a, OnUnit),
    Case::new(0x0d, OnUnit),
    Case::new(0x0e, OnUnit),
    Case::new(0x0f, OnUnit),
    Case::new(0x10, OnUnit),
    Case::new(0x12, OnUnit),
    Case::new(0x2e, OnUnit),
    Case::new(0x2f, OnUnit),
    Case::new(0x06, AtPoint),
    Case::new(0x08, AtPoint),
    Case::new(0x0b, AtPoint),
    Case::new(0x12, AtPoint),
    Case::new(0x22, AtPoint),
    Case::new(0x2e, AtPoint),
    Case::new(0x31, AtPoint),
    Case::new(0x32, AtPoint),
    Case::new(0x16, BetweenUnits),
    Case::new(0x22, Transformation),
    Case::new(0x32, Transformation),
    Case::new(0x0c, Line),
    Case::new(0x2e, Line),
    // the three weapon-point kinds on the armed unit (none: the cases are skipped)
    Case::new(0x09, OnUnit).armed(),
    Case::new(0x14, BetweenUnits).armed(),
    Case::new(0x14, UnitToPoint).armed(),
    Case::new(0x30, BetweenUnits).armed(),
    Case::new(0x30, UnitToPoint).armed(),
    // the square marching icons with the circular ones' graphic effects
    Case::new(0x0f, OnUnit).borrowing(0x10),
];

/// A swept unit: on the map, alive, with stats (and a tile node), its complex unit placed.
fn placed(world: &ee_sim::World, u: &UnitView<'_>) -> bool {
    let Some(c) = u.complex_unit_in(world) else { return false };
    u.hit_points() > 0 && u.stats().is_some() && c.has_tile_node() && c.tile_xy().0 != -10000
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
                handle: UnitHandle::from_u64(u.handle()),
                position: effect_reads::try_unit_position_in(sim_world, &u),
                location: effect_reads::physical(&c).location,
            };
            newest = Some(source);
            self.candidates.push((source, effect_reads::animation(&c), c.complex_fields().mWeaponTagPoint));
        }
        if let Some(slot) = self.units.iter_mut().find(|slot| slot.is_none()) {
            *slot = newest;
        }
    }
}

/// Run after the simulation stops, on the game's own manager.
pub fn sweep(m: &EeGfxEffectManager, world: &ee_sim::world::WorldRead, sim_world: &mut ee_sim::World) {
    let session = m.session();
    let token = EffectScope { graphics: &m.graphics, world, session: &session };
    let tags = [EFSW, EFST, EFMU];
    let recording = &session.recording;
    recording.only(&tags);
    recording.exclusive(true);
    let graphic = token.effects().world().unit_graphic;
    let mut scan = SweepUnits::default();
    assert!(
        ee_sim::world::WorldRead::borrowed(sim_world).scan_player_units(PlayerSlots::Installed, 1, &mut scan),
        "the world"
    );
    let SweepUnits { units, candidates } = scan;
    let mut armed = None;
    for (source, anim, weapon) in candidates {
        let model = graphic(m.units(), source.handle, sim_world);
        if model.is_null() {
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
                    if g.is_none() || EffectKind(token.graphic(g).fields().mKind) != case.source() {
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
    m: &EeGfxEffectManager,
    kind: EffectKind,
    entry: Entry,
    g: Option<GraphicEffectId>,
    row: u32,
    [a, b]: [Endpoint; 2],
    sim_world: &mut ee_sim::World,
) {
    let w = token.effects().manager_world();
    // As in the live constructors, only a selected endpoint needs a tile.
    let at = a.position.expect("the unit's tile");
    let to = b.position.expect("the unit's tile");
    let location = a.location;
    let (a, b) = (a.handle, b.handle);
    let mut handle = 0u32;
    token.graphic(g).lend_kind(Some(kind.graphic()));
    let mut args = EeGfxEffectArgs { graphic_effect: g, ..EeGfxEffectArgs::default() };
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
        m.update(token.world, (token.effects().world().tick)(token, sim_world), sim_world);
    }
    let made = m.find(handle).map(|id| m.effect(id));
    let (mut load, mut repair) = (-1i32, -1i32);
    let mut lengths = [0u32; 2];
    let mut hashes = [mgr::FNV_START; 2];
    let mut bytes = Vec::new();
    if let Some(made) = made {
        let mut first = mgr::memory_file();
        let _ = made.save(token, &mut first, w.save_version, sim_world);
        let copy = obj::EffectRef::new_loaded(
            (token.effects().world().regions)(sim_world),
            made.with(|fx| obj::units_of(fx)),
            token.graphics,
            kind,
        );
        let mut second = mgr::memory_file();
        if let Some(copy) = copy {
            first.rewind();
            load = code(copy.load(token, &mut first, w.save_version, sim_world).map_err(Stop::from));
            repair = code(copy.repair(token, sim_world));
            let _ = copy.save(token, &mut second, w.save_version, sim_world);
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
        m.update(token.world, (token.effects().world().tick)(token, sim_world), sim_world);
    }
    if handle != 0 {
        m.destroy(handle);
    }
    m.update(token.world, (token.effects().world().tick)(token, sim_world), sim_world);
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
