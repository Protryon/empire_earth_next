//! TEST ONLY: the group command sweep (docs/RUST_PLAN.md R5b.4 leaf 4 (c); was C++, `EEGroupCommandSweep.cpp`;
//! the units' behaviour lane, round 2). No capture game sends a group command (EE-SIM's human idles; the computer
//! players send only walls), so the Rust bodies of the group commands (group.rs, commands.rs, rally.rs, ...) are run
//! here over the live world through the dry host (dry.rs: every world call logged, nothing changed), every five game
//! minutes, for every player and a set of selections and arguments. The USGC record holds the body's log, so the
//! capture's digest gates it like the others; a dry host mismatch stops EE-SIM (exit code 3).
//!
//! The cases are built from plain facts of the world ([`PlayerFacts`], [`WorldFacts`]: read through the world views
//! and the tech tree's views by [`GroupSweep`]) by [`player_cases`], in the C++ sweep's order and
//! with its field carry-over between cases (each case's record holds the fields its body reads).

use crate::app::capture::Divergence;
use crate::ids::{CalamityId, ClassId, PlayerHandle, PlayerId, SavedUnitId, TechnologyId};
use crate::unit_ids::EEUnitCategory;
use crate::units::dry::DryHost;
use ee_data::known;

/// The group command a case runs, with its number in the record (the first word).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SweepBody {
    #[default]
    AttackGround = 1,
    Patrol = 2,
    Gather = 3,
    Repair = 4,
    AddPatrolPoint = 5,
    AttackUnit = 6,
    HealUnit = 7,
    PathTo = 8,
    DropoffResource = 9,
    BuildWall = 10,
    UnloadTransport = 11,
    BuildUnit = 12,
    SmartFarmers = 13,
    CastCalamity = 14,
    SetAirportCommand = 15,
    SetRallyGoal = 16,
    ClearAirportCommands = 17,
    StopActiveGroup = 18,
    LoadGarrison = 19,
    LoadTransport = 20,
    ResearchTechnology = 21,
    HackANewUnit = 22,
}

/// The record's tag ("USGC").
pub const SWEEP_TAG: u32 = 0x4347_5355;

/// An id no unit has (the sweep's "no such unit" target).
pub const SWEEP_NO_UNIT: i32 = 0x7e00_0001;

const NONE: i32 = -1;
/// Build Unit's technology no tree has a node of
const NO_TECHNOLOGY: TechnologyId = TechnologyId::new(0x7e00);
/// Hack A New Unit's class past the table
const NO_CLASS: i32 = 0x7fff;

/// One case: the body and its arguments (`SweepCase`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SweepCase {
    pub body: SweepBody,
    /// which selection (the record's)
    pub selection: u32,
    /// Attack Ground's, Add Patrol Point's, Path To's, ... point
    pub x: f32,
    pub y: f32,
    /// Patrol's, Gather's and Repair's target id (Hack A New Unit's player id)
    pub target: i32,
    pub queued: bool,
    /// Attack Unit's
    pub convert: bool,
    /// Path To's
    pub facing: f32,
    /// Path To's: 1 forced, 2 rotating, 4 queued, 8 group movement
    pub flags: u32,
    /// Build Wall's end
    pub end_x: f32,
    pub end_y: f32,
    /// Build Unit's, Cast Calamity's and Research Technology's
    pub technology: TechnologyId,
    /// Hack A New Unit's
    pub class: i32,
    /// Cast Calamity's caster; Set Rally Goal's building; Load Transport's passenger
    pub caster: i32,
    /// Set Airport Command's command
    pub command: i32,
}

/// A complex unit of the player's list (in its order), as the sweep reads it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct OwnUnit {
    pub id: u32,
    /// its class's facts (None: the unit has no class)
    pub class: Option<OwnClass>,
    pub tile: (i64, i64),
    /// `GetPower()`
    pub power: i64,
    /// `mHitPoints < mStats->mMaxHitPoints`
    pub damaged: bool,
}

/// The class facts the sweep reads.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct OwnClass {
    pub unit_type: ClassId,
    /// `IsLandBuilding()`
    pub land_building: bool,
    /// `garrison_capacity > 0`
    pub garrison: bool,
    /// `IsTransport()`
    pub transport: bool,
}

