//! Class construction and registration. Resolve media from a single database row and
//! apply unit-set flags after related classes have been linked. Effects are still
//! referenced individually in constructor order before being stored.

// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::ids::ClassId;
use crate::units::kinds::EE_UNIT_CLASS_KINDS;
use crate::units::uc_body::*;
use crate::units::uc_create::*;
use crate::units::uc_media::*;
use crate::units::unit_class_fields::EeUnitsUnitClassFillIn;

// ---- the statements (600..699)
/// `class->mPhysicsModel = ` model `a`
pub const EE_UNITS_UC_SET_PHYSICS_MODEL: i32 = 600;
/// the record's `mNumAttributes`
pub const EE_UNITS_UC_RECORD_ATTRIBUTES: i32 = 601;
/// `class->mResearchTechnologies.resize(b)`
pub const EE_UNITS_UC_RESEARCH_RESIZE: i32 = 602;
/// `class->mResearchTechnologies[b] = record->mAttributes[b]`
pub const EE_UNITS_UC_RESEARCH_SET: i32 = 603;
/// `record->mLineOfSight > kMaxLineOfSight`
pub const EE_UNITS_UC_LOS_TOO_FAR: i32 = 610;
/// `ESDebugOut(` the line of sight's warning `)`
pub const EE_UNITS_UC_LOS_WARNING: i32 = 611;
/// `class->mAIScriptName.Copy(record->mAIScriptName, ...)`
pub const EE_UNITS_UC_COPY_SCRIPT_NAME: i32 = 612;
/// `class->mName.Copy(record->mName, ...)`
pub const EE_UNITS_UC_COPY_NAME: i32 = 613;
/// `EEAnimal::Find(record->mUnitType)`
pub const EE_UNITS_UC_FIND_ANIMAL: i32 = 614;
/// animal `a`'s `mAnimalID`
pub const EE_UNITS_UC_ANIMAL_ID: i32 = 615;
/// `gTechTree.Get(record->mTechnology)`
pub const EE_UNITS_UC_RECORD_TECH_NODE: i32 = 616;
/// node `a`'s `mEpoch`
pub const EE_UNITS_UC_NODE_EPOCH: i32 = 617;
/// `class->GetNumResearchTechnologies()`
pub const EE_UNITS_UC_NUM_RESEARCH: i32 = 618;
/// `gTechTree.Get(class->mResearchTechnologies[b])`
pub const EE_UNITS_UC_RESEARCH_TECH_NODE: i32 = 619;
/// `class->mImprovements = ` the record's upgrade table
pub const EE_UNITS_UC_SET_IMPROVEMENTS: i32 = 620;
/// effect `a`'s `Reference()`
pub const EE_UNITS_UC_EFFECT_REFERENCE: i32 = 622;
/// the class's effect `b` (the constructor's order) `=` effect `a`
pub const EE_UNITS_UC_SET_EFFECT: i32 = 623;
/// `class->mAIScriptName.GetLength()`
pub const EE_UNITS_UC_SCRIPT_NAME_LENGTH: i32 = 624;
/// `class->mAIScript = EEUnitAction::GetScript(class->mAIScriptName)`
pub const EE_UNITS_UC_SET_AI_SCRIPT: i32 = 625;
/// `class->mAIScript`
pub const EE_UNITS_UC_AI_SCRIPT: i32 = 626;
/// `ee_units_unit_class_fill(static_cast<EeUnitsUnitClassFields*>(class), record, the fill input at a)`
pub const EE_UNITS_UC_CLASS_FILL: i32 = 627;
/// `class->mBehavior = EEUnitBehavior::sTable[record->mBehavior]`
pub const EE_UNITS_UC_SET_CLASS_BEHAVIOR: i32 = 628;
/// `ESVERIFY_AT(b != 0, c)`
pub const EE_UNITS_UC_VERIFY: i32 = 641;
/// `gDatabaseObjects.GetCount()`
pub const EE_UNITS_UC_DB_COUNT: i32 = 645;
/// `gDatabaseObjects.GetEntry(b)->mRecord`
pub const EE_UNITS_UC_DB_RECORD: i32 = 646;
/// record `a`'s `mIsEnabled`
pub const EE_UNITS_UC_RECORD_ENABLED: i32 = 647;
/// record `a`'s `mUnitType`
pub const EE_UNITS_UC_RECORD_TYPE: i32 = 648;
/// record `a`'s `mCategory`
pub const EE_UNITS_UC_RECORD_CATEGORY: i32 = 649;
/// `gUnitClassTable.assign(b, NULL)`
pub const EE_UNITS_UC_TABLE_ASSIGN: i32 = 650;
/// `new EEUnitClass(b >= 0, record a, b >= 0 ? gPhysicsModels[b] : NULL)`
pub const EE_UNITS_UC_NEW_CLASS: i32 = 651;
/// `EEUnitClass::RegisterUnitClass(class a)`
pub const EE_UNITS_UC_REGISTER_CLASS: i32 = 652;
/// record `a`'s related type `b` (projectile, scaffolding, death, death spawn, packed, remains)
pub const EE_UNITS_UC_RECORD_RELATED: i32 = 653;
/// class `a`'s related class `b` `= gUnitClassTable[c]`
pub const EE_UNITS_UC_SET_RELATED: i32 = 654;
/// class `a`'s related class `b`'s `Reference()`
pub const EE_UNITS_UC_REFERENCE_RELATED: i32 = 655;
/// `gDatabaseObjects.Clear()`
pub const EE_UNITS_UC_DB_CLEAR: i32 = 666;
/// `std::sort(EEUnitClass::sUnitTypes, EEUnitClassNameLess())`
pub const EE_UNITS_UC_SORT_TYPES: i32 = 667;

