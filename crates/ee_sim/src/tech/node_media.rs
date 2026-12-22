//! A node's media and cost text (were EETechTreeNode.cpp's `LoadMedia`, `UnloadMedia` and `GetCostString` and
//! EETechTreeEpoch.cpp's `LoadMediaOfKind` and `UnloadMediaOfKind`).
//!
//! The media walk: a node that makes a unit loads (unloads) its unit class's media and buttons, then each effect of its
//! researched event the media that effect uses (a button, an area effect template, a media item, a sound, another
//! class's media), sleeping a millisecond after each effect while loading, then tells the player the node's media are
//! loaded (unloaded).
#![allow(clippy::unnecessary_cast)] // c_long is 32 bits on Windows, 64 on LP64

use ee_base::util::strings::resource_string;
use std::ops::ControlFlow;

use crate::ids::{PlayerHandle, TechNodeId};
use crate::tech::store::TechStore;
use crate::units::upgrade_media::{ButtonAsset, Request, UpgradeRequest, EE_UNITS_UPGRADE_MEDIA_LOAD};
use crate::world::unit_class_fields::ButtonHandle;

#[derive(Debug, PartialEq)]
pub enum Media {
    Button { asset: ButtonAsset, load: bool },
    Sleep,
}

/// Resolve one effect in its issuing session. A preceding callback can
/// replace any of these tables, so never prepare the next row here.
fn publish_asset(world: &mut crate::World, e: &crate::scenario::event::EeScenarioEvEffect, load: bool) -> bool {
    match e.mKind {
        1 => {
            let handle = ButtonHandle::from_index(world.data(), e.mButton);
            if !handle.is_null() {
                let asset = ButtonAsset::read(world.data(), handle);
                world.tech_media(Media::Button { asset, load });
            }
        }
        6 => {
            if let Some(row) = world.shared.graphics.at_index(e.mMediaIndex as u32) {
                let request = crate::geom::graphic_store::GraphicRequest { row, load };
                crate::world::outputs::MediaRequest::graphic(request).queue(world);
            }
        }
        0xf | 0x10 | 0x11 | 0x12 | 0x14 | 0x15 => {
            let handle = world.shared.sounds.handle(e.mSoundID as u32);
            if handle != 0 {
                world.sound_media(handle, load);
            }
        }
        _ => return false,
    }
    true
}

/// Class and template work re-enter the simulation after the tech edit. Only device
/// work goes through the optional technology output consumer.
pub(super) enum MediaStep {
    Published,
    Unit(i32),
    Replacement(i32),
    Area(std::sync::Arc<super::area_records::AreaRecords>, Option<super::area_effect::EeAreaEffectTemplateLinks>),
}

impl MediaStep {
    fn finish(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        player: Option<PlayerHandle>,
        load: bool,
        sim_world: &mut crate::World,
    ) {
        let (class, buttons) = match self {
            Self::Published => return,
            Self::Area(areas, Some(template)) => return areas.template_media(owner, template, load, sim_world),
            Self::Area(_, None) => return,
            Self::Unit(class) => (class, true),
            Self::Replacement(class) => (class, false),
        };
        let slot = class as u32 as usize;
        let op = if load { EE_UNITS_UPGRADE_MEDIA_LOAD } else { Request::Unload };
        UpgradeRequest::slot(PlayerHandle::opt_u64(player), slot, op).submit(owner, sim_world);
        if buttons {
            // Resolve the same slot again after any callbacks from the class load.
            let op = if load { Request::LoadButtons } else { Request::UnloadButtons };
            UpgradeRequest::slot(PlayerHandle::opt_u64(player), slot, op).submit(owner, sim_world);
        }
    }
}

/// Keep the node data that precedes the class callbacks. The research event
/// can change during those callbacks, so resolve its length only afterwards.
pub struct NodeMedia {
    node: TechNodeId,
    id: i32,
    class: Option<i32>,
    sleep_after_step: bool,
    effects: Option<std::ops::Range<usize>>,
}

impl NodeMedia {
    pub fn read(store: &TechStore, node: TechNodeId) -> Self {
        let data = &store.node_data(node).expect("a loaded tech node's data").fields;
        Self {
            node,
            id: data.mID,
            class: data.mMakesUnit.then_some(data.mUnitClass),
            effects: None,
            sleep_after_step: false,
        }
    }