/// One player's facts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlayerFacts {
    /// its index in the world's players (the record's)
    pub index: u32,
    pub id: u32,
    /// its list's complex units
    pub own: Vec<OwnUnit>,
    /// the next player's first complex unit
    pub next_first: Option<u32>,
    /// the technologies that make a granary, a house and a capitol
    pub build_techs: [Option<TechnologyId>; 3],
    /// the calamity technologies (one of each class kind, then Teleport)
    pub calamities: Vec<TechnologyId>,
    /// the first technology of each kind 0-9 and the first hero's
    pub research: Vec<TechnologyId>,
}

/// The world's facts.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WorldFacts {
    /// the first unit of any list with resources left, and its class's type (None: no class)
    pub resource: Option<(u32, Option<ClassId>)>,
    /// the map's size (tiles per side)
    pub map_size: i64,
}

/// `(float)(long)v`
fn whole(v: f32) -> f32 {
    v as i32 as f32
}

/// The cases of one player, each handed to `run` with its selection's unit ids, in the C++ sweep's order.
/// `on_map(x, y)`: the map has a tile there.
pub fn player_cases(
    p: &PlayerFacts,
    w: &WorldFacts,
    on_map: impl Fn(i64, i64) -> bool,
    mut run: impl FnMut(&SweepCase, &[u32]) -> Result<(), Divergence>,
) -> Result<(), Divergence> {
    let own: Vec<u32> = p.own.iter().map(|u| u.id).collect();
    let tile_of = |id: u32| p.own.iter().find(|u| u.id == id).map(|u| u.tile);
    let path_point =
        p.own.iter().find(|u| u.class.is_some_and(|c| c.unit_type == known::unit::PATHPOINT)).map(|u| u.id);
    let reversed: Vec<u32> = own.iter().rev().copied().collect();
    let from_point: Vec<u32> = match path_point {
        Some(pp) => std::iter::once(pp).chain(own.iter().copied()).collect(),
        None => Vec::new(),
    };
    let selections: [&[u32]; 4] = [&own, &reversed, &[], &from_point];
    // the targets: -1 (the nearest town's route), its first unit, the next player's first complex unit, its path
    // point, an id no unit has
    let mut targets = vec![NONE];
    targets.extend(own.first().map(|&i| i as i32));
    targets.extend(p.next_first.map(|i| i as i32));
    targets.extend(path_point.map(|i| i as i32));
    targets.push(SWEEP_NO_UNIT);
    let is_point = |t: i32| path_point.is_some_and(|pp| t == pp as i32);
    let resource = w.resource.map(|r| r.0 as i32);
    let mut gather_targets = Vec::new();
    gather_targets.extend(resource);
    gather_targets.extend(own.first().map(|&i| i as i32));
    gather_targets.push(SWEEP_NO_UNIT);
    let target2 = targets.get(2).copied();
    for (s, units) in selections.iter().enumerate() {
        let units: &[u32] = units;
        if s == 3 && units.is_empty() {
            continue;
        }
        let mut c = SweepCase { selection: s as u32, ..SweepCase::default() };
        // Attack Ground at the first unit's tile (else, or off the map: the map's centre) and at the map's centre
        c.body = SweepBody::AttackGround;
        let first_tile = units.first().and_then(|&id| tile_of(id));
        let on = first_tile.is_some_and(|(x, y)| x >= 0 && y >= 0 && on_map(x, y));
        let center = (w.map_size / 2) as f32 + 0.5;
        let (fx, fy) = match first_tile {
            Some((x, y)) if on => (x as f32 + 0.5, y as f32 + 0.5),
            _ => (center, center),
        };
        c.x = fx;
        c.y = fy;
        run(&c, units)?;
        c.x = center;
        c.y = center;
        run(&c, units)?;
        // Add Patrol Point at the same two points
        c.body = SweepBody::AddPatrolPoint;
        run(&c, units)?;
        c.x = fx;
        c.y = fy;
        run(&c, units)?;
        // Path To at the same two points, with no flag and with all four (facing 0.75)
        c.body = SweepBody::PathTo;
        for f in 0..2 {
            c.flags = if f == 1 { 0xf } else { 0 };
            c.facing = if f == 1 { 0.75 } else { 0.0 };
            c.x = fx;
            c.y = fy;
            run(&c, units)?;
            c.x = center;
            c.y = center;
            run(&c, units)?;
        }
        c.flags = 0;
        c.facing = 0.0;
        c.body = SweepBody::Patrol;
        c.x = 0.0;
        c.y = 0.0;
        for &t in &targets {
            c.target = t;
            run(&c, units)?;
        }
        // Gather, Repair and Attack Unit, each plain and queued
        for q in 0..2 {
            c.queued = q != 0;
            c.body = SweepBody::Gather;
            for &t in &gather_targets {
                c.target = t;
                run(&c, units)?;
            }
            c.body = SweepBody::Repair;
            for &t in &targets[1..] {
                if is_point(t) {
                    continue;
                }
                c.target = t;
                run(&c, units)?;
            }
            c.body = SweepBody::AttackUnit;
            let mut attack: Vec<i32> = targets[1..].to_vec();
            attack.extend(resource);
            for (k, &t) in attack.iter().enumerate() {
                if is_point(t) {
                    continue;
                }
                c.target = t;
                for v in 0..(if k == 0 { 2 } else { 1 }) {
                    c.convert = v != 0;
                    run(&c, units)?;
                }
            }
            c.convert = false;
        }
        // Heal Unit: its own first unit, the next player's, no unit
        c.body = SweepBody::HealUnit;
        c.queued = false;
        for &t in &targets[1..] {
            if is_point(t) {
                continue;
            }
            c.target = t;
            run(&c, units)?;
        }
        // Dropoff Resource
        c.body = SweepBody::DropoffResource;
        for &t in &targets[1..] {
            c.target = t;
            run(&c, units)?;
        }
        // Build Wall from the first point eight tiles east, and a one-tile wall at the centre
        c.body = SweepBody::BuildWall;
        c.target = 0x2a;
        c.x = fx;
        c.y = fy;
        c.end_x = fx + 8.0;
        c.end_y = fy;
        run(&c, units)?;
        c.x = center;
        c.y = center;
        c.end_x = center;
        c.end_y = center;
        run(&c, units)?;
        c.end_x = 0.0;
        c.end_y = 0.0;
        // Unload Transport at the first point and at the centre
        c.body = SweepBody::UnloadTransport;
        c.target = 0;
        c.x = whole(fx);
        c.y = whole(fy);
        run(&c, units)?;
        c.x = whole(center);
        c.y = whole(center);
        run(&c, units)?;
        // Build Unit: a granary, a house and a capitol and a technology with no node, plain and queued
        c.body = SweepBody::BuildUnit;
        let build = [p.build_techs[0], p.build_techs[1], p.build_techs[2], Some(NO_TECHNOLOGY)];
        for (b, &tech) in build.iter().enumerate() {
            let Some(tech) = tech else { continue };
            c.technology = tech;
            for q in 0..2 {
                c.queued = q != 0;
                c.x = whole(fx);
                c.y = whole(fy);
                run(&c, units)?;
                if b == 0 {
                    c.x = whole(center);
                    c.y = whole(center);
                    run(&c, units)?;
                }
            }
        }
        c.queued = false;
        // Smart Farmers at its own first unit, the next player's, its path point, no unit and its first granary
        c.body = SweepBody::SmartFarmers;
        c.x = 0.0;
        c.y = 0.0;
        let mut farm: Vec<i32> = targets[1..].to_vec();
        farm.extend(
            p.own
                .iter()
                .find(|u| {
                    u.class.is_some_and(|c| {
                        c.unit_type == known::unit::B_GRANARY || c.unit_type == known::unit::B_GRANARY_IMPROVED
                    })
                })
                .map(|u| u.id as i32),
        );
        for &t in &farm {
            c.target = t;
            run(&c, units)?;
        }
        // Cast Calamity: casters its first unit and its first unit with power; targets none and targets[2]
        c.body = SweepBody::CastCalamity;
        let mut casters: Vec<i32> = own.first().map(|&i| i as i32).into_iter().collect();
        casters.extend(p.own.iter().find(|u| u.power > 0).map(|u| u.id as i32));
        let cast_targets = [NONE, target2.unwrap_or(NONE)];
        c.x = whole(fx);
        c.y = whole(fy);
        for &caster in &casters {
            for &t in &cast_targets {
                for &k in &p.calamities {
                    c.caster = caster;
                    c.target = t;
                    c.technology = k;
                    run(&c, units)?;
                }
            }
        }
        c.caster = 0;
        c.technology = TechnologyId::default();
        // Set Airport Command: the commands of each queue kind and one with no queue, plain and queued
        c.body = SweepBody::SetAirportCommand;
        c.x = fx;
        c.y = fy;
        let mut order = vec![NONE];
        order.extend(target2);
        order.extend(own.first().map(|&i| i as i32));
        order.push(SWEEP_NO_UNIT);
        for command in [8, 10, 13, 15, 20, 11] {
            for &t in &order {
                for q in 0..2 {
                    c.command = command;
                    c.target = t;
                    c.queued = q != 0;
                    run(&c, units)?;
                }
            }
        }
        c.command = 0;
        c.queued = false;
        // Set Rally Goal: from its first unit, first airport, navy yard and land building
        c.body = SweepBody::SetRallyGoal;
        let mut buildings: Vec<i32> = own.first().map(|&i| i as i32).into_iter().collect();
        let mut found = [NONE; 6]; // airport, navy yard, building, garrison, farm, damaged
        for u in &p.own {
            let Some(cl) = u.class else { continue };
            let id = u.id as i32;
            let tests = [
                cl.unit_type == known::unit::B_AIRPORT,
                cl.unit_type == known::unit::B_NAVY_YARD,
                cl.land_building,
                cl.garrison,
                cl.unit_type == known::unit::B_FARM,
                cl.land_building && u.damaged,
            ];
            for (slot, hit) in found.iter_mut().zip(tests) {
                if *slot == NONE && hit {
                    *slot = id;
                }
            }
        }
        buildings.extend(found[..3].iter().copied().filter(|&f| f != NONE));
        let mut rally = vec![NONE];
        rally.extend(resource);
        rally.extend(target2);
        rally.extend(path_point.map(|i| i as i32));
        rally.extend(found[3..].iter().copied().filter(|&f| f != NONE));
        rally.push(SWEEP_NO_UNIT);
        for &b in &buildings {
            c.caster = b;
            for t in 0..=rally.len() {
                for q in 0..2 {
                    // the extra target: the building itself (the rally point cleared)
                    c.target = if t < rally.len() { rally[t] } else { b };
                    c.queued = q != 0;
                    run(&c, units)?;
                }
            }
        }
        c.caster = 0;
        c.queued = false;
        // Clear Airport Commands and Stop Active Group over the selection
        c.target = 0;
        c.x = 0.0;
        c.y = 0.0;
        c.body = SweepBody::ClearAirportCommands;
        run(&c, units)?;
        c.body = SweepBody::StopActiveGroup;
        run(&c, units)?;
        // Load Garrison: into its first garrison, its first unit, targets[2] and an id no unit has
        let mut carriers: Vec<i32> = Vec::new();
        if found[3] != NONE {
            carriers.push(found[3]);
        }
        carriers.extend(own.first().map(|&i| i as i32));
        carriers.extend(target2);
        carriers.push(SWEEP_NO_UNIT);
        c.body = SweepBody::LoadGarrison;
        for &t in &carriers {
            c.target = t;
            run(&c, units)?;
        }
        // Load Transport: onto its first transport and the carriers above
        if let Some(t) = p.own.iter().find(|u| u.class.is_some_and(|c| c.transport)) {
            carriers.insert(0, t.id as i32);
        }
        let passengers = [NONE, own.last().map_or(NONE, |&i| i as i32), SWEEP_NO_UNIT];
        c.body = SweepBody::LoadTransport;
        for &t in &carriers {
            for &k in &passengers {
                c.target = t;
                c.caster = k;
                run(&c, units)?;
            }
        }
        c.caster = 0;
        // Research Technology at its first unit, first land building, targets[2] and an id no unit has
        let mut at: Vec<i32> = own.first().map(|&i| i as i32).into_iter().collect();
        if found[2] != NONE {
            at.push(found[2]);
        }
        at.extend(target2);
        at.push(SWEEP_NO_UNIT);
        c.body = SweepBody::ResearchTechnology;
        for &b in &at {
            for &k in &p.research {
                for q in 0..2 {
                    c.target = b;
                    c.technology = k;
                    c.queued = q != 0;
                    run(&c, units)?;
                }
            }
        }
        c.technology = TechnologyId::default();
        c.queued = false;
        // Hack A New Unit: no class, its first unit's class, its first building's, the resource's and a class past
        // the table, at the first point, the centre, the corner and the far edge
        let mut classes = vec![NONE];
        if let Some(cl) = p.own.first().and_then(|u| u.class) {
            classes.push(cl.unit_type.raw().into());
        }
        if found[2] != NONE {
            if let Some(cl) = p.own.iter().find(|u| u.id as i32 == found[2]).and_then(|u| u.class) {
                classes.push(cl.unit_type.raw().into());
            }
        }
        if let Some((_, Some(t))) = w.resource {
            classes.push(t.raw().into());
        }
        classes.push(NO_CLASS);
        let edge = w.map_size as f32 - 0.5;
        let points = [(fx, fy), (center, center), (0.5, 0.5), (edge, edge)];
        c.body = SweepBody::HackANewUnit;
        c.target = p.id as i32;
        for &k in &classes {
            for &(x, y) in &points {
                c.class = k;
                c.x = x;
                c.y = y;
                run(&c, units)?;
            }
        }
    }
    Ok(())
}

