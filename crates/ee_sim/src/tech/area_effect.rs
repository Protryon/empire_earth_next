//! The area effects (`Civilization Builder/EEAreaEffect.cpp`, `EEAreaEffectTemplate.cpp`, `EEAECloaking.cpp`,
//! `EEAEEconomy.cpp`, `EEAEHealing.cpp`, `EEAEMoraleFromBuildings.cpp`, `EEAEMoraleFromMilitaryHeroes.cpp` and the
//! inline kinds of `EEAEManager.cpp`; 0x27aa0b..0x27c8b9) as one record keyed by the template's kind.
//!
//! The eight C++ subclasses (healing, morale, calamity and conversion immunity, morale from buildings, morale from
//! military heroes, economy from units, cloaking) differed only in their slots' bodies; every slot is here, by kind:
//! [`strength`], [`level`], [`modify`], [`is_immunity`], [`covers`], `affects_cloak`,
//! [`mark_dirty`], `recount`, healing; the template's player and area tests ([`affects_player`],
//! [`affects_player_reversed`], [`is_within`]), its constructor and `Init` ([`template_reset`], [`template_init`]).
//! The area records own the live effects and evaluate map searches and building counts.
//! The screen host still supplies unit queries for coverage.

// the records keep the C++ member names; c_long is 32 bits on Windows
#![allow(clippy::unnecessary_cast)]

use crate::ids::{AreaEffectHandle, AreaMediaHandle, UnitHandle};
use crate::tech::ftol;
use crate::tech_consts::EEAreaEffectKind;
use crate::world::graphic_effects::GraphicEffectId;
use ee_base::math::types::Ge2DPoint;
use ee_base::math::um::lrintf;
use std::os::raw::c_char;

/// What a [`modify`] call changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AreaModify {
    /// The damage a unit takes (the morale kinds).
    Damage,
    /// The amount a citizen gathers (the economy).
    Gather,
    /// The cloaking's strength.
    Cloak,
}

/// How one player stands to another.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlayerRelation {
    /// Both ids name the same player.
    pub same: bool,
    /// The first is allied with the second.
    pub allied: bool,
    /// The first is at war with the second (`enemies[other] != 0`).
    pub at_war: bool,
}

/// The number of an area effect's or a template's kind in the captures and the saves, 0 for none.
pub fn kind_number(kind: Option<EEAreaEffectKind>) -> i32 {
    kind.map_or(0, |kind| kind as i32)
}

/// One area-effect template record of the area-effect table (`EEAreaEffectData`, ee/EEAreaEffectTemplate.h: 188
/// bytes, the same layout).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct EeAreaEffectData {
    pub name: [c_char; 104],
    pub id: i32,
    pub kind: i32,
    pub shape: i32,
    pub graphic_effect: i32,
    pub unit_set: i32,
    pub mode: i32,
    pub graphic_effect18: i32,
    pub media: i32,
    pub max_level: i32,
    pub level: i32,
    pub unused_value1: i32,
    pub unused_value2: i32,
    pub unused_value3: i32,
    pub radius: f32,
    pub red: f32,
    pub green: f32,
    pub blue: f32,
    pub alpha: f32,
    pub unused_float: f32,
    pub unused_flag1: bool,
    pub unused_flag2: bool,
    pub unused_flag3: bool,
    pub unused_flag4: bool,
    pub unused_flag5: bool,
    pub pad: [u8; 3],
}

const _: () = assert!(std::mem::size_of::<EeAreaEffectData>() == 188);