    pub(crate) fn for_kind(store: &TechStore, node: TechNodeId, kind: i32) -> Option<Self> {
        let data = &store.node_data(node).expect("a loaded tech node's data").fields;
        (data.mKind == kind).then(|| Self::read(store, node))
    }

    /// Publish one callback group. The class and buttons use the same saved
    /// class ID. Each later effect is read after the prior output was delivered.
    pub(super) fn publish_next(&mut self, world: &mut crate::World, load: bool) -> Option<MediaStep> {
        if let Some(class) = self.class.take() {
            return Some(MediaStep::Unit(class));
        }
        if std::mem::take(&mut self.sleep_after_step) {
            world.tech_media(Media::Sleep);
            return Some(MediaStep::Published);
        }
        let effects = self.effects.get_or_insert_with(|| {
            let count = world.tech().research_step(self.node, None, None).0 as i32;
            0..count.max(0) as usize
        });
        for index in effects {
            let (_, step) = world.tech().research_step(self.node, Some(index), Some(100000));
            let effect = step.and_then(|step| step.effect);
            // Copy this template’s media links before delivery. Each
            // graphic or sound can re-enter before the next effect is read.
            let step = effect.as_ref().and_then(|e| match e.mKind {
                2 if e.mAttribute == 0x28 => Some(MediaStep::Area(
                    world.shared.areas.clone(),
                    world.area_template(e.mAreaEffect as u32).map(|t| t.links),
                )),
                0x13 => Some(MediaStep::Replacement(e.mNewUnitClass)),
                _ => None,
            });
            if step.is_some() {
                self.sleep_after_step = load;
                return step;
            }
            let asset = effect.as_ref().is_some_and(|e| publish_asset(world, e, load));
            if load {
                world.tech_media(Media::Sleep);
            }
            if load || asset {
                return Some(MediaStep::Published);
            }
        }
        None
    }

    pub fn apply(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        player: Option<PlayerHandle>,
        load: bool,
        sim_world: &mut crate::World,
    ) {
        MediaWalk::Ready(self).apply(owner, player, load, sim_world);
    }
}

/// Preserve the original epoch order but resolve each subsequent node's
/// kind and media only after the preceding node's player callback.
pub(crate) struct EpochMedia {
    first: NodeMedia,
    rest: std::vec::IntoIter<TechNodeId>,
}

impl EpochMedia {
    pub(crate) fn read(store: &TechStore, nodes: Vec<TechNodeId>) -> Option<Self> {
        let mut rest = nodes.into_iter();
        let first = Self::next(store, &mut rest)?;
        Some(Self { first, rest })
    }

    fn next(store: &TechStore, rest: &mut std::vec::IntoIter<TechNodeId>) -> Option<NodeMedia> {
        rest.find_map(|node| NodeMedia::for_kind(store, node, 7))
    }

    fn for_player(world: &crate::World, player: PlayerHandle, epoch: i32) -> Option<(Self, Option<PlayerHandle>)> {
        let player = world.player_by_handle(player).filter(|p| p.is_computer())?;
        if !world.tech().is_epoch_id(epoch) {
            return None;
        }
        let tree = player.objects.mTechnologies?;
        let node = world.tech().tree_get(tree, epoch).expect("the epoch's node");
        let owner = super::tree_objects::tree_owner_in(world, tree);
        world.tech().tree(world.tech().fields(node).mTree?)?;
        let media = Self::read(world.tech(), world.tech().epoch_nodes(node))?;
        Some((media, owner))
    }

    fn apply(
        mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        player: Option<PlayerHandle>,
        load: bool,
        sim_world: &mut crate::World,
    ) {
        self.first.apply(owner, player, load, sim_world);
        while !self.rest.as_slice().is_empty() {
            MediaWalk::Next(&mut self.rest).apply(owner, player, load, sim_world);
        }
    }
}

/// Re-enter after class unloads or a preceding node's player notification.
/// Resolve the current records and publish the first group in the same edit.
pub(super) enum MediaWalk<'a> {
    Ready(NodeMedia),
    AfterClasses(TechNodeId),
    Next(&'a mut std::vec::IntoIter<TechNodeId>),
}

