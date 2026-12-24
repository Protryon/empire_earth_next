//! Class construction and registration. Resolve media from a single database row and
//! apply unit-set flags after related classes have been linked. Effects are still
//! referenced individually in constructor order before being stored.

use crate::ids::TechnologyId;
use crate::ids::UnitClassHandle;
use crate::tech_tree_ids::EETechKind;
use crate::unit_ids::EEUnitCategory;
use crate::units::unit_class_fields::EeUnitsUnitClassFillIn;
use crate::world::UnitClassTable;
use core::mem::offset_of;
use ee_data::tables::DbUnitClass as D;

/// Owned dbobjects bytes may not have the alignment of `DbUnitClass`.
struct ClassRow([u8; ee_data::tables::EE_DATA_OBJECT_RECORD]);

impl ClassRow {
    fn name(&self) -> &[u8] {
        let start = offset_of!(D, name);
        &self.0[start..start + 100]
    }

    fn script(&self) -> &[u8] {
        let start = offset_of!(D, ai_script_name);
        &self.0[start..start + 52]
    }

    /// Match the class name copy's NUL termination and UTF-8 substitution.
    fn script_name(&self) -> std::borrow::Cow<'_, str> {
        let bytes = ee_base::ustring::until_nul(self.script());
        String::from_utf8_lossy(bytes)
    }

    fn technology(&self) -> Option<TechnologyId> {
        TechnologyId::from_record(self.integer(offset_of!(D, technology)))
    }

    fn research(&self, index: usize) -> Option<TechnologyId> {
        if index >= 200 {
            return None;
        }
        let off = offset_of!(D, attributes) + index * 4;
        Some(TechnologyId::new(self.integer(off)))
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
            offset_of!(D, death_effect),
            offset_of!(D, damage_effect),
            offset_of!(D, heal_effect),
            offset_of!(D, unused_fire_trail_effect),
            offset_of!(D, trail_effect),
            offset_of!(D, muzzle_flash_effect),
            offset_of!(D, ripple_effect),
            offset_of!(D, splash_effect),
            offset_of!(D, impact_sparks_effect),
            offset_of!(D, impact_blood_effect),
            offset_of!(D, attached_effect),
            offset_of!(D, unused_effect1),
            offset_of!(D, creation_effect),
            offset_of!(D, unused_effect2),
            offset_of!(D, unused_effect3),
            offset_of!(D, unused_effect4),
            offset_of!(D, unused_effect5),
            offset_of!(D, unused_effect6),
            offset_of!(D, special_attack_effect),
            offset_of!(D, unused_effect7),
            offset_of!(D, shot_effect),
            offset_of!(D, leprosy_effect),
            offset_of!(D, plague_effect),
            offset_of!(D, pulse_cannon_effect),
            offset_of!(D, morale_effect),
            offset_of!(D, battle_cry_effect),
            offset_of!(D, shell_hole_effect),
            offset_of!(D, unused_effect8),
            offset_of!(D, blood_stain_effect),
        ];
        let id = |offset: usize| u32::from_ne_bytes(bytes[offset..offset + 4].try_into().unwrap());
        Self {
            button: id(offset_of!(D, button)) as i32,
            graphic: id(offset_of!(D, graphic)),
            creation: id(offset_of!(D, creation_sound)),
            acknowledge: [id(offset_of!(D, acknowledge_sound1)), id(offset_of!(D, acknowledge_sound2))],
            selection: [id(offset_of!(D, selection_sound1)), id(offset_of!(D, selection_sound2))],
            death: id(offset_of!(D, death_sound)),
            effects: OFFSETS.map(id),
        }
    }
}

/// Read all nine memberships before mutating the class. Membership can itself
/// consult the unit-class table to test a family's inclusion.
fn apply_unit_sets(classes: &mut UnitClassTable, class: UnitClassHandle) -> Option<()> {
    let id = classes.id_of_handle(class)?;
    let ty = classes.get(id)?.fields.unit_type;
    let [wall, cyber, horse, human, medic, flare, trap, bomber, skips] =
        [9, 0x38, 0x6e, 0x71, 0x81, 0x8a, 0x97, 0x96, 0x86].map(classes.set_membership(ty));
    let k = &mut classes.get_mut(id)?.fields;
    k.is_wall = wall;
    k.is_cyber = cyber;
    k.is_horse = horse;
    k.is_human = human;
    k.is_medic = medic;
    k.is_flare = flare;
    k.is_booby_trap = trap;
    k.is_paratrooper_bomber = bomber;
    k.skips_line_of_fire_check = skips;
    Some(())
}

struct ClassSpec {
    row: ClassRow,
    kind: i32,
    /// `None` for a number that names no category: nothing is made of such a row
    category: Option<EEUnitCategory>,
    related: [i32; RELATED],
}

impl ClassRow {
    fn integer(&self, offset: usize) -> i32 {
        i32::from_le_bytes(self.0[offset..offset + 4].try_into().unwrap())
    }

