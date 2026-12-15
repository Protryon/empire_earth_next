//! Load class assets in dependency order. Snapshot object identifiers before
//! I/O and resolve technology nodes and related classes only as needed.

use crate::world::unit_class_fields::{
    ButtonHandle, EeUnitsUnitClassLinks, GraphicObjectHandle, SoundObjectHandle, EE_UNIT_CLASS_EFFECTS,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Asset {
    Sound(SoundObjectHandle),
    Model(GraphicObjectHandle),
    Button(ButtonHandle),
}

fn assets(links: &EeUnitsUnitClassLinks, load: bool, mut visit: impl FnMut(Asset, bool)) {
    for sound in links
        .mAcknowledgeSounds
        .into_iter()
        .chain(links.mSelectionSounds)
        .chain([links.mDeathSound, links.mCreationSound])
    {
        if !sound.is_null() {
            visit(Asset::Sound(sound), load);
        }
    }
    if !links.mModel.is_null() {
        visit(Asset::Model(links.mModel), load);
    }
    if !links.mButton.is_null() {
        visit(Asset::Button(links.mButton), load);
    }
}

#[cfg(not(test))]
pub(crate) fn class_media(class: u64, load: bool) {
    let Some(links) = crate::units::uc_host_fwd::class_links(class) else { return };
    assets(&links, load, |asset, load| {
        match asset {
            Asset::Sound(sound) => crate::units::audio::load_media(sound.raw(), load),
            Asset::Model(model) => crate::units::upgrade_media::object_media(model.raw(), load),
            Asset::Button(button) => button.load_media(load),
        };
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ResearchAsset {
    Button(ButtonHandle),
    Calamity(u32),
}

fn research_assets(
    research: &[i32],
    commands: [u32; 9],
    mut lookup: impl FnMut(i32) -> Option<(ButtonHandle, Option<u32>)>,
    mut human: impl FnMut() -> bool,
    mut apply: impl FnMut(ResearchAsset),
    mut command: impl FnMut(i32),
) {
    for &technology in research {
        let Some((button, calamity)) = lookup(technology) else { continue };
        if human() {
            apply(ResearchAsset::Button(button));
        }
        if let Some(id) = calamity {
            apply(ResearchAsset::Calamity(id));
        }
    }
    for id in commands {
        if (2..0x32).contains(&id) && human() {
            command(id as i32);
        }
    }
}

/// Only detach values that remain valid across a media callback. Priest graphics
/// can replace class dependencies, and earlier buttons can modify later nodes.
pub(super) enum ClassMedia {
    Base { class: u64, priest: bool },
    Buttons { tree: Option<crate::ids::TechTreeId>, research: Vec<i32>, commands: [u32; 9] },
}

impl ClassMedia {
    pub(super) fn resolve(
        world: &crate::World,
        upgrade: &crate::world::UnitClassUpgrade,
        player: u64,
        buttons: bool,
    ) -> Option<Self> {
        let class = world.class(upgrade.class_id()?)?;
        if !buttons {
            let kinds = super::kinds::class_kinds_of(class.fields.mCategory);
            return Some(Self::Base { class: class.as_handle(), priest: super::uck_dispatch::priest_media(kinds) });
        }
        let tree = world.player_id_of_addr(player as usize).and_then(|id| world.player(id)?.objects.mTechnologies);
        let research = if tree.is_some() { class.research_technologies().to_vec() } else { Vec::new() };
        Some(Self::Buttons { tree, research, commands: class.fields.mCommands })
    }

    #[cfg(not(test))]
    pub(super) fn apply(self, player: u64, load: bool) {
        use crate::units::player_kind::{kind_of, EeUnitsPlayerKindTag};
        let (tree, research, commands) = match self {
            Self::Base { class, priest } => return base_media(class, player, load, priest),
            Self::Buttons { tree, research, commands } => (tree, research, commands),
        };
        research_assets(
            &research,
            commands,
            |technology| {
                crate::tech::store::with(|store| {
                    let node = store.tree_get(tree?, technology)?;
                    let button = store.fields(node).mButton;
                    let calamity =
                        store.node_data(node).filter(|d| d.fields.mKind == 5).map(|d| d.fields.mCalamity as u32);
                    Some((button, calamity))
                })
            },
            || kind_of(player) == EeUnitsPlayerKindTag::Human,
            |asset| match asset {
                ResearchAsset::Button(button) => {
                    button.load_media(load);
                }
                ResearchAsset::Calamity(id) => {
                    calamity_media(player, id, load);
                }
            },
            |command| {
                ButtonHandle::from_index(command).load_media(load);
            },
        )
    }
}

#[cfg(not(test))]
fn calamity_media(player: u64, id: u32, load: bool) {
    use crate::tech::calamity_class::{ClassAsset, ClassKey};
    use crate::units::host_fwd::player_class_media;
    use crate::units::upgrade_media::{
        EE_UNITS_UPGRADE_MEDIA_LOAD, EE_UNITS_UPGRADE_MEDIA_LOAD_BUTTONS, EE_UNITS_UPGRADE_MEDIA_UNLOAD,
        EE_UNITS_UPGRADE_MEDIA_UNLOAD_BUTTONS,
    };

    if let Some(class) = crate::tech::calamity_record::class_snapshot(ClassKey::Index(id)) {
        for asset in class.assets() {
            match asset {
                ClassAsset::Effect(effect) => {
                    crate::world::effects::load_media(effect as usize, load);
                }
                ClassAsset::Sound(sound) => {
                    crate::units::upgrade_media::object_media(sound as usize, load);
                }
                ClassAsset::Unit(index) => player_class_media(
                    player,
                    index,
                    if load { EE_UNITS_UPGRADE_MEDIA_LOAD } else { EE_UNITS_UPGRADE_MEDIA_UNLOAD },
                ),
                ClassAsset::Buttons(index) => player_class_media(
                    player,
                    index,
                    if load { EE_UNITS_UPGRADE_MEDIA_LOAD_BUTTONS } else { EE_UNITS_UPGRADE_MEDIA_UNLOAD_BUTTONS },
                ),
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Dependency {
    Unit(i32),
    Graphic(u32),
    Effect(usize),
}

fn dependencies(
    unit_type: i64,
    load: bool,
    mut related: impl FnMut(usize) -> Option<i32>,
    mut effect: impl FnMut(usize) -> usize,
    mut apply: impl FnMut(Dependency, bool),
) {
    match unit_type {
        0x42 => {
            // Airport runway and rally flags.
            apply(Dependency::Unit(0xf0), load);
            for id in [0xd4, 0xd5, 0xd6, 0xf5] {
                apply(Dependency::Graphic(id), load);
            }
        }
        0x34 | 0x2ba => apply(Dependency::Unit(0x2a), load), // Granaries load farm media.
        _ => {}
    }
    // Projectile, scaffolding, death, death spawn and remains. Packed
    // classes have their own media lifetime.
    for index in [0, 1, 2, 3, 5] {
        if let Some(kind) = related(index) {
            apply(Dependency::Unit(kind), load);
        }
    }
    for i in 0..EE_UNIT_CLASS_EFFECTS {
        let handle = effect(i);
        if handle != 0 {
            apply(Dependency::Effect(handle), load);
        }
    }
}

#[cfg(not(test))]
fn base_media(class: u64, player: u64, load: bool, priest: bool) {
    use crate::units::uc_create::ClassProfile;
    use crate::units::upgrade_media::{EE_UNITS_UPGRADE_MEDIA_LOAD, EE_UNITS_UPGRADE_MEDIA_UNLOAD};
    let shared = crate::world::game_hooks::shared();
    let graphic = |id| {
        let fx = shared.graphic_effects.get(id);
        shared.graphic_effects.load(&shared.graphics, fx, load, false);
    };
    if priest {
        graphic(crate::game_ids::EEGraphicEffectID::kGraphicEffectPriestConversionIndiator as u32);
    }
    let Some(class_type) = ClassProfile::read(class) else { return };
    let Some(links) = crate::units::uc_host_fwd::class_links(class) else { return };
    dependencies(
        class_type.unit_type,
        load,
        |index| {
            let other = crate::world::unit_class::class_id_to_handle(links.related_class(index));
            ClassProfile::read(other).map(|k| k.unit_type as i32)
        },
        |i| links.effect_member(i).raw(),
        |dep, load| match dep {
            Dependency::Unit(kind) => crate::units::host_fwd::player_class_media(
                player,
                kind,
                if load { EE_UNITS_UPGRADE_MEDIA_LOAD } else { EE_UNITS_UPGRADE_MEDIA_UNLOAD },
            ),
            Dependency::Graphic(id) => graphic(id),
            Dependency::Effect(effect) => crate::world::effects::load_media(effect, load),
        },
    );
    crate::world::game_hooks::with_world_mut(|w| {
        if let Some(c) = w.unit_classes_mut().by_handle_mut(class) {
            c.is_media_loaded = load;
        }
    });
}

#[cfg(test)]
#[path = "uc_media_tests.rs"]
mod tests;