/// The USGC record of a case after its body ran: the case's fields its body reads, the selection, the dry log and
/// its mismatches.
pub fn record(c: &SweepCase, player_index: u32, units: &[u32], log: &[u32], mismatches: u32) -> Vec<u8> {
    let mut r = Vec::new();
    let mut put = |v: u32| r.extend_from_slice(&v.to_le_bytes());
    put(c.body as u32);
    put(player_index);
    put(c.selection);
    put(c.x.to_bits());
    put(c.y.to_bits());
    put(c.target as u32);
    let queued = if c.queued { 0x8000_0000 } else { 0 };
    match c.body {
        SweepBody::Gather | SweepBody::Repair => put(u32::from(c.queued)),
        SweepBody::AttackUnit => put(u32::from(c.queued) | if c.convert { 2 } else { 0 }),
        SweepBody::PathTo => {
            put(c.flags);
            put(c.facing.to_bits());
        }
        SweepBody::BuildWall => {
            put(c.end_x.to_bits());
            put(c.end_y.to_bits());
        }
        SweepBody::BuildUnit | SweepBody::ResearchTechnology => put(c.technology.raw() as u32 | queued),
        SweepBody::CastCalamity => {
            put(c.technology.raw() as u32);
            put(c.caster as u32);
        }
        SweepBody::SetAirportCommand => put(c.command as u32 | queued),
        SweepBody::SetRallyGoal => {
            put(c.caster as u32);
            put(u32::from(c.queued));
        }
        SweepBody::LoadTransport => put(c.caster as u32),
        SweepBody::HackANewUnit => put(c.class as u32),
        SweepBody::AttackGround
        | SweepBody::Patrol
        | SweepBody::AddPatrolPoint
        | SweepBody::HealUnit
        | SweepBody::DropoffResource
        | SweepBody::UnloadTransport
        | SweepBody::SmartFarmers
        | SweepBody::ClearAirportCommands
        | SweepBody::StopActiveGroup
        | SweepBody::LoadGarrison => {}
    }
    put(units.len() as u32);
    for &u in units {
        put(u);
    }
    put(log.len() as u32);
    for &w in log {
        put(w);
    }
    put(mismatches);
    r
}