    fn enabled(self) -> Option<ClassSpec> {
        let kind = self.integer(offset_of!(D, unit_type));
        if self.0[offset_of!(D, is_enabled)] == 0 || kind < 0 {
            return None;
        }
        let category = EEUnitCategory::from_id(self.integer(offset_of!(D, category)) as u32);
        let related = [
            offset_of!(D, projectile_type),
            offset_of!(D, scaffolding_type),
            offset_of!(D, death_type),
            offset_of!(D, death_spawn_type),
            offset_of!(D, packed_type),
            offset_of!(D, remains_type),
        ]
        .map(|offset| self.integer(offset));
        Some(ClassSpec { row: self, kind, category, related })
    }

    fn technologies(&self) -> impl ExactSizeIterator<Item = TechnologyId> + '_ {
        let count = self.integer(offset_of!(D, num_attributes)).clamp(0, 200);
        (0..count as usize).map(|i| self.research(i).expect("bounded research index"))
    }

    fn initialize(&self, class: &mut crate::world::UnitClass) {
        class.set_name_bytes(self.name());
        class.set_ai_script_name_bytes(self.script());
        class.resize_research(self.technologies().len());
        for (i, tech) in self.technologies().enumerate() {
            class.set_research(i, tech)
        }
    }

    fn fill_input(
        &self,
        complex: bool,
        animal: Option<i32>,
        epoch: Option<i32>,
        is_calamity: impl FnMut(TechnologyId) -> bool,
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
        Some(MODEL_BY_CATEGORY[self.category? as usize])
    }

    // Forward references become valid only after every pending class is published.
    fn link(&self, classes: &mut UnitClassTable) -> Option<UnitClassHandle> {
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
        let category = class.fields.category;
        class.fields.is_land_building_class = crate::units::cls_dispatch::is_land_building(category);
        Some(handle)
    }
}

fn slot_count(count: usize, specs: &[ClassSpec]) -> usize {
    specs.iter().fold(count, |n, s| n.max(s.kind as usize + 1))
}

/// Rows for one object load. A failed load leaves the previous slots intact,
/// whereas a valid table of zero rows clears them.
#[derive(Default)]
pub struct ClassRows {
    slots: Option<usize>,
    specs: Vec<ClassSpec>,
}

impl ClassRows {
    /// Use the exact enabled rows and physics-model test used at publication.
    /// Native save inspection does not need to install scripts or media.
    pub(super) fn saved_classes(&self) -> impl Iterator<Item = (i32, bool)> + '_ {
        self.specs.iter().filter_map(|spec| Some((spec.kind, spec.model()? >= 0)))
    }

    pub fn decode(rows: &[[u8; ee_data::tables::EE_DATA_OBJECT_RECORD]]) -> Self {
        let specs: Vec<_> = rows.iter().filter_map(|row| ClassRow(*row).enabled()).collect();
        Self { slots: Some(slot_count(rows.len(), &specs)), specs }
    }
}

/// A cache miss retains this row's inputs across script I/O. No World
/// reference escapes.
pub struct Pending<'a> {
    row: &'a ClassRow,
    name: std::borrow::Cow<'a, str>,
    links: crate::world::unit_class_fields::EeUnitsUnitClassLinks,
    tree: crate::ids::TechTreeId,
    animal: Option<i32>,
    epoch: Option<i32>,
    complex: bool,
}

impl Pending<'_> {
    /// Return the pending row only when it needs an external script.
    fn publish(mut self, world: &mut crate::World, loaded: Option<Box<crate::units::script::Script>>) -> Option<Self> {
        self.links.behavior = crate::world::unit_fields::behavior_id_from_index(
            world,
            self.row.integer(offset_of!(D, behavior)) as usize,
        );
        let mut has_patrol_action = false;
        if !self.name.is_empty() {
            let Some((key, script)) = world.scripts.get_or_publish(self.name.as_bytes(), loaded) else {
                return Some(self);
            };
            self.links.ai_script = Some(key);
            has_patrol_action = crate::units::unit_class_fields::has_patrol_action(script);
        }
        let tech = world.tech();
        let mut input = self.row.fill_input(self.complex, self.animal, self.epoch, |id| {
            tech.tree_get(self.tree, id)
                .and_then(|node| tech.node_data(node))
                .is_some_and(|d| d.fields.kind() == Some(EETechKind::kTechKindCalamity))
        });
        input.has_patrol_action = has_patrol_action;
        let mut fields = crate::units::unit_class_fields::fill_from_bytes(&self.row.0, &input);
        fields.set_roles = world.data.set_roles.get(&(fields.unit_type as i32)).copied();
        let table = world.unit_classes_mut();
        let handle = table.alloc_pending();
        let class = table.by_handle_mut(handle).expect("pending class");
        self.row.initialize(class);
        class.fields = fields;
        class.links = self.links;
        table.register_pending(handle);
        None
    }
}

pub mod game {
    use super::*;
    use crate::ids::{ButtonHandle, GraphicObjectHandle, UpgradeDataHandle};
    use crate::units::script::Script;