impl EeAreaEffectData {
    /// Decode a little-endian database record without copying padding or
    /// constructing an invalid Rust boolean from a noncanonical flag.
    pub fn from_db_bytes(bytes: &[u8; std::mem::size_of::<Self>()]) -> Self {
        use std::mem::offset_of;
        let word = |at: usize| bytes[at..at + 4].try_into().unwrap();
        Self {
            name: std::array::from_fn(|i| bytes[offset_of!(Self, name) + i] as c_char),
            id: i32::from_le_bytes(word(offset_of!(Self, id))),
            kind: i32::from_le_bytes(word(offset_of!(Self, kind))),
            shape: i32::from_le_bytes(word(offset_of!(Self, shape))),
            graphic_effect: i32::from_le_bytes(word(offset_of!(Self, graphic_effect))),
            unit_set: i32::from_le_bytes(word(offset_of!(Self, unit_set))),
            mode: i32::from_le_bytes(word(offset_of!(Self, mode))),
            graphic_effect18: i32::from_le_bytes(word(offset_of!(Self, graphic_effect18))),
            media: i32::from_le_bytes(word(offset_of!(Self, media))),
            max_level: i32::from_le_bytes(word(offset_of!(Self, max_level))),
            level: i32::from_le_bytes(word(offset_of!(Self, level))),
            unused_value1: i32::from_le_bytes(word(offset_of!(Self, unused_value1))),
            unused_value2: i32::from_le_bytes(word(offset_of!(Self, unused_value2))),
            unused_value3: i32::from_le_bytes(word(offset_of!(Self, unused_value3))),
            radius: f32::from_le_bytes(word(offset_of!(Self, radius))),
            red: f32::from_le_bytes(word(offset_of!(Self, red))),
            green: f32::from_le_bytes(word(offset_of!(Self, green))),
            blue: f32::from_le_bytes(word(offset_of!(Self, blue))),
            alpha: f32::from_le_bytes(word(offset_of!(Self, alpha))),
            unused_float: f32::from_le_bytes(word(offset_of!(Self, unused_float))),
            unused_flag1: bytes[offset_of!(Self, unused_flag1)] != 0,
            unused_flag2: bytes[offset_of!(Self, unused_flag2)] != 0,
            unused_flag3: bytes[offset_of!(Self, unused_flag3)] != 0,
            unused_flag4: bytes[offset_of!(Self, unused_flag4)] != 0,
            unused_flag5: bytes[offset_of!(Self, unused_flag5)] != 0,
            pad: std::array::from_fn(|i| bytes[offset_of!(Self, pad) + i]),
        }
    }
}

impl Default for EeAreaEffectData {
    fn default() -> Self {
        Self {
            name: [0; 104],
            id: 0,
            kind: 0,
            shape: 0,
            graphic_effect: 0,
            unit_set: 0,
            mode: 0,
            graphic_effect18: 0,
            media: 0,
            max_level: 0,
            level: 0,
            unused_value1: 0,
            unused_value2: 0,
            unused_value3: 0,
            radius: 0.0,
            red: 0.0,
            green: 0.0,
            blue: 0.0,
            alpha: 0.0,
            unused_float: 0.0,
            unused_flag1: false,
            unused_flag2: false,
            unused_flag3: false,
            unused_flag4: false,
            unused_flag5: false,
            pad: [0; 3],
        }
    }
}

/// A template's numbers (`EEAreaEffectTemplate`'s members under their C++ names; its graphic effects and media are
/// C++ members). The color (the original's `GEColor color`) is `color_red`, `color_green`, `color_blue`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeAreaEffectTemplateFields {
    /// Which effect `CreateAreaEffect` makes (none for a number of the table that names no kind).
    pub kind: Option<EEAreaEffectKind>,
    /// The area's shape: 1 a square, 2 a circle.
    pub shape: i32,
    /// The players it affects: 1 the owner, 2 its allies, 3 its enemies, 4 everyone.
    pub mode: i32,
    /// The radius in tiles, scaled by the owner unit's area-effect scale (0 or less: everywhere).
    pub radius: f32,
    pub color_alpha: f32,
    pub id: i32,
    /// The unit set it covers (`EEUnitSetManager`; 4: no continent test).
    pub unit_set: i32,
    /// The cloaking's strength; the morale from buildings' cap before the variant's bonus.
    pub max_level: i32,
    /// The healing's hit points per second, the morale's level.
    pub level: i32,
    pub l44: i32,
    pub l48: i32,
    pub l4c: i32,
    pub red: f32,
    pub green: f32,
    pub blue: f32,
    pub alpha: f32,
    pub f60: f32,
    pub b64: bool,
    pub b65: bool,
    pub b66: bool,
    pub b67: bool,
    pub b68: bool,
    pub color_red: f32,
    pub color_green: f32,
    pub color_blue: f32,
}

