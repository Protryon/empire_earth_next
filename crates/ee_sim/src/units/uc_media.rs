//! Load class assets in dependency order. Snapshot object identifiers before
//! I/O and resolve technology nodes and related classes only as needed.

use crate::ids::{PlayerHandle, UnitClassHandle};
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

/// Read the owner and the links as a single snapshot before starting any
/// I/O. Unloading resolves the current class in the saved table slot.
pub(super) enum ClassSource {
    Handle(Option<UnitClassHandle>),
    Slot(usize),
}

impl ClassSource {
    pub(super) fn snapshot(self, world: &crate::World) -> Option<ClassMediaWork> {
        let load = matches!(self, Self::Handle(_));
        let classes = world.unit_classes();
        let class = match self {
            Self::Handle(class) => classes.by_handle(class)?,
            Self::Slot(index) => classes.get(crate::ids::ClassId::new(u16::try_from(index).ok()?))?,
        };
        Some(ClassMediaWork {
            catalog: world.shared.areas.clone(),
            links: class.links,
            load,
            data: world.data().clone(),
        })
    }
}

/// One editor media operation, detached from the player and class tables.
pub struct ClassMediaWork {
    data: std::sync::Arc<ee_data::tables::SimulationData>,
    pub(super) catalog: std::sync::Arc<crate::tech::area_records::AreaRecords>,
    pub(super) links: EeUnitsUnitClassLinks,
    pub(super) load: bool,
}