type MediaProgress = ControlFlow<Option<(EpochMedia, Option<PlayerHandle>)>, MediaStep>;

impl MediaWalk<'_> {
    pub(super) fn publish_next(&mut self, world: &mut crate::World, load: bool) -> Option<MediaStep> {
        let media = match self {
            Self::Ready(media) => return media.publish_next(world, load),
            Self::AfterClasses(node) => super::tree_objects::MediaUnload::finish_epoch(world.tech_mut(), *node),
            Self::Next(nodes) => EpochMedia::next(world.tech(), nodes),
        };
        let mut media = media?;
        let emitted = media.publish_next(world, load);
        *self = Self::Ready(media);
        emitted
    }

    /// Once the last class or effect callback has returned, the final
    /// publication edit can also choose the computer player's epoch walk.
    fn advance(&mut self, world: &mut crate::World, player: Option<PlayerHandle>, load: bool) -> MediaProgress {
        if let Some(step) = self.publish_next(world, load) {
            return ControlFlow::Continue(step);
        }
        ControlFlow::Break(match self {
            Self::Ready(media) => player.and_then(|player| EpochMedia::for_player(world, player, media.id)),
            _ => None,
        })
    }

    pub(super) fn apply(
        mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        player: Option<PlayerHandle>,
        load: bool,
        sim_world: &mut crate::World,
    ) {
        loop {
            match self.advance(sim_world, player, load) {
                ControlFlow::Continue(step) => step.finish(owner, player, load, sim_world),
                ControlFlow::Break(epoch) => {
                    if let Some((media, tree_owner)) = epoch {
                        media.apply(owner, tree_owner, load, sim_world);
                    }
                    break;
                }
            }
        }
    }
}

/// The resources of `GetCostString` in its order, with their names' string ids (`IDS_RESOURCE_NAME_*`).
const COST_RESOURCES: [(i32, u16); 5] = [(2, 30116), (5, 30119), (6, 30120), (4, 30118), (3, 30117)];
/// `IDS_CARBON`: wood's name while the game uses carbon
const IDS_CARBON: u16 = 30121;