/// An area effect's members (`EEAreaEffect` and its kinds' members, by their C++ names).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeAreaEffectFields {
    /// The template's kind when the effect was made: the original's class.
    pub kind: Option<EEAreaEffectKind>,
    /// The owner's player id.
    pub player: i32,
    /// The morale from buildings' cap (the template's maximum level plus the game variant's morale bonus).
    pub max: i32,
    /// The morale from buildings' count of buildings.
    pub count: i32,
    /// The morale from buildings' recount flag.
    pub dirty: bool,
    /// The location (= 0, 0; `EEUnitAreaEffectList::MoveAndUpdate` assigns it).
    pub location: Ge2DPoint,
    /// The owner unit (referenced; NULL until `SetUnit`).
    pub unit: Option<UnitHandle>,
}

/// The reference count of an area effect or a template, their first base (player/tech round 8: both are
/// Rust-owned objects held by the world's area records; no vtable).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeAreaEffectCount {
    pub reference_count: u32,
}

/// Which list to access on a unit. Hosts resolve the unit afresh for each
/// operation, so reentrant callbacks never retain a pointer into the arena.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnitEffectList {
    Generated,
    Affecting,
}

impl UnitEffectList {
    pub fn get(self, unit: &crate::world::unit_fields::EeUnitsComplexUnitFields) -> &EeAreaEffectList {
        match self {
            Self::Generated => &unit.area_effects,
            Self::Affecting => &unit.affecting_area_effects,
        }
    }

    pub fn get_mut(self, unit: &mut crate::world::unit_fields::EeUnitsComplexUnitFields) -> &mut EeAreaEffectList {
        match self {
            Self::Generated => &mut unit.area_effects,
            Self::Affecting => &mut unit.affecting_area_effects,
        }
    }
}

/// Each entry represents one retained reference. The host releases references
/// before erasing a list, outside of any unit borrow.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EeAreaEffectList {
    pub items: Vec<AreaEffectHandle>,
}

impl EeAreaEffectList {
    pub fn items(&self) -> &[AreaEffectHandle] {
        &self.items
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn clear(&mut self) {
        self.items = Vec::new();
    }
}

/// Database indices stay stable across missing templates.
pub type EeAreaEffectTemplateList = Vec<Option<crate::world::heads::AreaTemplate>>;

/// A template's graphic effects (referenced) and sound media (`EEMedia::Get`; not referenced): were C++ members.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeAreaEffectTemplateLinks {
    /// +0x14 (`EEComplexUnit::GetEffect` hands it out, `ShowOn` plays it on a unit)
    pub graphic_effect: Option<GraphicEffectId>,
    /// +0x18
    pub graphic_effect18: Option<GraphicEffectId>,
    /// +0x1c
    pub media: Option<AreaMediaHandle>,
}

