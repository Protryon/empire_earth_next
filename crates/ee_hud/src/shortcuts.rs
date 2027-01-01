//! Keyboard selection semantics shared by the desktop HUD and the offline worker.
//! Input devices supply a key, modifiers, a camera point and an existing selection.
use ee_base::lle_enums::KeyCode;
use ee_base::math::types::Ge3DPoint;
use ee_data::known;
use ee_sim::ids::{ClassId, FamilyId, PlayerId, UnitHandle, UnitId};
use ee_sim::unit_ids::{EEUnitActionID, EEUnitCategory, EEUnitGoalKind};
use ee_sim::world::UnitView;
use ee_sim::World;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnitSelection {
    pub unit_type: Option<ClassId>,
    pub idle_workers: bool,
    pub idle_military: bool,
    pub select_all: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Aircraft {
    Bomber,
    AtomicBomber,
    Fighter,
    OtherFighter,
    Space,
    Planetary,
}

impl Aircraft {
    /// In the order of their keys.
    pub const ALL: [Self; 6] =
        [Self::Bomber, Self::AtomicBomber, Self::Fighter, Self::OtherFighter, Self::Space, Self::Planetary];
}

/// A unit of the current player's list as the hot keys see it. The unit's own fields (`unit_type`, `category`,
/// `command`, `max_velocity`, `complex_id`, `selected`) are filled for a complex, living unit on a tile; the
/// complex unit's (`c_*`, `distance`) for any unit with a complex unit, and `distance` only for a
/// snapshot with distances (the squared distance from the point under the view's centre, z 0; a carried unit's its
/// container's).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeScreensHotKeyUnit {
    pub unit_id: u32,
    pub complex_id: u32,
    pub has_complex: bool,
    pub alive: bool,
    pub on_tile: bool,
    /// The selected group contains the complex unit.
    pub selected: bool,
    pub unit_type: ClassId,
    pub category: EEUnitCategory,
    pub command: EEUnitActionID,
    pub max_velocity: f32,
    pub c_commandable: bool,
    /// The complex unit's tile x is not -10000.
    pub c_on_tile: bool,
    pub c_contained: bool,
    pub c_disabled: bool,
    pub c_has_previous_part: bool,
    /// The complex unit's class has the role `airplane`.
    pub c_airplane: bool,
    pub c_hit_points: i32,
    /// `None` without a goal, `Some(None)` for one that is gone
    pub c_goal_kind: Option<Option<EEUnitGoalKind>>,
    pub c_family: FamilyId,
    pub c_ammo: u32,
    pub c_type: ClassId,
    pub c_max_hit_points: i32,
    pub distance: f32,
}

pub const AIRCRAFT_KEYS: [KeyCode; 6] = [KeyCode::B, KeyCode::A, KeyCode::F, KeyCode::D, KeyCode::S, KeyCode::W];

/// The order of these groups is part of the main form's recorded key table.
pub const RANGES: &[(KeyCode, ClassId)] = &[
    (KeyCode::A, known::unit::B_ARCHERY_RANGE),
    (KeyCode::B, known::unit::B_BARRACKS),
    (KeyCode::C, known::unit::B_SIEGE_FACTORY),
];
pub const FACTORIES: &[(KeyCode, ClassId)] =
    &[(KeyCode::F, known::unit::B_TANK_FACTORY), (KeyCode::G, known::unit::B_GRANARY)];
pub const BUILDINGS: &[(KeyCode, ClassId)] = &[
    (KeyCode::I, known::unit::X_MISSILE_BASE),
    (KeyCode::N, known::unit::B_SETTLEMENT),
    (KeyCode::Q, known::unit::B_AIRPORT),
    (KeyCode::R, known::unit::B_CYBER_FACTORY),
    (KeyCode::S, known::unit::B_STABLE),
    (KeyCode::V, known::unit::B_NAVY_YARD),
    (KeyCode::X, known::unit::B_CYBER_LABORATORY),
    (KeyCode::Y, known::unit::B_TEMPLE),
];
pub const SPECIAL: &[(KeyCode, ClassId)] = &[
    (KeyCode::Backslash, known::unit::CP_MISSILE_BASE),
    (KeyCode::Slash, known::unit::B_PRIEST_TOWER),
    (KeyCode::M, known::unit::B_MARKET_CP),
    (KeyCode::U, known::unit::B_UNIVERSITY),
    (KeyCode::Z, known::unit::B_HOSPITAL),
];