/// Execute the same typed bodies as the live entry points, but require a case-owned dry host.
fn run_body(
    c: &SweepCase,
    player: Option<PlayerHandle>,
    host: &mut DryHost<'_, impl crate::units::dry::SweepReads>,
    sim_world: &mut crate::World,
) {
    use crate::units::{boarding, commands, group, hack, rally};
    let selection = host.selection();
    let (x, y) = (c.x, c.y);
    match c.body {
        SweepBody::AttackGround => group::attack_ground(host, player, selection, x, y, sim_world),
        SweepBody::Patrol => group::patrol(host, player, selection, SavedUnitId::from_record(c.target), sim_world),
        SweepBody::Gather => {
            group::gather(host, player, selection, SavedUnitId::new(c.target as u32), c.queued, sim_world)
        }
        SweepBody::AddPatrolPoint => group::add_patrol_point(host, player, selection, x, y, sim_world),
        SweepBody::AttackUnit => group::attack_unit(
            host,
            player,
            selection,
            SavedUnitId::new(c.target as u32),
            c.queued,
            c.convert,
            sim_world,
        ),
        SweepBody::HealUnit => group::heal_unit(host, player, selection, SavedUnitId::new(c.target as u32), sim_world),
        SweepBody::PathTo => {
            let options = group::PathToOptions {
                facing: c.facing,
                forced: c.flags & 1 != 0,
                rotating: c.flags & 2 != 0,
                queued: c.flags & 4 != 0,
                group_movement: c.flags & 8 != 0,
            };
            let _ = group::path_to(host, player, selection, x, y, options, sim_world);
        }
        SweepBody::BuildWall => group::build_wall(
            host,
            player,
            selection,
            TechnologyId::new(c.target),
            (x, y),
            (c.end_x, c.end_y),
            sim_world,
        ),
        SweepBody::UnloadTransport => group::unload_transport(host, player, selection, x as i64, y as i64, sim_world),
        SweepBody::BuildUnit => {
            commands::build_unit(host, player, selection, c.technology, x as i64, y as i64, c.queued, sim_world)
        }
        SweepBody::SmartFarmers => {
            commands::smart_farmers(host, player, selection, SavedUnitId::new(c.target as u32), sim_world)
        }
        SweepBody::CastCalamity => commands::cast_calamity(
            host,
            player,
            selection,
            SavedUnitId::new(c.caster as u32),
            SavedUnitId::from_record(c.target),
            x as i32,
            y as i32,
            c.technology,
            sim_world,
        ),
        SweepBody::DropoffResource => {
            group::dropoff_resource(host, player, selection, SavedUnitId::new(c.target as u32), sim_world)
        }
        SweepBody::Repair => {
            group::repair(host, player, selection, SavedUnitId::new(c.target as u32), c.queued, sim_world)
        }
        SweepBody::SetAirportCommand => rally::set_airport_command(
            host,
            player,
            selection,
            x,
            y,
            c.command,
            SavedUnitId::from_record(c.target),
            c.queued,
            sim_world,
        ),
        // the building owner's selection is the sweep's (the dry host's player_selection)
        SweepBody::SetRallyGoal => rally::set_rally_goal(
            host,
            player,
            SavedUnitId::new(c.caster as u32),
            x,
            y,
            SavedUnitId::from_record(c.target),
            c.queued,
            sim_world,
        ),
        SweepBody::ClearAirportCommands => rally::clear_airport_commands(host, selection, sim_world),
        SweepBody::StopActiveGroup => rally::stop_active_group(host, selection, sim_world),
        SweepBody::LoadGarrison => {
            boarding::load_garrison(host, player, selection, SavedUnitId::new(c.target as u32), sim_world)
        }
        SweepBody::LoadTransport => boarding::load_transport(
            host,
            player,
            selection,
            SavedUnitId::new(c.target as u32),
            SavedUnitId::from_record(c.caster),
            sim_world,
        ),

        SweepBody::HackANewUnit => {
            hack::hack_new_unit(
                host,
                player,
                ClassId::from_record(c.class),
                x,
                y,
                usize::try_from(c.target).ok().and_then(PlayerId::from_index),
                sim_world,
            );
        }
        // the sweep gives this one to DryHost::research, which needs no gameplay callback
        SweepBody::ResearchTechnology => {}
    }
}