/// Presentation and area effect queries during gameplay.
pub enum UnitClassRequest {
    EffectCovers { effect: usize, player: u32, unit: usize, point: [f32; 2] },
    InView(usize),
    ResetGroupPanel,
}

/// Read a registered dbobjects row by value. Its address identifies a byte
/// buffer, whose alignment is not guaranteed to match `DbUnitClass`.
pub(super) struct ClassRow([u8; ee_data::tables::EE_DATA_OBJECT_RECORD]);

impl ClassRow {
    #[cfg(not(test))]
    pub(super) fn get(handle: u64) -> Option<Self> {
        ee_data::tables::object_bytes_by_addr(handle as usize).map(Self)
    }

    pub(super) fn name(&self) -> &[u8] {
        let start = core::mem::offset_of!(ee_data::tables::DbUnitClass, mName);
        &self.0[start..start + 100]
    }

    pub(super) fn script(&self) -> &[u8] {
        let start = core::mem::offset_of!(ee_data::tables::DbUnitClass, mAIScriptName);
        &self.0[start..start + 52]
    }

    /// Match the class name copy's NUL termination and UTF-8 substitution.
    fn script_name(&self) -> std::borrow::Cow<'_, str> {
        let bytes = self.script().split(|&b| b == 0).next().unwrap_or_default();
        String::from_utf8_lossy(bytes)
    }

    pub(super) fn technology(&self) -> i32 {
        let off = core::mem::offset_of!(ee_data::tables::DbUnitClass, mTechnology);
        i32::from_le_bytes(self.0[off..off + 4].try_into().unwrap())
    }

    pub(super) fn research(&self, index: usize) -> Option<i32> {
        if index >= 200 {
            return None;
        }
        let off = core::mem::offset_of!(ee_data::tables::DbUnitClass, mAttributes) + index * 4;
        Some(i32::from_le_bytes(self.0[off..off + 4].try_into().unwrap()))
    }
}

/// Class construction runs before registration. The same operation must also
/// resolve registered classes when the game later loads their media.
pub(super) enum ClassOp<'a> {
    Resize(usize),
    Research(usize, i32),
    Name(&'a [u8]),
    ScriptName(&'a [u8]),
    Script(usize),
    Count,
    Technology(usize),
    ScriptLength,
    MediaLoaded(bool),
    LandBuilding(bool),
    Allocate,
    Assign(usize),
    Register(ClassId, u64),
}

impl ClassOp<'_> {
    #[cfg(not(test))]
    pub(super) fn run(self, handle: u64) -> Option<i64> {
        crate::world::game_hooks::with_world_mut(|world| self.apply(world.unit_classes_mut(), handle))
    }

    fn apply(self, classes: &mut crate::world::UnitClassTable, handle: u64) -> Option<i64> {
        match self {
            Self::Allocate => return Some(classes.alloc_pending() as i64),
            Self::Assign(count) => classes.assign_slots(count),
            Self::Register(id, value) => classes.set_slot(id, value),
            op => {
                let class = classes.by_handle_mut(handle)?;
                match op {
                    Self::Resize(count) => class.resize_research(count),
                    Self::Research(i, value) => class.set_research(i, value),
                    Self::Name(bytes) => class.set_name_bytes(bytes),
                    Self::ScriptName(bytes) => class.set_ai_script_name_bytes(bytes),
                    Self::Script(script) => {
                        class.links.mAIScript = crate::world::unit_class_fields::AiScriptHandle::from_raw(script)
                    }
                    Self::Count => return Some(class.research_technologies().len() as i64),
                    Self::Technology(i) => return class.research_technologies().get(i).copied().map(i64::from),
                    Self::ScriptLength => return Some(class.ai_script_name_len() as i64),
                    Self::LandBuilding(land) => class.fields.mIsLandBuildingClass = land,
                    Self::MediaLoaded(loaded) => class.is_media_loaded = loaded,
                    _ => unreachable!(),
                }
            }
        }
        Some(0)
    }
}

