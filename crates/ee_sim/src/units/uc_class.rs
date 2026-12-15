//! Class construction and registration. Resolve media from a single database row and
//! apply unit-set flags after related classes have been linked. Effects are still
//! referenced individually in constructor order before being stored.

use crate::units::kinds::EE_UNIT_CLASS_KINDS;
use crate::units::unit_class_fields::EeUnitsUnitClassFillIn;
use crate::world::UnitClassTable;
use core::mem::offset_of;
use ee_data::tables::DbUnitClass as D;

/// Read a registered dbobjects row by value. Its address identifies a byte
/// buffer, whose alignment is not guaranteed to match `DbUnitClass`.
struct ClassRow([u8; ee_data::tables::EE_DATA_OBJECT_RECORD]);

impl ClassRow {
    #[cfg(not(test))]
    fn get(handle: u64) -> Option<Self> {
        ee_data::tables::object_bytes_by_addr(handle as usize).map(Self)
    }

    fn name(&self) -> &[u8] {
        let start = offset_of!(D, mName);
        &self.0[start..start + 100]
    }

    fn script(&self) -> &[u8] {
        let start = offset_of!(D, mAIScriptName);
        &self.0[start..start + 52]
    }

    /// Match the class name copy's NUL termination and UTF-8 substitution.
    fn script_name(&self) -> std::borrow::Cow<'_, str> {
        let bytes = self.script().split(|&b| b == 0).next().unwrap_or_default();
        String::from_utf8_lossy(bytes)
    }

    fn technology(&self) -> i32 {
        self.integer(offset_of!(D, mTechnology))
    }

    fn research(&self, index: usize) -> Option<i32> {
        if index >= 200 {
            return None;
        }
        let off = offset_of!(D, mAttributes) + index * 4;
        Some(self.integer(off))
    }
}

/// The class's effects (the constructor's order)
const EFFECTS: usize = crate::world::unit_class_fields::EE_UNIT_CLASS_EFFECTS;
/// The related classes (projectile, scaffolding, death, death spawn, packed, remains)
const RELATED: usize = 6;
/// Each category's physics model (an index into gPhysicsModels; -1: an ambient or resource class, which is not
/// complex and has none): the EEUC* constructors' arguments (the land 0, airplane 1, helicopter 2, naval 4,
/// submerged naval 5, projectile 6, missile 7, building 8, sea animal 9, air animal 10 and space 11 models).
const MODEL_BY_CATEGORY: [i8; 0x23] = [
    -1, -1, 8, 1, 4, 0, 0, 2, 0, 6, 5, 6, 7, 0, 4, 0, // ambient .. land 15
    0, 2, 4, 8, 7, 4, 4, 0, 0, 8, 2, 9, 10, 8, 8, 11, // land transport .. spaceship
    11, 11, 1, // space building, space transport, planet spaceship
];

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

struct ClassSpec {
    row: ClassRow,
    kind: i32,
    category: usize,
    related: [i32; RELATED],
}

impl ClassRow {
    fn integer(&self, offset: usize) -> i32 {
        i32::from_le_bytes(self.0[offset..offset + 4].try_into().unwrap())
    }

    fn enabled(self) -> Option<ClassSpec> {
        let kind = self.integer(offset_of!(D, mUnitType));
        if self.0[offset_of!(D, mIsEnabled)] == 0 || kind < 0 {
            return None;
        }
        let category = self.integer(offset_of!(D, mCategory)) as usize;
        let related = [
            offset_of!(D, mProjectileType),
            offset_of!(D, mScaffoldingType),
            offset_of!(D, mDeathType),
            offset_of!(D, mDeathSpawnType),
            offset_of!(D, mPackedType),
            offset_of!(D, mRemainsType),
        ]
        .map(|offset| self.integer(offset));
        Some(ClassSpec { row: self, kind, category, related })
    }