use crate::world::view::{ClassView, PlayerView, UnitView, WorldView};

fn land_building(c: &ClassView<'_>) -> bool {
    crate::units::cls_dispatch::is_land_building(c.category())
}

/// `IsTransport()`: land, helicopter, naval and space transports and the fortress
fn transport(c: &ClassView<'_>) -> bool {
    matches!(
        c.category(),
        EEUnitCategory::kUnitCategoryLandTransport
            | EEUnitCategory::kUnitCategoryHelicopterTransport
            | EEUnitCategory::kUnitCategoryNavalTransport
            | EEUnitCategory::kUnitCategorySpaceTransport
            | EEUnitCategory::kUnitCategoryFortress
    )
}

fn own_unit(world: &crate::World, u: &UnitView<'_>) -> OwnUnit {
    let class = u.class_in(world).map(|c| OwnClass {
        unit_type: c.unit_type(),
        land_building: land_building(&c),
        garrison: c.unit_class().fields.garrison_capacity > 0,
        transport: transport(&c),
    });
    OwnUnit {
        id: u.id(),
        class,
        tile: u.tile_or_far(),
        power: u.power(),
        damaged: u.stats().is_some_and(|s| u.hit_points() < s.max_hit_points()),
    }
}

/// The tree's node ids, epoch by epoch, in the order of `GetNodeIDs`, with each node's data (None: no data).
fn nodes(
    world: &crate::World,
    p: &PlayerView<'_>,
) -> Vec<(TechnologyId, Option<crate::tech::nodes::EeTechNodeDataFields>)> {
    let mut out = Vec::new();
    let Some(tree) = p.player().objects.technologies else { return out };
    let store = world.tech();
    for &epoch in store.tree_fields(tree).epochs() {
        let Some(lists) = store.lists(epoch) else { continue };
        for &id in lists.nodes.keys() {
            // GetNodeIDs followed by Get(id), even for a duplicate key in a different epoch.
            if let Some(node) = store.tree_get(tree, id) {
                out.push((id, store.node_data(node).map(|d| d.fields)));
            }
        }
    }
    out
}