/// `EETechTreeNode::GetCostString`: "Food: n Gold: n Iron: n Stone: n Wood: n " of the resources the node costs (at
/// 1.0, each shown at `scale`), wood named carbon when `carbon`. A missing string keeps the name before it, as the
/// C++'s failed `GetString` left it.
pub fn cost_string(cost: &mut dyn FnMut(i32, f32) -> i32, scale: f32, carbon: bool) -> String {
    let mut text = String::new();
    let mut name = String::new();
    for (resource, id) in COST_RESOURCES {
        if cost(resource, 1.0) <= 0 {
            continue;
        }
        let id = if resource == 3 && carbon { IDS_CARBON } else { id };
        if let Some(s) = resource_string(id) {
            name = s.to_string();
        }
        text.push_str(&name);
        text.push_str(": ");
        text.push_str(&cost(resource, scale).to_string());
        text.push(' ');
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tech::nodes::EeTechNodeDataFields;

    #[test]
    fn cost_text() {
        let costs = [0, 0, 50, 0, 20, 0, 7];
        let mut cost = |r: i32, s: f32| (costs[r as usize] as f32 * s) as i32;
        assert_eq!(cost_string(&mut cost, 2.0, false), "Food: 100 Iron: 14 Stone: 40 ");
        let mut wood = |r: i32, _s: f32| if r == 3 { 5 } else { 0 };
        assert_eq!(cost_string(&mut wood, 1.0, true), "Carbon: 5 ");
        assert_eq!(cost_string(&mut wood, 1.0, false), "Wood: 5 ");
        assert_eq!(cost_string(&mut |_, _| 0, 1.0, false), "");
    }

    #[test]
    fn epoch_media_uses_the_controller_after_the_class_callback() {
        use crate::units::player_kind::EeUnitsPlayerKindTag;
        use crate::units::player_objects::HumanPlayerHandle;
        let mut world = crate::World::new();
        let store = world.tech_mut();
        let tree = store.new_tree();
        let epoch = store.prepare_epoch(tree, 0);
        let data = &mut store.node_data_mut(epoch).unwrap().fields;
        data.mID = 0;
        data.mMakesUnit = true;
        data.mUnitClass = 5;
        let child = store.prepare_node(epoch);
        let data = &mut store.node_data_mut(child).unwrap().fields;
        data.mID = 101;
        data.mKind = 7;
        store.index_database_node(epoch, 0, child);
        store.finish_database(tree, 1);
        store.tree_fields_mut(tree).mPlayer = HumanPlayerHandle::from_raw(88);
        let mut walk = MediaWalk::Ready(NodeMedia::read(store, epoch));
        let mut player = Box::new(crate::world::Player::new_computer());
        player.kind.mKind = EeUnitsPlayerKindTag::Human;
        player.objects.mTechnologies = Some(tree);
        let handle = PlayerHandle::from_u64(world.register_unplaced_player(player)).unwrap();
        assert!(EpochMedia::for_player(&world, handle, 0).is_none());
        assert!(matches!(walk.advance(&mut world, Some(handle), true), ControlFlow::Continue(MediaStep::Unit(5))));
        world.player_by_handle_mut(handle).unwrap().kind.mKind = EeUnitsPlayerKindTag::Computer;
        let ControlFlow::Break(Some((media, Some(owner)))) = walk.advance(&mut world, Some(handle), true) else {
            panic!("expected the updated computer player's epoch media");
        };
        assert_eq!(owner.raw(), 88);
        assert_eq!(media.first.node, child);
        assert!(EpochMedia::for_player(&world, handle, 101).is_none());
    }

    #[test]
    fn epoch_media_checks_remaining_kinds_only_after_a_matching_callback() {
        let mut world = crate::World::new();
        let store = world.tech_mut();
        let mut node = |kind| {
            let n = store.new_node(false);
            let data = store.new_data();
            store.fields_mut(n).mData = Some(data);
            store.data_mut(data).unwrap().fields.mKind = kind;
            n
        };
        let nodes = [node(1), node(7), node(7), node(2)];
        let mut epoch = EpochMedia::read(store, nodes.to_vec()).unwrap();
        assert_eq!(epoch.first.node, nodes[1]);
        assert_eq!(epoch.rest.as_slice(), &nodes[2..]);
        store.node_data_mut(nodes[2]).unwrap().fields.mKind = 1;
        let changed = &mut store.node_data_mut(nodes[3]).unwrap().fields;
        changed.mKind = 7;
        changed.mMakesUnit = true;
        changed.mUnitClass = 15;
        let mut walk = MediaWalk::Next(&mut epoch.rest);
        assert!(matches!(walk.publish_next(&mut world, true), Some(MediaStep::Unit(15))));
        assert!(matches!(walk, MediaWalk::Ready(ref media) if media.node == nodes[3]));
        assert!(epoch.rest.as_slice().is_empty());
        assert!(MediaWalk::Next(&mut epoch.rest).publish_next(&mut world, true).is_none());
        assert!(world.take_outputs().is_none());
    }

    #[test]
    fn epoch_unload_publishes_the_class_selected_by_the_last_callback() {
        let mut world = crate::World::new();
        let store = world.tech_mut();
        let tree = store.new_tree();
        let node = store.new_node(true);
        let data = store.new_data();
        store.fields_mut(node).mTree = Some(tree);
        store.fields_mut(node).mData = Some(data);
        store.lists_mut(node).unwrap().loaded.push(7);
        let mut walk = MediaWalk::AfterClasses(node);
        store.data_mut(data).unwrap().fields =
            EeTechNodeDataFields { mID: 101, mMakesUnit: true, mUnitClass: 42, ..Default::default() };
        assert!(matches!(walk.publish_next(&mut world, false), Some(MediaStep::Unit(42))));
        assert!(world.tech().lists(node).unwrap().loaded.is_empty());
        assert!(matches!(walk, MediaWalk::Ready(ref media) if media.id == 101));
        assert!(world.take_outputs().is_none());
    }

    // The final media object repeats the first graphic. Both acquisitions
    // must survive and must be balanced on unload, even without a renderer.
    fn install_area_template(world: &mut crate::World) -> [std::sync::Arc<crate::geom::graphic_store::GraphicRow>; 2] {
        use crate::geom::graphic_store::GraphicAllocation;
        use crate::tech::area_effect::EeAreaEffectData;
        use crate::world::graphic_effects::EffectRow;
        let shared = &world.shared;
        let mut graphics = shared.graphics.next_table(None);
        let handles = [1, 2].map(|index| {
            let mut allocation = GraphicAllocation {
                record: Default::default(),
                names: Box::new(std::array::from_fn(|_| Box::default())),
                parts: Default::default(),
            };
            allocation.record.fields.mMediaIndex = index;
            graphics.push(allocation, &shared.collision)
        });
        drop(shared.graphics.replace(graphics, |_| {}));
        let effect = |object| Some(EffectRow { fields: Default::default(), object, linked: [0; 3] });
        shared.graphic_effects.replace(vec![None, effect(handles[0]), effect(handles[1])]);
        let data = EeAreaEffectData { mID: 1, mGraphicEffect: 1, mGraphicEffect18: 2, mMedia: 1, ..Default::default() };
        world.area_templates.push(shared.areas.make_template(&data, crate::ids::AreaMediaHandle::from_raw(handles[0])));
        handles.map(|handle| shared.graphics.lookup(handle).unwrap())
    }

    fn install_button(world: &mut crate::World) -> std::sync::Arc<dyn ee_data::db_tables::Button> {
        use ee_data::db_tables::Button;
        use std::sync::Arc;
        struct Image;
        impl Button for Image {
            fn fields(&self) -> ee_data::tables::EeDataButtonFields {
                Default::default()
            }
            fn name(&self) -> &std::ffi::CStr {
                c"button"
            }
            fn count(&self) -> u32 {
                0
            }
            fn load_media(&self, _: bool) -> i32 {
                panic!("texture I/O must stay outside the node walk")
            }
        }
        let button: Arc<dyn Button> = Arc::new(Image);
        world.install_data(Arc::new(ee_data::tables::SimulationData {
            buttons: vec![Some((34, Arc::downgrade(&button)))],
            ..Default::default()
        }));
        button
    }

    #[test]
    fn item_rows_are_pinned_individually_across_catalog_replacement() {
        use crate::scenario::event::EeScenarioEvEffect;
        use crate::world::outputs::Output;
        let mut world = crate::World::new();
        let item = EeScenarioEvEffect { mKind: 6, mMediaIndex: 1, ..Default::default() };
        let [_, old] = install_area_template(&mut world);
        assert!(publish_asset(&mut world, &item, true));
        let [_, current] = install_area_template(&mut world);
        assert!(publish_asset(&mut world, &item, false));
        let outputs = world.take_outputs().unwrap();
        let [Output::GraphicMedia(first), Output::GraphicMedia(second)] = &outputs[..] else { panic!("item order") };
        assert!(first.load && !second.load);
        assert!(std::sync::Arc::ptr_eq(&old, &first.row));
        assert!(std::sync::Arc::ptr_eq(&current, &second.row));
        assert!(!std::sync::Arc::ptr_eq(&old, &current));
    }

    #[test]
    fn absent_assets_leave_the_step_boundary_without_device_requests() {
        use crate::scenario::event::EeScenarioEvEffect as Effect;
        let mut world = crate::World::new();
        for effect in [
            Effect { mKind: 1, mButton: -1, ..Default::default() },
            Effect { mKind: 6, mMediaIndex: -1, ..Default::default() },
            Effect { mKind: 0x14, mSoundID: 20, ..Default::default() },
        ] {
            assert!(publish_asset(&mut world, &effect, true));
            assert!(publish_asset(&mut world, &effect, false));
        }
        assert!(world.take_outputs().is_none());
    }

    #[test]
    fn the_media_walk() {
        let mut world = crate::World::new();
        let store = world.tech_mut();
        let n = store.new_node(false);
        let data = store.new_data();
        store.fields_mut(n).mData = Some(data);
        store.data_mut(data).unwrap().fields = EeTechNodeDataFields {
            mID: 1074,
            mMakesUnit: true,
            mUnitClass: 9,
            mKind: 7,
            mResearchedEvent: 0,
            ..Default::default()
        };
        use crate::scenario::event::EeScenarioEvEffect as E;
        use crate::scenario::event::{EeScenarioEvent, EvTable};
        use crate::world::outputs::Output;
        let effects = vec![
            E { mKind: 1, mButton: 0, ..Default::default() },
            E { mKind: 2, mAreaEffect: 3, ..Default::default() },
            E { mKind: 2, mAreaEffect: 0, mAttribute: 0x28, ..Default::default() },
            E { mKind: 6, mMediaIndex: 1, ..Default::default() },
            E { mKind: 0x11, mSoundID: 0, ..Default::default() },
            E { mKind: 0x13, mNewUnitClass: 7, ..Default::default() },
            // Missing templates still sleep on load and publish nothing on unload.
            E { mKind: 2, mAreaEffect: -1, mAttribute: 0x28, ..Default::default() },
        ];
        assert!(NodeMedia::for_kind(store, n, 3).is_none());
        let mut walk = NodeMedia::for_kind(store, n, 7).unwrap();
        assert_eq!(walk.id, 1074);
        use crate::world::game_hooks::{GameWorld, TestOwner};
        let [primary, secondary] = install_area_template(&mut world);
        let _button = install_button(&mut world);
        let sound = std::sync::Arc::new(crate::units::audio::SoundRecord::new(Default::default()));
        world.shared.sounds.replace(std::iter::once((87, std::sync::Arc::downgrade(&sound), b"sample".as_slice())));
        let cell = TestOwner(std::sync::Mutex::new(world));
        let owner: &dyn GameWorld = &cell;
        let mut advance = || {
            let Some(step) = owner.update(|world| walk.publish_next(world, true)) else { return false };
            owner.update(|sim_world| step.finish(owner, Some(PlayerHandle::fixture(7)), true, sim_world));
            true
        };
        assert!(advance());
        // The class callback installs the event. Keep its original length
        // even when an effect callback switches the event during the walk.
        owner.update(|world| {
            world.tech_mut().events = EvTable::from_records(
                vec![
                    EeScenarioEvent { mID: 0, mNumEffects: 7, effects: vec![0; 7] },
                    EeScenarioEvent { mID: 1, mNumEffects: 8, effects: (0..8).collect() },
                ],
                effects,
            )
        });
        assert!(advance());
        owner.update(|world| world.tech_mut().node_data_mut(n).unwrap().fields.mResearchedEvent = 1);
        while advance() {}
        let graphic = |row: &std::sync::Arc<crate::geom::graphic_store::GraphicRow>, load| {
            Output::GraphicMedia(crate::geom::graphic_store::GraphicRequest { row: row.clone(), load })
        };
        let sleep = || Output::TechMedia(Media::Sleep);
        let button = |load| {
            let asset = owner.inspect(|world| ButtonAsset::read(world.data(), ButtonHandle::from_raw(34)));
            Output::TechMedia(Media::Button { asset, load })
        };
        let sample = |load| Output::SoundMedia { handle: 87, load };
        let upgrade = |slot, request| Output::UpgradeMedia(UpgradeRequest::slot(7, slot, request));
        assert_eq!(
            owner.update(|world| world.take_outputs()).unwrap(),
            vec![
                upgrade(9, EE_UNITS_UPGRADE_MEDIA_LOAD),
                upgrade(9, Request::LoadButtons),
                button(true),
                sleep(),
                sleep(),
                graphic(&primary, true),
                graphic(&secondary, true),
                graphic(&primary, true),
                sleep(),
                graphic(&secondary, true),
                sleep(),
                sample(true),
                sleep(),
                upgrade(7, EE_UNITS_UPGRADE_MEDIA_LOAD),
                sleep(),
                sleep(),
            ]
        );
        owner.update(|sim_world| {
            NodeMedia::read(sim_world.tech(), n).apply(owner, Some(PlayerHandle::fixture(7)), false, sim_world)
        });
        let unloaded = owner.update(|world| world.take_outputs()).unwrap();
        assert_eq!(
            unloaded,
            vec![
                upgrade(9, Request::Unload),
                upgrade(9, Request::UnloadButtons),
                button(false),
                graphic(&primary, false),
                graphic(&secondary, false),
                graphic(&primary, false),
                graphic(&secondary, false),
                sample(false),
                upgrade(7, Request::Unload),
            ]
        );
    }
}