    fn technologies(&self) -> impl ExactSizeIterator<Item = i32> + '_ {
        let count = self.integer(offset_of!(D, mNumAttributes)).clamp(0, 200);
        (0..count as usize).map(|i| self.research(i).expect("bounded research index"))
    }

    fn initialize(&self, class: &mut crate::world::UnitClass) {
        class.set_name_bytes(self.name());
        class.set_ai_script_name_bytes(self.script());
        class.resize_research(self.technologies().len());
        for (i, tech) in self.technologies().enumerate() {
            class.set_research(i, tech)
        }
        class.is_media_loaded = false;
    }

    fn fill_input(
        &self,
        complex: bool,
        animal: Option<i32>,
        epoch: Option<i32>,
        is_calamity: impl FnMut(i32) -> bool,
    ) -> EeUnitsUnitClassFillIn {
        EeUnitsUnitClassFillIn {
            is_complex: i32::from(complex),
            has_animal: animal.is_some(),
            animal_id: animal.unwrap_or_default(),
            has_tech_node: epoch.is_some(),
            tech_epoch: epoch.unwrap_or_default(),
            has_calamity_powers: self.technologies().any(is_calamity),
            has_patrol_action: false,
        }
    }
}

impl ClassSpec {
    fn model(&self) -> Option<i8> {
        let model = *MODEL_BY_CATEGORY.get(self.category)?;
        (EE_UNIT_CLASS_KINDS[self.category] != 0).then_some(model)
    }

    // Forward references become valid only after every pending class is published.
    fn link(&self, classes: &mut UnitClassTable) -> Option<u64> {
        let handle = classes.handle_at(self.kind as usize)?;
        let targets = self.related.map(|kind| {
            if kind <= 0 {
                return None;
            }
            classes.id_of_handle(classes.handle_at(kind as usize)?)
        });
        let class = classes.by_handle_mut(handle)?;
        for (i, id) in targets.into_iter().enumerate() {
            class.set_related(i, id)
        }
        let category = class.fields.mCategory as usize;
        class.fields.mIsLandBuildingClass = crate::units::cls_dispatch::is_land_building(category);
        Some(handle)
    }
}

fn slot_count(count: usize, specs: &[ClassSpec]) -> usize {
    specs.iter().fold(count, |n, s| n.max(s.kind as usize + 1))
}

fn retained_effects(
    ids: [u32; EFFECTS],
    mut lookup: impl FnMut(u32) -> u64,
    mut retain: impl FnMut(usize),
) -> [usize; EFFECTS] {
    ids.map(|id| {
        let handle = lookup(id) as usize;
        if handle != 0 {
            retain(handle)
        }
        handle
    })
}

#[cfg(not(test))]
pub mod game {
    use super::*;
    use crate::units::script::{prepare_script, ScriptSource};
    use crate::world::game_hooks::with_world_mut;
    use crate::world::unit_class_fields::{
        AiScriptHandle, ButtonHandle, GraphicEffectHandle, GraphicObjectHandle, PhysicsModelHandle, SoundObjectHandle,
        UpgradeDataHandle,
    };