/// The class's effects (the constructor's order)
const EFFECTS: usize = crate::world::unit_class_fields::EE_UNIT_CLASS_EFFECTS;
/// The related classes (projectile, scaffolding, death, death spawn, packed, remains)
const RELATED: i64 = 6;
const CATEGORIES: u64 = 0x23;
/// Each category's physics model (an index into gPhysicsModels; -1: an ambient or resource class, which is not
/// complex and has none): the EEUC* constructors' arguments (the land 0, airplane 1, helicopter 2, naval 4,
/// submerged naval 5, projectile 6, missile 7, building 8, sea animal 9, air animal 10 and space 11 models).
const MODEL_BY_CATEGORY: [i8; 0x23] = [
    -1, -1, 8, 1, 4, 0, 0, 2, 0, 6, 5, 6, 7, 0, 4, 0, // ambient .. land 15
    0, 2, 4, 8, 7, 4, 4, 0, 0, 8, 2, 9, 10, 8, 8, 11, // land transport .. spaceship
    11, 11, 1, // space building, space transport, planet spaceship
];

/// Class-only operations that need the class table or media catalogs.
pub trait ClassHost: UcHost {
    /// Install the button, model and sounds. Return the record's effect IDs for later lookup.
    fn install_media(&mut self, class: u64, record: u64) -> [u32; EFFECTS];
    fn graphic_effect(&mut self, id: u32) -> u64;
    fn classify(&mut self, class: u64);
}

/// IDs read from the dbobjects record before consulting any media host.
#[derive(Debug, Default)]
struct ClassMedia {
    button: i32,
    graphic: u32,
    creation: u32,
    acknowledge: [u32; 2],
    selection: [u32; 2],
    death: u32,
    effects: [u32; EFFECTS],
}

impl ClassMedia {
    fn decode(bytes: &[u8; ee_data::tables::EE_DATA_OBJECT_RECORD]) -> Self {
        use core::mem::offset_of;
        use ee_data::tables::DbUnitClass as D;
        const OFFSETS: [usize; 29] = [
            offset_of!(D, mDeathEffect),
            offset_of!(D, mDamageEffect),
            offset_of!(D, mHealEffect),
            offset_of!(D, mUnusedFireTrailEffect),
            offset_of!(D, mTrailEffect),
            offset_of!(D, mMuzzleFlashEffect),
            offset_of!(D, mRippleEffect),
            offset_of!(D, mSplashEffect),
            offset_of!(D, mImpactSparksEffect),
            offset_of!(D, mImpactBloodEffect),
            offset_of!(D, mAttachedEffect),
            offset_of!(D, mUnusedEffect1),
            offset_of!(D, mCreationEffect),
            offset_of!(D, mUnusedEffect2),
            offset_of!(D, mUnusedEffect3),
            offset_of!(D, mUnusedEffect4),
            offset_of!(D, mUnusedEffect5),
            offset_of!(D, mUnusedEffect6),
            offset_of!(D, mSpecialAttackEffect),
            offset_of!(D, mUnusedEffect7),
            offset_of!(D, mShotEffect),
            offset_of!(D, mLeprosyEffect),
            offset_of!(D, mPlagueEffect),
            offset_of!(D, mPulseCannonEffect),
            offset_of!(D, mMoraleEffect),
            offset_of!(D, mBattleCryEffect),
            offset_of!(D, mShellHoleEffect),
            offset_of!(D, mUnusedEffect8),
            offset_of!(D, mBloodStainEffect),
        ];
        let id = |offset: usize| u32::from_ne_bytes(bytes[offset..offset + 4].try_into().unwrap());
        Self {
            button: id(offset_of!(D, mButton)) as i32,
            graphic: id(offset_of!(D, mGraphic)),
            creation: id(offset_of!(D, mCreationSound)),
            acknowledge: [id(offset_of!(D, mAcknowledgeSound1)), id(offset_of!(D, mAcknowledgeSound2))],
            selection: [id(offset_of!(D, mSelectionSound1)), id(offset_of!(D, mSelectionSound2))],
            death: id(offset_of!(D, mDeathSound)),
            effects: OFFSETS.map(id),
        }
    }
}