pub fn buildings() -> impl Iterator<Item = (KeyCode, ClassId)> {
    [RANGES, FACTORIES, BUILDINGS, SPECIAL].into_iter().flatten().copied()
}

pub fn idle_worker(category: EEUnitCategory, command: EEUnitActionID) -> bool {
    matches!(category, EEUnitCategory::kUnitCategoryLandCitizen | EEUnitCategory::kUnitCategoryNavalCitizen)
        && matches!(command, EEUnitActionID::kActionIdle | EEUnitActionID::kActionWaitForOpenPosition)
}

/// Resolve the list in the same order as the player owns it. Each index has
/// a companion complex ID for centering after a desktop selection callback.
pub fn snapshot(
    world: &World,
    player: PlayerId,
    selected: &[UnitHandle],
    distances: bool,
    at: [f32; 2],
    complexes: &mut Vec<Option<UnitId>>,
) -> Vec<EeScreensHotKeyUnit> {
    complexes.clear();
    let Some(head) = world.player(player).and_then(|p| world.units().get_by_handle(p.objects.first_unit)) else {
        return Vec::new();
    };
    let target = Ge3DPoint { x: at[0], y: at[1], z: 0.0 };
    let mut out = Vec::new();
    let chain = std::iter::successors(Some(head), |u| world.units().get(u.rts.next?));
    for u in chain {
        let mut r = EeScreensHotKeyUnit { unit_id: u.rts.unit_id, ..Default::default() };
        let complex = u.unit.complex_unit.and_then(|id| UnitView::from_world_id(world, id));
        complexes.push(complex.and(u.unit.complex_unit));
        let Some(c) = complex else {
            out.push(r);
            continue;
        };
        r.has_complex = true;
        r.alive = u.unit.hit_points > 0;
        r.on_tile = u.rts.tile.and_then(|pos| world.map()?.tile_at_pos(pos)).is_some();
        if r.alive && r.on_tile {
            // the unit selection's fields
            r.complex_id = c.id();
            if let Some(class) = u.unit.unit_class.and_then(|id| world.class(id)) {
                r.unit_type = class.fields.unit_type;
                r.category = class.fields.category;
            }
            r.command = c.command_type();
            r.max_velocity = u.unit.stats.and_then(|id| world.upgrade(id)).map_or(0.0, |s| s.fields.max_velocity);
        }
        r.selected = selected.contains(&c.key());
        // the aircraft's fields (of the complex unit)
        let cc = c.class();
        r.c_airplane = cc.is_some_and(|k| k.unit_class().fields.has_role(ee_data::unit_roles::Role::Airplane));
        r.c_hit_points = c.hit_points() as i32;
        r.c_commandable = c.commandable();
        r.c_on_tile = c.tile_xy().is_some();
        r.c_contained = c.container_id().is_some();
        r.c_disabled = c.complex_fields().is_disabled;
        r.c_has_previous_part = c.previous_part_key().is_some();
        r.c_goal_kind = c.goal().map(|(kind, _)| kind);
        r.c_family = cc.map(|k| k.family()).unwrap_or_default();
        r.c_ammo = cc.map_or(0, |k| k.unit_class().fields.ammo_type as u32);
        r.c_type = cc.map(|k| k.unit_type()).unwrap_or_default();
        r.c_max_hit_points =
            c.unit_fields().stats.and_then(|id| world.upgrade(id)).map_or(0, |s| s.fields.max_hit_points);
        if distances {
            let at = c.container().unwrap_or(c).location();
            r.distance = Ge3DPoint { x: at[0], y: at[1], z: 0.0 }.distance_to_squared(target);
        }
        out.push(r);
    }

    out
}