    fn construct(spec: &ClassSpec, model_id: i8, scripts: &mut impl ScriptSource) {
        let row = &spec.row;
        let physics = if model_id >= 0 { crate::units::pm::ee_units_pm_model(i32::from(model_id)) as usize } else { 0 };
        let media = ClassMedia::decode(&row.0);
        let shared = crate::world::game_hooks::shared();
        let sound = |id| SoundObjectHandle::from_raw(shared.sounds.handle(id));
        // These are catalog lookups only. Complete them before borrowing the pending class.
        let button = ButtonHandle::from_index(media.button);
        let model = GraphicObjectHandle::from_media_index(media.graphic);
        let creation = sound(media.creation);
        let acknowledge = media.acknowledge.map(sound);
        let selection = media.selection.map(sound);
        let death = sound(media.death);

        let animal = ee_data::db_tables::find_animal_id(spec.kind);
        let tree = crate::tech::store::global_tree();
        let epoch = crate::tech::store::tree_get(tree, row.technology())
            .map(|node| crate::tech::store::fields(node).mEpoch as i32);
        let upgrade = ee_data::tables::ee_data_list_get(
            ee_data::tables::EeDataList::Upgrades,
            row.integer(offset_of!(D, mUpgradeTableIndex)) as usize,
        );
        let effects = retained_effects(media.effects, crate::units::host_fwd::graphic_effect, |h| {
            crate::world::effects::retain_media(h);
        });
        let name = row.script_name();
        // A cache hit constructs the class immediately. On a miss, release
        // the world for file callbacks and retry with the linked script.
        let publish = |loaded| {
            let behavior =
                crate::world::unit_fields::behavior_id_from_index(row.integer(offset_of!(D, mBehavior)) as usize);
            with_world_mut(|world| {
                let (script, has_patrol_action) = if name.is_empty() {
                    (AiScriptHandle::NONE, false)
                } else {
                    let script = world.scripts.get_or_publish(name.as_bytes(), loaded)?;
                    (
                        AiScriptHandle::from_raw(std::ptr::from_ref(script) as usize),
                        crate::units::unit_class_fields::has_patrol_action(script),
                    )
                };
                let tech = world.tech();
                let mut input = row.fill_input(model_id >= 0, animal, epoch, |id| {
                    tech.tree_get(tree, id).and_then(|node| tech.node_data(node)).is_some_and(|d| d.fields.mKind == 5)
                });
                input.has_patrol_action = has_patrol_action;
                let fields = crate::units::unit_class_fields::fill_from_bytes(&row.0, &input);
                let table = world.unit_classes_mut();
                let handle = table.alloc_pending();
                let class = table.by_handle_mut(handle).expect("pending class");
                row.initialize(class);
                class.fields = fields;
                let links = &mut class.links;
                links.mButton = button;
                links.mModel = model;
                links.mCreationSound = creation;
                links.mAcknowledgeSounds = acknowledge;
                links.mSelectionSounds = selection;
                links.mDeathSound = death;

                links.mPhysicsModel = PhysicsModelHandle::from_raw(physics);
                links.mImprovements = UpgradeDataHandle::from_ptr(upgrade.cast());
                links.mAIScript = script;
                links.mBehavior = behavior;
                for (i, effect) in effects.into_iter().enumerate() {
                    *links.effect_slot(i) = GraphicEffectHandle::from_raw(effect);
                }
                table.register_pending(handle);
                Some(())
            })
        };
        if publish(None).is_none() {
            let script = prepare_script(name.as_bytes(), scripts);
            publish(Some(script)).expect("a linked script satisfies a cache miss");
        }
    }

    pub fn load_classes(objects: Result<(), u32>, scripts: &mut impl ScriptSource) {
        if let Err(line) = objects {
            ee_base::error::verify("EEUnitClass.cpp", line, "verify");
            return;
        }
        let count = ee_data::tables::ee_data_objects_count() as usize;
        let specs: Vec<_> = (0..count)
            .filter_map(|i| ClassRow::get(ee_data::tables::ee_data_objects_get(i) as u64)?.enabled())
            .collect();
        with_world_mut(|world| world.unit_classes_mut().assign_slots(slot_count(count, &specs)));
        for spec in &specs {
            if let Some(model) = spec.model() {
                construct(spec, model, scripts)
            }
        }
        with_world_mut(|world| {
            for spec in &specs {
                if let Some(handle) = spec.link(world.unit_classes_mut()) {
                    apply_unit_sets(world, handle);
                }
            }
            // Sort the linked classes by their localized names before releasing the table.
            world.unit_classes_mut().sort_types_by_resource_name();
        });
        ee_data::tables::ee_data_objects_clear();
    }
}

#[cfg(test)]
#[path = "uc_class_tests.rs"]
mod tests;