/// Read all nine memberships before mutating the class. Membership can itself
/// consult the unit-class table to test a family's inclusion.
fn apply_unit_sets(world: &mut crate::World, class: u64) -> Option<()> {
    let id = world.unit_classes().id_of_handle(class)?;
    let ty = world.class(id)?.fields.mUnitType;
    let [wall, cyber, horse, human, medic, flare, trap, bomber, skips] =
        [9, 0x38, 0x6e, 0x71, 0x81, 0x8a, 0x97, 0x96, 0x86]
            .map(|set| crate::app::unit_sets::contains_in(world, set, ty));
    let k = &mut world.unit_classes_mut().get_mut(id)?.fields;
    k.mIsWall = wall;
    k.mIsCyber = cyber;
    k.mIsHorse = horse;
    k.mIsHuman = human;
    k.mIsMedic = medic;
    k.mIsFlare = flare;
    k.mIsBoobyTrap = trap;
    k.mIsParatrooperBomber = bomber;
    k.mSkipsLineOfFireCheck = skips;
    Some(())
}

/// `EEUnitClass::EEUnitClass(is complex, record, physics model)`: the class's media, effects, related classes and
/// AI script around the plain fields' fill, in the original's order.
pub fn construct<H: ClassHost + ?Sized>(h: &mut H, class: u64, record: u64, is_complex: i32, model: u64) {
    let mut s = S { h, class, unit: record };
    s.a(EE_UNITS_UC_SET_PHYSICS_MODEL, model);
    let n = s.s(EE_UNITS_UC_RECORD_ATTRIBUTES) as u32;
    s.b(EE_UNITS_UC_RESEARCH_RESIZE, i64::from(n));
    for i in 0..n {
        s.b(EE_UNITS_UC_RESEARCH_SET, i64::from(i));
    }
    s.b(EE_UNITS_UC_SET_MEDIA_LOADED, 0);
    let effects = s.h.install_media(class, record);
    if s.s(EE_UNITS_UC_LOS_TOO_FAR) != 0 {
        s.s(EE_UNITS_UC_LOS_WARNING);
    }
    s.s(EE_UNITS_UC_COPY_SCRIPT_NAME);
    s.s(EE_UNITS_UC_COPY_NAME);
    let mut input = EeUnitsUnitClassFillIn { is_complex, ..Default::default() };
    let mut animal = None;
    s.h.uc_typed(crate::units::uc_body::UcTypedOp::AnimalId { class, record, out: &mut animal });
    input.has_animal = animal.is_some();
    input.animal_id = animal.unwrap_or_default();
    let node = s.s(EE_UNITS_UC_RECORD_TECH_NODE) as u64;
    input.has_tech_node = node != 0;
    input.tech_epoch = if node != 0 { s.a(EE_UNITS_UC_NODE_EPOCH, node) as i32 } else { 0 };
    let mut j: u32 = 0;
    while j < s.s(EE_UNITS_UC_NUM_RESEARCH) as u32 && !input.has_calamity_powers {
        let technology = s.b(EE_UNITS_UC_RESEARCH_TECH_NODE, i64::from(j)) as u64;
        input.has_calamity_powers = technology != 0 && s.a(EE_UNITS_UC_NODE_KIND, technology) as i32 == 5;
        j += 1;
    }
    s.s(EE_UNITS_UC_SET_IMPROVEMENTS);
    // each effect referenced as it is found
    for (i, id) in effects.into_iter().enumerate() {
        let effect = s.h.graphic_effect(id);
        if effect != 0 {
            s.a(EE_UNITS_UC_EFFECT_REFERENCE, effect);
        }
        s.ab(EE_UNITS_UC_SET_EFFECT, effect, i as i64);
    }
    for i in 0..RELATED {
        s.b(EE_UNITS_UC_CLEAR_RELATED, i);
    }
    if s.s(EE_UNITS_UC_SCRIPT_NAME_LENGTH) as i32 > 0 {
        s.s(EE_UNITS_UC_SET_AI_SCRIPT);
    } else {
        s.s(EE_UNITS_UC_CLEAR_AI_SCRIPT);
    }
    input.ai_script = s.s(EE_UNITS_UC_AI_SCRIPT) as u64;
    s.h.uc_typed(UcTypedOp::ClassFill { class: s.class, record: s.unit, input: &input });
    s.s(EE_UNITS_UC_SET_CLASS_BEHAVIOR);
}