/// The result retains the form's reverse order. The sender pops from the back.
pub fn candidates(selection: UnitSelection, all: &[EeScreensHotKeyUnit]) -> Vec<(usize, u32)> {
    let UnitSelection { unit_type, idle_workers, idle_military, select_all } = selection;
    let special = unit_type == Some(known::unit::B_TOWN_CENTER);
    // the candidates: (record index, complex unit's id, selected), once per matching rule as the original
    let mut units: Vec<(usize, u32, bool)> = Vec::new();
    for (i, u) in all.iter().enumerate().filter(|(_, u)| u.has_complex && u.alive && u.on_tile) {
        let entry = (i, u.complex_id, u.selected);
        let citizen = u.category == EEUnitCategory::kUnitCategoryLandCitizen
            || u.category == EEUnitCategory::kUnitCategoryNavalCitizen;
        let idle = u.command == EEUnitActionID::kActionIdle;
        if idle_workers && idle_worker(u.category, u.command) {
            units.push(entry);
        }
        if idle_military && !citizen && idle && u.max_velocity > 0.0 {
            units.push(entry);
        }
        if special && (u.unit_type == known::unit::B_CAPITOL || u.unit_type == known::unit::B_TOWN_CENTER) {
            units.push(entry);
        }
        if unit_type == Some(known::unit::B_GRANARY) && u.unit_type == known::unit::B_GRANARY_IMPROVED {
            units.push(entry);
        }
        if !idle_workers && !idle_military && !special && unit_type == Some(u.unit_type) {
            units.push(entry);
        }
    }
    super::cycle::choose(&units, select_all)
}

/// The next idle citizen of the walk, nearest to the view first. `all` needs the distances.
pub fn next_idle_worker(walk: &mut super::cycle::Walk, all: &[EeScreensHotKeyUnit]) -> Option<(usize, u32)> {
    let living = || all.iter().enumerate().filter(|(_, u)| u.has_complex && u.alive && u.on_tile);
    let stops = living()
        .filter(|(_, u)| idle_worker(u.category, u.command))
        .map(|(index, u)| super::cycle::Stop { index, id: u.complex_id, distance: u.distance, selected: u.selected })
        .collect::<Vec<_>>();
    let selected = |id| living().any(|(_, u)| u.selected && u.complex_id == id);
    walk.next(&stops, selected).map(|stop| (stop.index, stop.id))
}

/// `IsSelectableAircraft`: a living, commandable, free aircraft of the kind (bombers, atomic bombers, two fighter
/// groups, space or planetary fighters); one inside a container only at full hit points.
pub fn selectable_aircraft(u: &EeScreensHotKeyUnit, kind: Aircraft) -> bool {
    if !u.has_complex || !u.c_airplane {
        return false;
    }
    let free = u.c_hit_points > 0
        && u.c_commandable
        && (u.c_on_tile || u.c_contained)
        && !u.c_disabled
        && !u.c_has_previous_part
        && u.c_goal_kind.is_none_or(|goal| goal == Some(EEUnitGoalKind::kGoalLocation));
    if !free {
        return false;
    }
    let ammo = u.c_ammo;
    let is = |family| u.c_family == family;
    let kind_matches = match kind {
        Aircraft::Bomber => is(known::family::BOMBER) && ammo == 0x1f,
        Aircraft::AtomicBomber => is(known::family::ATOMIC_BOMBER) && ammo == 0x1f,
        Aircraft::Fighter => is(known::family::AIRCRAFT) && ammo == 0xc,
        Aircraft::OtherFighter => is(known::family::AIRCRAFT) && (ammo == 0x28 || ammo == 0x1e || ammo == 0x29),
        Aircraft::Space => u.c_type == known::unit::SP15_SPACE_FIGHTER,
        Aircraft::Planetary => u.c_type == known::unit::A_FIGHTER15_PLANETARY_FIGHTER,
    };
    kind_matches && (!u.c_contained || u.c_hit_points == u.c_max_hit_points)
}

pub fn closest_aircraft(units: &[EeScreensHotKeyUnit], kind: Aircraft, replace: bool) -> Option<u32> {
    super::cycle::closest(
        units.iter().filter(|u| selectable_aircraft(u, kind)).map(|u| (u.unit_id, u.distance, u.selected)),
        replace,
    )
}