struct PlayerInput {
    handle: PlayerHandle,
    facts: PlayerFacts,
    tiles: [Option<(i64, i64)>; 3],
    calamities_by_tech: Vec<(TechnologyId, CalamityId)>,
    teleport: bool,
}

impl PlayerInput {
    fn read(world: &crate::World, w: WorldView<'_>, index: usize, n: usize) -> Option<Self> {
        let w = w.in_arena(world);
        let p = w.player(index)?;
        let own: Vec<_> = p.units_in(world).filter(|u| u.is_complex()).map(|u| own_unit(world, &u)).collect();
        let next_first =
            w.player((index + 1) % n).and_then(|q| q.units_in(world).find(|u| u.is_complex()).map(|u| u.id()));
        // Only the forward, reverse and path-point selections' lead units supply a tile.
        let tiles = [
            own.first(),
            own.last(),
            own.iter().find(|u| u.class.is_some_and(|c| c.unit_type == known::unit::PATHPOINT)),
        ]
        .map(|unit| {
            let (x, y) = unit?.tile;
            w.map()?.tile(x, y).map(|_| (x, y))
        });
        let nodes = nodes(world, &p);
        let find = |unit_type: ClassId| {
            nodes.iter().find(|(_, d)| d.is_some_and(|d| d.unit_class == Some(unit_type))).map(|(id, _)| *id)
        };
        let build_techs = [find(known::unit::B_GRANARY), find(known::unit::B_HOUSE), find(known::unit::B_CAPITOL)];
        let calamities_by_tech = nodes
            .iter()
            .filter_map(|(id, d)| {
                let calamity = d.as_ref()?.calamity?;
                (*id != known::tech::TELEPORT).then_some((*id, calamity))
            })
            .collect();
        let teleport = p
            .player()
            .objects
            .technologies
            .is_some_and(|tree| world.tech().tree_get(tree, known::tech::TELEPORT).is_some());
        // the first technology of each kind 0-9 and the first hero's
        let research = {
            let mut by_kind = [None; 11];
            for (id, d) in &nodes {
                let Some(d) = d else { continue };
                let kind = d.kind as i64;
                if (0..10).contains(&kind) && by_kind[kind as usize].is_none() {
                    by_kind[kind as usize] = Some(*id);
                }
                if by_kind[10].is_none()
                    && d.unit_class
                        .filter(|&class| class != ClassId::default())
                        .and_then(|class| world.class(class))
                        .is_some_and(|c| c.fields.ai_kind == crate::unit_ids::AiKind::HERO)
                {
                    by_kind[10] = Some(*id);
                }
            }
            by_kind.into_iter().flatten().collect()
        };
        Some(Self {
            facts: PlayerFacts {
                index: index as u32,
                id: p.id(),
                own,
                next_first,
                build_techs,
                calamities: Vec::new(),
                research,
            },
            handle: p.key(),
            tiles,
            calamities_by_tech,
            teleport,
        })
    }