/// `EEUnitClass::CreateUnitClasses()`: every unit class built from dbobjects by category (one class-table slot per
/// unit type), the related classes linked, the unit-set flags set, the unit types sorted by name.
pub fn create_unit_classes<H: ClassHost + ?Sized>(h: &mut H, objects: Result<(), u32>) {
    let mut s = S { h, class: 0, unit: 0 };
    if let Err(line) = objects {
        s.bc(EE_UNITS_UC_VERIFY, 0, i64::from(line));
        return;
    }
    // one class slot per unit type: as many as dbobjects has records, or the highest unit type + 1
    let mut slots = s.s(EE_UNITS_UC_DB_COUNT) as u32;
    let mut r: u32 = 0;
    while r < s.s(EE_UNITS_UC_DB_COUNT) as u32 {
        let record = s.b(EE_UNITS_UC_DB_RECORD, i64::from(r)) as u64;
        let kind = s.a(EE_UNITS_UC_RECORD_TYPE, record) as i32;
        if s.a(EE_UNITS_UC_RECORD_ENABLED, record) != 0 && kind >= 0 && kind as u32 >= slots {
            slots = (kind as u32).wrapping_add(1);
        }
        r += 1;
    }
    s.b(EE_UNITS_UC_TABLE_ASSIGN, i64::from(slots));
    let count = s.s(EE_UNITS_UC_DB_COUNT) as u32;
    for i in 0..count {
        let record = s.b(EE_UNITS_UC_DB_RECORD, i64::from(i)) as u64;
        if s.a(EE_UNITS_UC_RECORD_ENABLED, record) == 0 || s.a(EE_UNITS_UC_RECORD_TYPE, record) as i32 == -1 {
            continue;
        }
        // one EEUnitClass per record, of its category's kind, with that kind's physics model
        let category = s.a(EE_UNITS_UC_RECORD_CATEGORY, record) as u32 as u64;
        let mut new_class = 0u64;
        if category < CATEGORIES && EE_UNIT_CLASS_KINDS[category as usize] != 0 {
            let model = MODEL_BY_CATEGORY[category as usize];
            new_class = s.ab(EE_UNITS_UC_NEW_CLASS, record, i64::from(model)) as u64;
        }
        s.a(EE_UNITS_UC_REGISTER_CLASS, new_class);
        if new_class != 0 {
            s.a(EE_UNITS_UC_CLASS_DEREFERENCE, new_class);
        }
    }
    // each class's related classes, from its own record
    for i in 0..count {
        let record = s.b(EE_UNITS_UC_DB_RECORD, i64::from(i)) as u64;
        if s.a(EE_UNITS_UC_RECORD_ENABLED, record) == 0 || (s.a(EE_UNITS_UC_RECORD_TYPE, record) as i32) < 0 {
            continue;
        }
        let kind = s.a(EE_UNITS_UC_RECORD_TYPE, record);
        let c = s.b(EE_UNITS_UC_CLASS_AT, kind) as u64;
        if c == 0 {
            continue;
        }
        for k in 0..RELATED {
            let related = s.ab(EE_UNITS_UC_RECORD_RELATED, record, k) as i32;
            if related > 0 {
                s.abc(EE_UNITS_UC_SET_RELATED, c, k, i64::from(related));
                s.ab(EE_UNITS_UC_REFERENCE_RELATED, c, k);
            }
        }
        s.h.classify(c);
    }
    s.s(EE_UNITS_UC_DB_CLEAR);
    s.s(EE_UNITS_UC_SORT_TYPES);
}