/// The host calls. "Target" is the unit the slot was given (the covered, cloaked unit), "owner" the
/// effect's own unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeAreaEffectOp {
    /// Whether the target's unit type is in unit set `a` (`gUnitSetManager.Contains`).
    TargetInSet = 0,
    /// Whether player `a`'s tech tree node of the target's class technology is of kind 4.
    TargetTechKind4 = 1,
    /// Players `a` and `b` (ids into the world's table): `relation`.
    Relation = 2,
    /// Whether the target is built.
    TargetBuilt = 3,
    /// Whether the target can be healed (`IsRepairable`).
    TargetRepairable = 4,
    /// The target's position (x, y of its physical model's location).
    TargetPosition = 5,
    /// The continent of tile (`a`, `b`) for the ground paths: value.
    Continent = 6,
    /// ok when the target is a space dock or turret carried by a complex unit: value that unit's planet.
    TargetCarrierPlanet = 7,
    /// ok when the effect has an owner unit: x its area-effect scale.
    OwnerScale = 14,
    /// The owner's hit points: value.
    OwnerHitPoints = 15,
    /// The owner's leadership: x.
    OwnerLeadership = 16,
    /// The owner class's garrison bonus: x.
    OwnerGarrisonBonus = 17,
}

/// One host call.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EeAreaEffectCall {
    pub op: EeAreaEffectOp,
    pub a: i32,
    pub b: i32,
}

impl EeAreaEffectCall {
    pub fn new(op: EeAreaEffectOp) -> Self {
        EeAreaEffectCall { op, a: 0, b: 0 }
    }
    fn ab(op: EeAreaEffectOp, a: i32, b: i32) -> Self {
        EeAreaEffectCall { a, b, ..Self::new(op) }
    }
}

/// The host's answer.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeAreaEffectReply {
    pub ok: bool,
    pub value: i32,
    pub relation: PlayerRelation,
    pub x: f32,
    pub y: f32,
}

/// The world, as the C++ answers an area effect's calls (a test host in the tests).
pub trait AreaEffectHost {
    fn call(&mut self, call: &EeAreaEffectCall) -> EeAreaEffectReply;
}

fn ask<H: AreaEffectHost>(h: &mut H, op: EeAreaEffectOp) -> EeAreaEffectReply {
    h.call(&EeAreaEffectCall::new(op))
}

/// Whether `kind` is one `CreateAreaEffect` makes an effect for (else it returns NULL).
pub fn known_kind(kind: i32) -> bool {
    EEAreaEffectKind::from_id(kind as u32).is_some()
}

/// The constructor of the kind's effect: the morale from buildings' cap and its first recount pending.
pub fn init(kind: EEAreaEffectKind, template_max_level: i32, morale_bonus: i32) -> EeAreaEffectFields {
    let mut e = EeAreaEffectFields { kind: Some(kind), ..EeAreaEffectFields::default() };
    if kind == EEAreaEffectKind::kAreaEffectMoraleFromBuildings {
        e.max = template_max_level.wrapping_add(morale_bonus);
        e.dirty = true;
    }
    e
}

/// Whether two effects of these kinds count as one in a unit's list (`EEUnitAreaEffectList::AddAreaEffect`: the
/// same kind, or both of the three morale kinds).
pub fn same_group(kind: Option<EEAreaEffectKind>, other: Option<EEAreaEffectKind>) -> bool {
    let morale = |k| {
        matches!(
            k,
            Some(
                EEAreaEffectKind::kAreaEffectMorale
                    | EEAreaEffectKind::kAreaEffectMoraleFromBuildings
                    | EEAreaEffectKind::kAreaEffectMoraleFromMilitaryHeroes
            )
        )
    };
    kind == other || (morale(kind) && morale(other))
}

/// The template's constructor 0x27c0f3 (its id is left as it was: 0 here; `Init` sets it).
pub fn template_reset() -> EeAreaEffectTemplateFields {
    EeAreaEffectTemplateFields {
        kind: None,
        shape: 1,
        mode: 2,
        radius: 1.0,
        color_alpha: 0.15,
        id: 0,
        unit_set: -1,
        max_level: -1,
        level: -1,
        l44: -1,
        l48: -1,
        l4c: -1,
        red: -1.0,
        green: -1.0,
        blue: -1.0,
        alpha: -1.0,
        f60: -1.0,
        b64: false,
        b65: false,
        b66: false,
        b67: false,
        b68: false,
        color_red: 1.0,
        color_green: 1.0,
        color_blue: 1.0,
    }
}