    fn resolve(&mut self, classes: &crate::tech::calamity_record::CalamityClasses) {
        use crate::tech::calamity_class::ClassKey;
        let mut slots = [None; 3];
        for &(tech, calamity) in &self.calamities_by_tech {
            let Some(class) = classes.class(ClassKey::Index(calamity)).filter(|c| c.handle.is_some()) else { continue };
            let slot = if class.kind == Some(crate::game_ids::EECalamityEnum::kCalamitySpecialAttack) {
                0
            } else if class.cast_by_all {
                1
            } else {
                2
            };
            slots[slot].get_or_insert(tech);
        }
        self.facts.calamities = slots.into_iter().flatten().collect();
        if self.teleport {
            self.facts.calamities.push(known::tech::TELEPORT);
        }
    }
}

/// Snapshot the group command sweep together with the decision and selection sweeps.
pub(crate) struct GroupSweep {
    inputs: super::dry::SweepInputs,
    classes: crate::tech::calamity_record::CalamityClasses,
    facts: WorldFacts,
    players: Vec<PlayerInput>,
}

impl GroupSweep {
    pub(crate) fn read(world: &crate::World, view: WorldView<'_>) -> Self {
        let n = view.num_players() as usize;
        let resource = (0..n)
            .filter_map(|p| view.in_arena(world).player(p))
            .find_map(|p| p.units_in(world).find(|u| u.is_unit() && u.resource_amount() > 0))
            .map(|u| (u.id(), u.class_in(world).map(|c| c.unit_type())));
        let map_size = view.in_arena(world).map().map_or(0, |m| m.size());
        let players: Vec<_> = (0..n).filter_map(|i| PlayerInput::read(world, view, i, n)).collect();
        let inputs =
            super::dry::SweepInputs::read(world, players.iter().flat_map(|p| p.facts.own.iter().map(|u| u.id)));
        Self { inputs, classes: world.calamity_classes.clone(), facts: WorldFacts { resource, map_size }, players }
    }