impl<H: UcHost + ?Sized> S<'_, H> {
    fn bc(&mut self, op: i32, b: i64, c: i64) -> i64 {
        self.h.uc(op, self.class, self.unit, 0, b, c, &mut [0.0; 4])
    }
}

#[cfg(not(test))]
pub mod game {
    use super::*;
    use crate::units::uc_body::game::uc_host;

    use crate::units::script::{get_script, ScriptSource};

    struct GameK<'a, S> {
        scripts: &'a mut S,
        scratch: crate::units::uc_scratch_view::Scratch,
    }
    impl<S: ScriptSource> ClassHost for GameK<'_, S> {
        fn install_media(&mut self, class: u64, record: u64) -> [u32; EFFECTS] {
            use crate::world::unit_class_fields::{ButtonHandle, GraphicObjectHandle, SoundObjectHandle};
            let bytes = ee_data::tables::object_bytes_by_addr(record as usize).expect("live dbobjects class record");
            let media = ClassMedia::decode(&bytes);
            let shared = crate::world::game_hooks::shared();
            let sound = |id| SoundObjectHandle::from_raw(shared.sounds.handle(id));
            // These are catalog lookups only. Complete them before borrowing the pending class.
            let button = ButtonHandle::from_index(media.button);
            let model = GraphicObjectHandle::from_media_index(media.graphic);
            let creation = sound(media.creation);
            let acknowledge = media.acknowledge.map(sound);
            let selection = media.selection.map(sound);
            let death = sound(media.death);
            crate::world::game_hooks::with_world_mut(|world| {
                let Some(class) = world.unit_classes_mut().by_handle_mut(class) else { return };
                let links = &mut class.links;
                links.mButton = button;
                links.mModel = model;
                links.mCreationSound = creation;
                links.mAcknowledgeSounds = acknowledge;
                links.mSelectionSounds = selection;
                links.mDeathSound = death;
            });
            media.effects
        }

        fn graphic_effect(&mut self, id: u32) -> u64 {
            crate::world::effects::effects().graphic_effect(id)
        }

        fn classify(&mut self, class: u64) {
            use crate::units::{cls_dispatch::EE_UNITS_BODY_IS_LAND_BUILDING, uck_dispatch::game::run_dispatch};
            crate::world::game_hooks::with_world_mut(|world| apply_unit_sets(world, class));
            let land = run_dispatch(EE_UNITS_BODY_IS_LAND_BUILDING, (class, 0), (0, 0, 0), None) != 0;
            ClassOp::LandBuilding(land).run(class);
        }
    }

    impl<S: ScriptSource> UcHost for GameK<'_, S> {
        #[allow(clippy::too_many_arguments)]
        fn uc(&mut self, op: i32, class: u64, unit: u64, a: u64, b: i64, c: i64, f: &mut [f32; 4]) -> i64 {
            if op == EE_UNITS_UC_NEW_CLASS {
                let complex = b >= 0;
                let model = if complex { crate::units::pm::ee_units_pm_model(b as i32) as u64 } else { 0 };
                let handle = ClassOp::Allocate.run(0).expect("new class");
                // A constructor has its own scratch buffers but uses the same script source.
                let mut child = GameK { scripts: &mut *self.scripts, scratch: Default::default() };
                construct(&mut child, handle as u64, a, i32::from(complex), model);
                return handle;
            }
            if op == EE_UNITS_UC_SET_AI_SCRIPT {
                if let Some(row) = ClassRow::get(unit) {
                    let script = get_script(row.script_name().as_bytes(), self.scripts);
                    ClassOp::Script(script as usize).run(class);
                }
                return 0;
            }
            if let Some(v) = crate::units::tech_cases::uc(op, unit, a) {
                return v;
            }
            if let Some(v) = crate::units::uc_view::uc_view(
                &mut self.scratch,
                crate::units::uc_view::Kind::Class,
                op,
                class,
                unit,
                a,
                b,
                c,
                f,
            ) {
                return v;
            }
            uc_host(op, [class, unit, a], [b, c], f)
        }
        fn uc_typed(&mut self, op: UcTypedOp<'_>) -> i64 {
            crate::units::uc_scratch_view::run_typed(&mut self.scratch, op)
        }
    }

    pub fn load_classes(objects: Result<(), u32>, scripts: &mut impl ScriptSource) {
        create_unit_classes(&mut GameK { scripts, scratch: Default::default() }, objects);
    }
}

#[cfg(test)]
#[path = "uc_class_tests.rs"]
mod tests;