/// `Init` 0x27c489's numbers from a record (the graphic effects and media are the C++'s).
pub fn template_init(t: &mut EeAreaEffectTemplateFields, d: &EeAreaEffectData) {
    t.kind = EEAreaEffectKind::from_id(d.kind as u32);
    t.id = d.id as i32;
    t.radius = d.radius;
    t.shape = d.shape as i32;
    t.mode = d.mode as i32;
    t.unit_set = d.unit_set as i32;
    t.max_level = d.max_level as i32;
    t.level = d.level as i32;
    t.l44 = d.unused_value1 as i32;
    t.l48 = d.unused_value2 as i32;
    t.l4c = d.unused_value3 as i32;
    t.red = d.red;
    t.green = d.green;
    t.blue = d.blue;
    t.alpha = d.alpha;
    t.f60 = d.unused_float;
    t.b64 = d.unused_flag1;
    t.b65 = d.unused_flag2;
    t.b66 = d.unused_flag3;
    t.b67 = d.unused_flag4;
    t.b68 = d.unused_flag5;
    t.color_red = t.red;
    t.color_green = t.green;
    t.color_blue = t.blue;
    t.color_alpha = t.alpha;
}

/// `AffectsPlayer` 0x27c1c5: player `other` counts for `player` under the template's mode (4 everyone, 1 itself, 2
/// its allies, 3 the players it is at war with).
pub fn affects_player<H: AreaEffectHost>(h: &mut H, t: &EeAreaEffectTemplateFields, player: i32, other: i32) -> bool {
    let r = h.call(&EeAreaEffectCall::ab(EeAreaEffectOp::Relation, player, other)).relation;
    match t.mode {
        4 => true,
        1 => player == other,
        2 => r.allied,
        3 => !r.same && r.at_war,
        _ => false,
    }
}

/// `AffectsPlayerReversed` 0x27c233: `other` falls outside the mode (1 the others, 2 the enemies, 3 the friends:
/// itself or not at war).
pub fn affects_player_reversed<H: AreaEffectHost>(
    h: &mut H,
    t: &EeAreaEffectTemplateFields,
    player: i32,
    other: i32,
) -> bool {
    let r = h.call(&EeAreaEffectCall::ab(EeAreaEffectOp::Relation, player, other)).relation;
    let friendly = r.same || !r.at_war;
    match t.mode {
        1 => player != other,
        2 => !friendly,
        3 => friendly,
        _ => false,
    }
}

/// `IsWithin` 0x27c334: `point` lies in the square or circle of `scale` times the radius around `center`, and on
/// `center`'s continent unless the unit set is 4 (a space dock or turret `target` carried by a unit also passes on
/// that unit's planet; `has_target`: the C++ passed a unit).
pub fn is_within<H: AreaEffectHost>(
    h: &mut H,
    t: &EeAreaEffectTemplateFields,
    center: Ge2DPoint,
    point: Ge2DPoint,
    scale: f32,
    has_target: bool,
) -> bool {
    let range = scale * t.radius;
    if t.radius <= 0.0 {
        return true;
    }
    if t.shape == 1 {
        let dx = (center.x - point.x).abs();
        let dy = (center.y - point.y).abs();
        if dx > range || dy > range {
            return false;
        }
    } else if t.shape != 2 || point.distance_to(center) > range {
        return false;
    }
    let mut result = true;
    if t.unit_set != 4 {
        let continent = h.call(&EeAreaEffectCall::ab(EeAreaEffectOp::Continent, ftol(point.x), ftol(point.y))).value;
        if continent != 0 {
            let other = h.call(&EeAreaEffectCall::ab(EeAreaEffectOp::Continent, ftol(center.x), ftol(center.y))).value;
            if continent != other {
                result = false;
                if has_target {
                    let r = ask(h, EeAreaEffectOp::TargetCarrierPlanet);
                    if r.ok {
                        result = continent == r.value;
                    }
                }
            }
        }
    }
    result
}