    /// Resolve the calamity database and issue cases only after the World borrow ends.
    pub(crate) fn visit(
        self,
        mut issue: impl FnMut(PlayerHandle, u32, &SweepCase, &[u32]) -> Result<(), Divergence>,
    ) -> Result<(), Divergence> {
        for mut input in self.players {
            input.resolve(&self.classes);
            let p = &input.facts;

            player_cases(
                p,
                &self.facts,
                |x, y| input.tiles.contains(&Some((x, y))),
                |c, units| issue(input.handle, p.index, c, units),
            )?;
        }
        Ok(())
    }

    #[cfg(not(test))]
    pub(crate) fn run(
        mut self,
        arena: &dyn crate::world::game_hooks::GameWorld,
        owner: &crate::app::capture::Recording,
        sim_world: &mut crate::World,
    ) -> Result<(), Divergence> {
        use crate::units::host::GameHost;
        let inputs = std::mem::take(&mut self.inputs);
        self.visit(|player, index, c, units| {
            let player = Some(player);
            let mut host = DryHost::new(GameHost::for_sweep(arena), units, &inputs);
            if c.body == SweepBody::ResearchTechnology {
                host.research(player, SavedUnitId::new(c.target as u32), c.technology, c.queued, sim_world);
            } else {
                run_body(c, player, &mut host, sim_world);
            }
            let (log, mismatches) = host.finish();
            owner.commit(SWEEP_TAG, &record(c, index, units, &log, mismatches));
            if mismatches != 0 {
                eprintln!(
                    "EE-GROUP-COMMAND: body {} player {} selection {} target {}: {} dry host mismatches",
                    c.body as u32, index, c.selection, c.target, mismatches
                );
                return Err(Divergence::GroupCommand);
            }
            Ok(())
        })
    }
}

#[cfg(test)]
#[path = "group_sweep_tests.rs"]
mod tests;