    impl<'a> Pending<'a> {
        pub fn script_name(&self) -> &[u8] {
            self.name.as_bytes()
        }

        fn prepare(world: &mut crate::World, spec: &'a ClassSpec, model_id: i8) -> Self {
            let row = &spec.row;
            let media = ClassMedia::decode(&row.0);
            let animal = world.data.find_animal_id(spec.kind);
            let tree = world.tech_mut().global_tree();
            let tech = world.tech();
            let epoch = row.technology().and_then(|id| tech.tree_get(tree, id)).map(|node| tech.fields(node).epoch);
            let upgrade = world.data.upgrade_handle(row.integer(offset_of!(D, upgrade_table_index)) as usize);
            let sound = |id| world.shared.sounds.handle(id);
            let mut links = crate::world::unit_class_fields::EeUnitsUnitClassLinks {
                button: ButtonHandle::from_index(&world.data, media.button),
                model: GraphicObjectHandle::from_media_index(&world.data, media.graphic),
                creation_sound: sound(media.creation),
                acknowledge_sounds: media.acknowledge.map(sound),
                selection_sounds: media.selection.map(sound),
                death_sound: sound(media.death),
                physics_model: crate::units::pm::Kind::from_index(i32::from(model_id)),
                improvements: UpgradeDataHandle::from_raw(upgrade),
                ..Default::default()
            };
            let catalog = &world.shared.graphic_effects;
            for (i, effect) in media.effects.map(|id| catalog.id(id)).into_iter().enumerate() {
                *links.effect_slot(i) = effect;
            }
            Self { row, name: row.script_name(), links, tree, animal, epoch, complex: model_id >= 0 }
        }
    }

    /// A script cache miss suspends publication at its exact class. The
    /// resumed transaction installs the script before advancing the row.
    pub struct LoadClasses<'a> {
        specs: &'a [ClassSpec],
        remaining: std::slice::Iter<'a, ClassSpec>,
        slots: Option<usize>,
        resume: Option<(Pending<'a>, Box<Script>)>,
        sort: bool,
    }

    impl ClassRows {
        /// The game can omit an unregistered link during startup. Standalone
        /// staging requires all positive gameplay links to resolve before the
        /// class table becomes available to any player.
        pub(in crate::units) fn validate_installed(&self, world: &crate::World) -> Result<(), &'static str> {
            let classes = world.unit_classes();
            let tree = world.tech().existing_global_tree().ok_or("missing class technology tree")?;
            for spec in &self.specs {
                let id = u16::try_from(spec.kind).map_err(|_| "invalid native class ID")?;
                let class = classes.get(crate::ids::ClassId::new(id)).ok_or("unresolved native class")?;
                if !usize::try_from(class.fields.family.raw()).is_ok_and(|row| row < classes.damage.rows()) {
                    return Err("unresolved class damage family");
                }
                if class.links.behavior.is_none() {
                    return Err("unresolved class behavior");
                }
                let upgrade = spec.row.integer(offset_of!(D, upgrade_table_index));
                if upgrade > 0 && world.data().upgrade_handle(upgrade as usize) == 0 {
                    return Err("unresolved class upgrade");
                }
                if spec.row.technology().is_some_and(|id| world.tech().tree_get(tree, id).is_none()) {
                    return Err("unresolved class technology");
                }
                for (kind, link) in spec.related.into_iter().zip(class.related_ids) {
                    if kind > 0 && link.is_none_or(|id| id.index() != kind as usize) {
                        return Err("unresolved related unit class");
                    }
                }
            }
            Ok(())
        }

        pub fn begin(&self) -> LoadClasses<'_> {
            LoadClasses {
                specs: &self.specs,
                remaining: self.specs.iter(),
                slots: self.slots,
                resume: None,
                sort: self.slots.is_some(),
            }
        }
    }

    impl<'a> LoadClasses<'a> {
        pub fn resume(&mut self, pending: Pending<'a>, script: Box<Script>) {
            self.resume = Some((pending, script));
        }

        pub fn apply_in(&mut self, world: &mut crate::World) -> Option<Pending<'a>> {
            if let Some(count) = self.slots.take() {
                world.unit_classes_mut().assign_slots(count);
            }
            if let Some((pending, script)) = self.resume.take() {
                assert!(pending.publish(world, Some(script)).is_none(), "linked script satisfies a cache miss");
            }
            for spec in self.remaining.by_ref() {
                let Some(model) = spec.model() else { continue };
                if let Some(pending) = Pending::prepare(world, spec, model).publish(world, None) {
                    return Some(pending);
                }
            }
            let classes = world.unit_classes_mut();
            for spec in self.specs {
                if let Some(handle) = spec.link(classes) {
                    apply_unit_sets(classes, handle);
                }
            }
            if self.sort {
                classes.sort_types_by_resource_name();
            }
            crate::tech::nodes::build_class_info(world);
            None
        }
    }
}

#[cfg(test)]
#[path = "uc_class_tests.rs"]
mod tests;