/// `GetScale` 0x27c0b7: the owner unit's area-effect scale, 1 without one.
pub fn scale<H: AreaEffectHost>(h: &mut H) -> f32 {
    let r = ask(h, EeAreaEffectOp::OwnerScale);
    if r.ok {
        r.x
    } else {
        1.0
    }
}

/// `GetRadius` 0x27c0a0: the template's radius times the scale.
pub fn radius<H: AreaEffectHost>(h: &mut H, t: &EeAreaEffectTemplateFields) -> f32 {
    let s = scale(h);
    t.radius * s
}

/// The economy's rate (`EEAEEconomyFromUnits::GetRate` 0x27ac9e): the garrison bonus as `min(max(0, b), 10)`.
fn economy_rate<H: AreaEffectHost>(h: &mut H) -> f32 {
    let b = ask(h, EeAreaEffectOp::OwnerGarrisonBonus).x;
    let low = if 0.0 > b { 0.0 } else { b };
    if low < 10.0 {
        low
    } else {
        10.0
    }
}

/// The morale kinds' level (slot +0x4c): the template's level, the counted buildings up to the cap, the hero's
/// leadership while it lives.
pub fn level<H: AreaEffectHost>(h: &mut H, e: &EeAreaEffectFields, t: &EeAreaEffectTemplateFields) -> i32 {
    match e.kind {
        Some(EEAreaEffectKind::kAreaEffectMoraleFromBuildings) => {
            if e.count < e.max {
                e.count
            } else {
                e.max
            }
        }
        Some(EEAreaEffectKind::kAreaEffectMoraleFromMilitaryHeroes) => {
            if ask(h, EeAreaEffectOp::OwnerHitPoints).value > 0 {
                lrintf(ask(h, EeAreaEffectOp::OwnerLeadership).x) as i32
            } else {
                0
            }
        }
        _ => t.level,
    }
}

/// `GetStrength` (slot +0x18): which of two effects of a kind a unit keeps.
pub fn strength<H: AreaEffectHost>(h: &mut H, e: &EeAreaEffectFields, t: &EeAreaEffectTemplateFields) -> i32 {
    match e.kind {
        Some(EEAreaEffectKind::kAreaEffectHealing) => t.level,
        Some(
            EEAreaEffectKind::kAreaEffectMorale
            | EEAreaEffectKind::kAreaEffectMoraleFromBuildings
            | EEAreaEffectKind::kAreaEffectMoraleFromMilitaryHeroes,
        ) => level(h, e, t),
        Some(EEAreaEffectKind::kAreaEffectEconomyFromUnits) => ftol(economy_rate(h) * 10.0) as i32,
        Some(EEAreaEffectKind::kAreaEffectCloaking) => t.max_level,
        _ => 0,
    }
}

/// `Modify` (slot +0x30): the morale kinds lessen damage taken by a tenth per level (0..10), the economy scales a
/// gather amount by its rate (0..10), the cloaking answers its strength; `None` when the kind leaves the value.
pub fn modify<H: AreaEffectHost>(
    h: &mut H,
    e: &EeAreaEffectFields,
    t: &EeAreaEffectTemplateFields,
    what: AreaModify,
    value: i32,
) -> Option<i32> {
    match e.kind {
        Some(
            EEAreaEffectKind::kAreaEffectMorale
            | EEAreaEffectKind::kAreaEffectMoraleFromBuildings
            | EEAreaEffectKind::kAreaEffectMoraleFromMilitaryHeroes,
        ) if what == AreaModify::Damage => {
            let l = level(h, e, t);
            let capped = if l > 10 { 10 } else { l };
            let l = if 0 > capped { 0 } else { capped };
            Some(value.wrapping_sub(lrintf(value as f32 * (l as f32 / 10.0)) as i32))
        }
        Some(EEAreaEffectKind::kAreaEffectEconomyFromUnits) if what == AreaModify::Gather => {
            let rate = economy_rate(h);
            let capped = if rate > 10.0 { 10.0 } else { rate };
            let rate = if 0.0 > capped { 0.0 } else { capped };
            Some(lrintf(rate * value as f32) as i32)
        }
        Some(EEAreaEffectKind::kAreaEffectCloaking) if what == AreaModify::Cloak => Some(strength(h, e, t)),
        _ => None,
    }
}