#[cfg(not(test))]
impl ClassMediaWork {
    pub fn apply(self, owner: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) {
        let Self { catalog, links, load, data } = self;
        assets(&links, load, |asset, load| {
            match asset {
                Asset::Sound(sound) => catalog.sounds.load_media(owner, sound.raw(), load, sim_world),
                Asset::Model(model) => catalog.object_media(owner, model.raw(), load, sim_world),
                Asset::Button(button) => {
                    button.load_media(&data, load);
                }
            };
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ResearchAsset {
    Node { button: Option<ButtonHandle>, calamity: Option<u32> },
    Commands([u32; 9]),
}

/// The class list is fixed, but a calamity load can replace later nodes.
pub(super) struct ResearchButtons {
    pub(super) data: std::sync::Arc<ee_data::tables::SimulationData>,
    tree: Option<crate::ids::TechTreeId>,
    human: bool,
    research: std::vec::IntoIter<i32>,
    commands: [u32; 9],
}

impl ResearchButtons {
    pub(super) fn new(
        data: std::sync::Arc<ee_data::tables::SimulationData>,
        human: bool,
        tree: Option<crate::ids::TechTreeId>,
        research: Vec<i32>,
        commands: [u32; 9],
    ) -> Self {
        Self { data, human, tree, research: research.into_iter(), commands }
    }

    pub(super) fn next(&mut self, world: &crate::World) -> Option<ResearchAsset> {
        let store = world.tech();
        if let Some(tree) = self.tree {
            for technology in self.research.by_ref() {
                let Some(node) = store.tree_get(tree, technology) else { continue };
                let button = self.human.then(|| store.fields(node).mButton);
                let calamity = store.node_data(node).filter(|d| d.fields.mKind == 5).map(|d| d.fields.mCalamity);
                if button.is_some() || calamity.is_some() {
                    return Some(ResearchAsset::Node { button, calamity });
                }
            }
        }
        self.human.then_some(ResearchAsset::Commands(self.commands))
    }
}

fn command_buttons(commands: [u32; 9]) -> impl Iterator<Item = i32> {
    commands.into_iter().filter(|id| (2..0x32).contains(id)).map(|id| id as i32)
}

#[cfg(not(test))]
impl ResearchAsset {
    pub(super) fn apply(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        environment: &crate::world::environment::Environment,
        player: Option<PlayerHandle>,
        data: &ee_data::tables::SimulationData,
        load: bool,
        sim_world: &mut crate::World,
    ) {
        match self {
            Self::Node { button, calamity } => {
                if let Some(button) = button {
                    button.load_media(data, load);
                }
                if let Some(id) = calamity {
                    calamity_media(owner, environment, player, id, load, sim_world);
                }
            }
            Self::Commands(commands) => {
                for command in command_buttons(commands) {
                    ButtonHandle::from_index(data, command).load_media(data, load);
                }
            }
        }
    }
}

/// Copy only dependency identities. Resolve each related class at the time
/// it is used, since processing an earlier dependency can replace a later one.
pub(super) struct BaseMedia {
    unit_type: i64,
    related: [Option<crate::ids::ClassId>; 6],
    effects: Vec<usize>,
}

impl BaseMedia {
    fn of(class: &crate::world::UnitClass) -> Self {
        Self {
            unit_type: i64::from(class.fields.mUnitType),
            related: std::array::from_fn(|i| class.links.related_class(i)),
            effects: (0..EE_UNIT_CLASS_EFFECTS)
                .map(|i| class.links.effect_member(i).raw())
                .filter(|&effect| effect != 0)
                .collect(),
        }
    }
}

pub(super) enum ClassAssets {
    Upgrade { handle: crate::ids::StatsHandle, buttons: bool },
    AfterPriest { class: UnitClassHandle },
}

impl super::player::PlayerQuery for ClassAssets {
    type Output = Option<ClassMedia>;
    fn read(self, world: &crate::World, player: Option<crate::ids::PlayerHandle>) -> Self::Output {
        match self {
            Self::Upgrade { handle, buttons } => {
                ClassMedia::resolve(world, world.upgrade(handle.raw_u64())?, player, buttons)
            }
            Self::AfterPriest { class } => {
                Some(ClassMedia::Base(BaseMedia::of(world.unit_classes().by_handle(class)?)))
            }
        }
    }
}

/// Priest graphics can replace their class dependencies, and earlier buttons
/// can modify later nodes. Both lookups must wait for the intervening callback.
pub(super) enum ClassMedia {
    Priest { class: UnitClassHandle },
    Base(BaseMedia),
    Buttons(ResearchButtons),
}

impl ClassMedia {
    pub(super) fn resolve(
        world: &crate::World,
        upgrade: &crate::world::UnitClassUpgrade,
        player: Option<PlayerHandle>,
        buttons: bool,
    ) -> Option<Self> {
        let class = world.class(upgrade.class_id()?)?;
        if !buttons {
            let kinds = super::kinds::class_kinds_of(class.fields.mCategory);
            return Some(if super::uck_dispatch::priest_media(kinds) {
                Self::Priest { class: class.as_handle() }
            } else {
                Self::Base(BaseMedia::of(class))
            });
        }
        let tree = world.player_id_of_addr(player).and_then(|id| world.player(id)?.objects.mTechnologies);
        let research = if tree.is_some() { class.research_technologies().to_vec() } else { Vec::new() };
        let human = super::player_kind::kind_of(world, player) == super::player_kind::EeUnitsPlayerKindTag::Human;
        Some(Self::Buttons(ResearchButtons::new(world.data().clone(), human, tree, research, class.fields.mCommands)))
    }

    #[cfg(not(test))]
    pub(super) fn apply(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        catalog: &crate::tech::area_records::AreaRecords,
        player: Option<PlayerHandle>,
        load: bool,
        sim_world: &mut crate::World,
    ) -> Option<ResearchButtons> {
        match self {
            Self::Priest { .. } => {
                let fx = catalog
                    .graphic_effects
                    .get(crate::game_ids::EEGraphicEffectID::kGraphicEffectPriestConversionIndiator as u32);
                catalog.graphic_effects.load(owner, fx, load, false, sim_world);
            }
            Self::Base(base) => base_media(owner, catalog, base, player, load, sim_world),
            Self::Buttons(buttons) => return Some(buttons),
        }
        None
    }
}

#[cfg(not(test))]
fn calamity_media(
    owner: &dyn crate::world::game_hooks::GameWorld,
    environment: &crate::world::environment::Environment,
    player: Option<PlayerHandle>,
    id: u32,
    load: bool,
    sim_world: &mut crate::World,
) {
    use crate::tech::calamity_class::{ClassAsset, ClassKey};
    use crate::units::host_fwd::player_class_media;
    use crate::units::upgrade_media::{
        EE_UNITS_UPGRADE_MEDIA_LOAD, EE_UNITS_UPGRADE_MEDIA_LOAD_BUTTONS, EE_UNITS_UPGRADE_MEDIA_UNLOAD,
        EE_UNITS_UPGRADE_MEDIA_UNLOAD_BUTTONS,
    };

    let catalog = &environment.areas;
    if let Some(class) = sim_world.calamity_classes.class(ClassKey::Index(id)) {
        for asset in class.assets() {
            match asset {
                ClassAsset::Effect(effect) => {
                    catalog.graphic_effects.load(owner, effect as usize, load, false, sim_world);
                }
                ClassAsset::Sound(sound) => {
                    catalog.object_media(owner, sound as usize, load, sim_world);
                }
                ClassAsset::Unit(index) => player_class_media(
                    owner,
                    PlayerHandle::opt_u64(player),
                    index,
                    if load { EE_UNITS_UPGRADE_MEDIA_LOAD } else { EE_UNITS_UPGRADE_MEDIA_UNLOAD },
                    sim_world,
                ),
                ClassAsset::Buttons(index) => player_class_media(
                    owner,
                    PlayerHandle::opt_u64(player),
                    index,
                    if load { EE_UNITS_UPGRADE_MEDIA_LOAD_BUTTONS } else { EE_UNITS_UPGRADE_MEDIA_UNLOAD_BUTTONS },
                    sim_world,
                ),
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Dependency {
    Unit(i32),
    Related(crate::ids::ClassId),
    Graphic(u32),
    Effect(usize),
}

fn dependencies(
    unit_type: i64,
    load: bool,
    related: [Option<crate::ids::ClassId>; 6],
    effects: impl IntoIterator<Item = usize>,
    mut apply: impl FnMut(Dependency, bool),
) {
    const AIRPORT: i64 = ee_data::known::unit::B_AIRPORT as i64;
    const GRANARY: i64 = ee_data::known::unit::B_GRANARY as i64;
    const GRANARY_IMPROVED: i64 = ee_data::known::unit::B_GRANARY_IMPROVED as i64;
    match unit_type {
        AIRPORT => {
            // Airport runway and rally flags.
            apply(Dependency::Unit(ee_data::known::unit::B_AIRPORT_RUNWAY as _), load);
            for id in [0xd4, 0xd5, 0xd6, 0xf5] {
                apply(Dependency::Graphic(id), load);
            }
        }
        GRANARY | GRANARY_IMPROVED => apply(Dependency::Unit(ee_data::known::unit::B_FARM as _), load), // Granaries load farm media.
        _ => {}
    }
    // Projectile, scaffolding, death, death spawn and remains. Packed
    // classes have their own media lifetime.
    for index in [0, 1, 2, 3, 5] {
        if let Some(id) = related[index] {
            apply(Dependency::Related(id), load);
        }
    }
    for handle in effects {
        if handle != 0 {
            apply(Dependency::Effect(handle), load);
        }
    }
}

#[cfg(not(test))]
fn base_media(
    owner: &dyn crate::world::game_hooks::GameWorld,
    catalog: &crate::tech::area_records::AreaRecords,
    base: BaseMedia,
    player: Option<PlayerHandle>,
    load: bool,
    sim_world: &mut crate::World,
) {
    use crate::units::upgrade_media::{EE_UNITS_UPGRADE_MEDIA_LOAD, EE_UNITS_UPGRADE_MEDIA_UNLOAD};
    let graphic = |id, sim_world: &mut crate::World| {
        let fx = catalog.graphic_effects.get(id);
        catalog.graphic_effects.load(owner, fx, load, false, sim_world);
    };
    dependencies(base.unit_type, load, base.related, base.effects, |dep, load| match dep {
        Dependency::Unit(kind) => crate::units::host_fwd::player_class_media(
            owner,
            PlayerHandle::opt_u64(player),
            kind,
            if load { EE_UNITS_UPGRADE_MEDIA_LOAD } else { EE_UNITS_UPGRADE_MEDIA_UNLOAD },
            sim_world,
        ),
        Dependency::Related(id) => {
            super::upgrade_media::UpgradeRequest::class(player, id, load, false).submit(owner, sim_world);
        }
        Dependency::Graphic(id) => graphic(id, sim_world),
        Dependency::Effect(effect) => catalog.graphic_effects.load(owner, effect, load, false, sim_world),
    });
}

#[cfg(test)]
#[path = "uc_media_tests.rs"]
mod tests;