/// `IsImmunity` (slot +0x20): the two immunities.
pub fn is_immunity(e: &EeAreaEffectFields) -> bool {
    matches!(
        e.kind,
        Some(EEAreaEffectKind::kAreaEffectCalamityImmunity | EEAreaEffectKind::kAreaEffectConversionImmunity)
    )
}

/// The target's position as the area tests take it.
fn target_position<H: AreaEffectHost>(h: &mut H) -> Ge2DPoint {
    let r = ask(h, EeAreaEffectOp::TargetPosition);
    Ge2DPoint { x: r.x, y: r.y }
}

/// `CoversUnit` 0x27c28e (the base's `Covers`): the target is in the unit set, its owner `owner` is affected, it is
/// built, and it lies in the area around `point`.
fn covers_unit<H: AreaEffectHost>(
    h: &mut H,
    t: &EeAreaEffectTemplateFields,
    player: i32,
    owner: i32,
    point: Ge2DPoint,
    scale: f32,
) -> bool {
    if !h.call(&EeAreaEffectCall::ab(EeAreaEffectOp::TargetInSet, t.unit_set as i32, 0)).ok
        || !affects_player(h, t, player, owner)
        || !ask(h, EeAreaEffectOp::TargetBuilt).ok
    {
        return false;
    }
    if t.radius > 0.0 {
        let center = target_position(h);
        is_within(h, t, center, point, scale, true)
    } else {
        true
    }
}

/// `Covers` (slot +0x08) for the target owned by player `owner`: the healing only repairable units, the cloaking
/// without the built test and not units whose technology is a kind-4 node of `player`'s tree.
pub fn covers<H: AreaEffectHost>(
    h: &mut H,
    e: &EeAreaEffectFields,
    t: &EeAreaEffectTemplateFields,
    player: i32,
    owner: i32,
    point: Ge2DPoint,
) -> bool {
    match e.kind {
        Some(EEAreaEffectKind::kAreaEffectCloaking) => {
            if !h.call(&EeAreaEffectCall::ab(EeAreaEffectOp::TargetInSet, t.unit_set as i32, 0)).ok {
                return false;
            }
            if h.call(&EeAreaEffectCall::ab(EeAreaEffectOp::TargetTechKind4, player, 0)).ok
                || !affects_player(h, t, player, owner)
            {
                return false;
            }
            if t.radius > 0.0 {
                let center = target_position(h);
                let s = scale(h);
                is_within(h, t, center, point, s, true)
            } else {
                true
            }
        }
        Some(EEAreaEffectKind::kAreaEffectHealing) => {
            if !ask(h, EeAreaEffectOp::TargetRepairable).ok {
                return false;
            }
            let s = scale(h);
            covers_unit(h, t, player, owner, point, s)
        }
        _ => {
            let s = scale(h);
            covers_unit(h, t, player, owner, point, s)
        }
    }
}

/// Cloaking grants cloakability on application and restores the unit's own
/// setting on removal.
pub(crate) fn affects_cloak(e: &EeAreaEffectFields) -> bool {
    e.kind == Some(EEAreaEffectKind::kAreaEffectCloaking)
}

/// An idle unit's camouflage timer uses the high bit as a flag.
pub(crate) fn camouflage_active(idle: bool, timer: u32, hidden: bool) -> bool {
    hidden || idle && timer & 0x7fff_ffff == 0
}

/// `MarkDirty` (slot +0x3c): the morale from buildings recounts at its next `Recount`.
pub fn mark_dirty(e: &mut EeAreaEffectFields) {
    if e.kind == Some(EEAreaEffectKind::kAreaEffectMoraleFromBuildings) {
        e.dirty = true;
    }
}

pub(crate) struct BuildingSearch {
    pub rect: (i32, i32, i32, i32),
    circle: Option<(i32, i32, f32)>,
}

impl BuildingSearch {
    pub fn includes(&self, tile: (i64, i64), size: i64) -> bool {
        let (x, y) = tile;
        if let Some((cx, cy, range)) = self.circle {
            let dx = cx.wrapping_sub(x as i32);
            let dy = cy.wrapping_sub(y as i32);
            dx.wrapping_mul(dx) as f32 + dy.wrapping_mul(dy) as f32 <= range
        } else {
            let (l, t, r, b) = self.rect;
            i64::from(l) < x + size && i64::from(r) >= x && i64::from(t) < y + size && i64::from(b) >= y
        }
    }
}

/// `Recount` 0x27b95b (slot +0x44; the morale from buildings): when flagged, the owner's buildings in the square or
/// circle around `location`, up to the cap.
pub(crate) fn recount<H: AreaEffectHost>(
    h: &mut H,
    e: &mut EeAreaEffectFields,
    t: &EeAreaEffectTemplateFields,
    location: Ge2DPoint,
    count_buildings: impl FnOnce(BuildingSearch) -> i32,
) {
    if e.kind != Some(EEAreaEffectKind::kAreaEffectMoraleFromBuildings) {
        return;
    }
    let tile_x = ftol(location.x);
    let tile_y = ftol(location.y);
    let shape = t.shape;
    let r = lrintf(radius(h, t));
    if !e.dirty {
        return;
    }
    let dx = location.x - tile_x as f32;
    let dy = location.y - tile_y as f32;
    let (top, left, right, bottom) = if dx > 0.25 && dx < 0.75 && dy > 0.25 && dy < 0.75 {
        (tile_y.wrapping_sub(r), tile_x.wrapping_sub(r), r.wrapping_add(tile_x), tile_y.wrapping_add(r))
    } else {
        (
            tile_y.wrapping_sub(r),
            tile_x.wrapping_sub(r),
            r.wrapping_add(tile_x).wrapping_sub(1),
            tile_y.wrapping_add(r).wrapping_sub(1),
        )
    };
    let circle = (shape != 1).then(|| {
        let range = radius(h, t);
        (tile_x, tile_y, range * range)
    });
    let mut count = count_buildings(BuildingSearch { rect: (left, top, right, bottom), circle });
    let limited = if e.max < count { e.max } else { count };
    if limited < 0 {
        count = 0;
    } else if e.max < count {
        count = e.max;
    }
    e.dirty = false;
    e.count = count;
}

/// `Tick` (slot +0x48; the healing 0x27ad56): a living target gains the level per second of `elapsed` (in ms; at
/// least 1), up to its maximum; nothing during a cinematic.
pub(super) fn healed_points((current, max): (i32, i32), cinematic: bool, level: i32, elapsed: f32) -> Option<i32> {
    if current <= 0 || cinematic {
        return None;
    }
    let heal = lrintf(level as f32 * (elapsed * 0.001)).max(1);
    Some(current.wrapping_add(heal).min(max))
}

/// `Checksum` 0x27c073 (slot +0x14): the location's coordinates as their bit patterns, the player and the owner
/// unit's id (0 without one), summed as `long`.
pub fn checksum(e: &EeAreaEffectFields, location: Ge2DPoint, unit_id: i32) -> i32 {
    let sum = (location.x.to_bits() as i32 as i32).wrapping_add(location.y.to_bits() as i32 as i32);
    e.player.wrapping_add(unit_id).wrapping_add(sum)
}

#[cfg(test)]
#[path = "area_effect_tests.rs"]
mod tests;
