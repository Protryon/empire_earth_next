//! Outputs of one simulation update. The game consumes them in sequence
//! after releasing the World. A bounded phase may collect owned notifications.

use super::effects::{EffectHandle, EffectRequest};
use crate::ids::{PlayerHandle, UnitHandle, UnitHandleKey, UnitId};
use crate::units::ag::GroupMarker;
use crate::world::graphic_effects::GraphicEffectId;

/// Scenario graphics refer to the issuing session's media table and live units.
/// Deliver each synchronously before the script resolves its next target.
#[derive(Clone, Debug, PartialEq)]
pub enum ScenarioGraphic {
    Load(GraphicEffectId),
    Unload(GraphicEffectId),
    Weather(GraphicEffectId, Vec<[i32; 2]>),
    Placed(GraphicEffectId, ee_base::math::types::Ge3DPoint),
    Between(GraphicEffectId, [UnitHandle; 2]),
    Unit(GraphicEffectId, UnitHandle),
}

/// Both generations are held by the swap queue until the two notifications
/// have returned. A deferred consumer must still resolve them in this world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnitSwap {
    pub old: UnitId,
    pub new: UnitId,
}

impl UnitSwap {
    pub fn handles(self, world: &crate::World) -> Option<[UnitHandle; 2]> {
        Some([world.units().key_of(self.old)?, world.units().key_of(self.new)?])
    }
}

/// One player's alert playback lifetime, independent of reusable player slots.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct AlertChannel(u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayerAlert {
    Open(AlertChannel),
    Close(AlertChannel),
    PlayIfIdle { channel: AlertChannel, sound: crate::units::player_events::AlertSound },
    Ping { x: i32, y: i32 },
    StopPing,
    Text(i32),
}

/// Ordered CONT capture records for the active contagion helper.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ContagionEvent {
    Helper(crate::tech::contagion_store::ContagionEvent),
    Damage { id: u32, damage: i32 },
    Infect { id: u32 },
    Cure { id: u32 },
}

/// Numeric localization inputs captured before granting a civilization upgrade.
#[derive(Debug, PartialEq)]
pub enum Acquired {
    Power(u32),
    Upgrade { value: f32, category: i32, attribute: i32, power: bool },
    Unknown,
}

/// Changes to the scenario's local presentation and the game's saved
/// seat options. A departure is announced only after the result commits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScenarioNotice {
    SeatOut(u32),
    LocalPlayerOut,
    PrepareBriefing,
    BlinkBriefing,
    BlinkCivilization,
    RedrawMinimap,
}

/// Cinematic presentation is delivered synchronously between scenario
/// edits. Only the game knows about audio devices, forms and the mouse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CinematicCue {
    AudioLatency(u32),
    StopOneShots,
    HideMessages,
    Letterbox { enabled: bool, duration_ms: u32 },
    CloseMainForm,
    EnterControls,
    RestoreControls,
}

/// Synchronous scripted camera commands. Movement endpoints are ordered
/// destination first, origin second. Unit references are save IDs and never
/// retain a simulation record across presentation.
#[derive(Clone, Debug, PartialEq)]
pub enum ScenarioCamera {
    Save(crate::ids::ScenarioManagerId),
    Restore(crate::ids::ScenarioManagerId),
    ResetPath,
    CinematicMode,
    /// Reset rotation, optionally set the zoom, then visit keys in selection order.
    Path {
        zoom: Option<f32>,
        keys: Vec<(crate::ids::SavedUnitId, i32)>,
    },
    Move {
        units: [Option<crate::ids::SavedUnitId>; 2],
        points: [ee_base::math::types::Ge3DPoint; 2],
        tracking: [bool; 2],
        duration: i32,
        zoom: f32,
    },
}

#[derive(Debug, PartialEq)]
pub enum Output {
    Adaptation {
        colour: [f32; 3],
        name: Vec<u8>,
        acquired: Acquired,
    },
    Insurance {
        colour: [f32; 3],
        resource: i64,
        shown: i32,
    },
    Audio(crate::units::audio::Audio),
    Llm(crate::ai::llm::LlmRequest),
    PlayerAlert(PlayerAlert),
    /// The simulation removed this seat; mirror the departure before its
    /// result announcement. This is presentation only, never a network order.
    PlayerDeparture {
        slot: u32,
        player: PlayerHandle,
    },
    /// Deliver before the corresponding saved result is committed.
    ResultAnnouncement {
        won: bool,
        name: Vec<u8>,
    },
    Effect {
        request: EffectRequest<'static>,
        reserved: Option<EffectHandle>,
    },
    AreaIcon(super::effects::AreaIcon),
    DestroyEffect(EffectHandle),
    FinishFire(EffectHandle),
    Contagion(ContagionEvent),
    OrderMedia(crate::tech::calamity_record::OrderMedia),
    ObserveOrder(crate::tech::calamity_record::OrderObservation),
    ObserveCalamity(crate::tech::calamity_record::CastObservation),
    /// A transport proposal only. Applying it locally would bypass server
    /// validation and duplicate the order when its accepted frame arrives.
    ProposeReplant {
        unit_id: crate::ids::SavedUnitId,
    },
    SwapCamera(UnitSwap),
    SwapEffects(UnitSwap),
    RefreshGroup,
    WonderStarted {
        player: Vec<u8>,
        name_id: i32,
    },
    MayNotUnpack,
    UpdateJit,
    GroupMarker(GroupMarker),
    ImprovementRejected(Vec<u8>),
    ShowEpochName,
    TechMedia(crate::tech::node_media::Media),
    ScenarioSound(std::num::NonZeroUsize),
    /// One-shot file request. No sample or device instance is returned.
    ScenarioSoundFile(Vec<u8>),
    /// Display immediately, including the empty line sent to non-speakers.
    ScenarioDisplay(Vec<u8>),
    /// A headless round has committed this message. Acknowledge by ID,
    /// independently of whether a display is attached.
    ScenarioDialog {
        id: crate::scenario::round::DialogId,
        message: Box<crate::scenario::elements::EESMDialogMessage>,
    },
    ScenarioNotice(ScenarioNotice),
    /// Session-local adapter links must be released synchronously, in retirement order.
    ScenarioWeather(super::environment::WeatherProjection),
    Cinematic(CinematicCue),
    ScenarioCamera(ScenarioCamera),
    ScenarioGraphic(ScenarioGraphic),
    /// SMEW payload up to the live camera key count and path cursor.
    ScenarioEffectTrace(Vec<u8>),
    ScenarioFade {
        visible: bool,
        duration_ms: u32,
    },
    ScenarioChatLog {
        text: Vec<u8>,
        duration_ms: u32,
    },
    /// A message for the player's interface.
    Ui(super::ui_posts::UiPost),
    /// A message for the background media loader.
    Preload(super::preload::PreloadPost),
    #[cfg(test)]
    UpgradeMedia(crate::units::upgrade_media::UpgradeRequest),
    GraphicMedia(crate::geom::graphic_store::GraphicRequest),
    SoundMedia {
        handle: usize,
        load: bool,
    },
    #[cfg(test)]
    Researched(i32),
}

impl Output {
    /// Only independent values may cross a phase boundary. A new variant
    /// stays synchronous until its resource and timing constraints are known.
    pub(super) fn can_defer(&self) -> bool {
        matches!(
            self,
            Self::Llm(_)
                | Self::PlayerAlert(_)
                | Self::RefreshGroup
                | Self::WonderStarted { .. }
                | Self::MayNotUnpack
                | Self::UpdateJit
                | Self::Preload(_)
                | Self::Ui(_)
                | Self::ImprovementRejected(_)
                | Self::ShowEpochName
        )
    }
}

/// A detached playback or asset request. Prepare the object and release
/// catalog locks before publication. Each submission may synchronously
/// deliver the request and reenter the simulation.
pub(crate) struct MediaRequest(Output);

impl MediaRequest {
    #[cfg(not(test))]
    pub(crate) fn insurance(colour: [f32; 3], resource: i64, shown: i32) -> Self {
        Self(Output::Insurance { colour, resource, shown })
    }

    #[cfg(test)]
    pub(crate) fn upgrade(request: crate::units::upgrade_media::UpgradeRequest) -> Self {
        Self(Output::UpgradeMedia(request))
    }

    #[cfg(not(test))]
    pub(crate) fn scenario_display(text: &[u8]) -> Self {
        Self(Output::ScenarioDisplay(text.to_vec()))
    }

    #[cfg(not(test))]
    pub(crate) fn scenario_camera(command: ScenarioCamera) -> Self {
        Self(Output::ScenarioCamera(command))
    }

    #[cfg(not(test))]
    pub(crate) fn scenario_weather(change: super::environment::WeatherProjection) -> Self {
        Self(Output::ScenarioWeather(change))
    }

    pub(crate) fn scenario_notice(notice: ScenarioNotice) -> Self {
        Self(Output::ScenarioNotice(notice))
    }

    #[cfg(not(test))]
    pub(crate) fn refresh_group() -> Self {
        Self(Output::RefreshGroup)
    }

    pub(crate) fn scenario_fade(visible: bool, duration_ms: u32) -> Self {
        Self(Output::ScenarioFade { visible, duration_ms })
    }

    pub(crate) fn scenario_log(text: &[u8], duration_ms: u32) -> Self {
        Self(Output::ScenarioChatLog { text: text.to_vec(), duration_ms })
    }

    pub(crate) fn scenario_sound_file(prefix: &[u8], filename: &[u8]) -> Self {
        Self(Output::ScenarioSoundFile([b"Sounds\\".as_slice(), prefix, filename].concat()))
    }

    pub(crate) fn audio(request: crate::units::audio::Audio) -> Self {
        Self(Output::Audio(request))
    }

    pub(crate) fn effect(request: EffectRequest<'static>) -> Self {
        Self(Output::Effect { request, reserved: None })
    }

    pub(crate) fn graphic(request: crate::geom::graphic_store::GraphicRequest) -> Self {
        Self(Output::GraphicMedia(request))
    }

    pub(crate) fn sound(handle: usize, load: bool) -> Self {
        Self(Output::SoundMedia { handle, load })
    }

    #[track_caller]
    pub(crate) fn submit(self, owner: &dyn super::game_hooks::GameWorld, sim_world: &mut crate::World) {
        let _ = self.submit_with_caster(owner, None, sim_world);
    }

    /// If this is the first unload request, sample the caster before the
    /// consumer can transfer it. Later requests use the selected player.
    #[track_caller]
    pub(crate) fn submit_with_caster(
        self,
        owner: &dyn super::game_hooks::GameWorld,
        caster: Option<Option<crate::ids::UnitHandle>>,
        sim_world: &mut crate::World,
    ) -> Option<Option<crate::ids::PlayerHandle>> {
        {
            let world = &mut *sim_world;
            let player = caster.map(|caster| crate::tech::calamity_record::media_player(world, caster));
            self.queue(world);
            owner.flush_outputs_in(world);
            player
        }
    }

    pub(crate) fn queue(self, world: &mut crate::World) {
        match self.0 {
            Output::Effect { request, reserved: None } => world.emit_effect(request),
            output => world.outputs.push(output),
        }
    }
}

impl crate::World {
    pub(crate) fn scenario_dialog(
        &mut self,
        id: crate::scenario::round::DialogId,
        message: crate::scenario::elements::EESMDialogMessage,
    ) {
        self.outputs.push(Output::ScenarioDialog { id, message: Box::new(message) });
    }

    pub(crate) fn cinematic_cue(&mut self, cue: CinematicCue) {
        self.outputs.push(Output::Cinematic(cue));
    }

    pub(crate) fn announce_adaptation(&mut self, colour: [f32; 3], name: Vec<u8>, acquired: Acquired) {
        self.outputs.push(Output::Adaptation { colour, name, acquired });
    }

    #[cfg(not(test))]
    pub(crate) fn announce_departure(&mut self, slot: u32, player: PlayerHandle) {
        self.outputs.push(Output::PlayerDeparture { slot, player });
    }

    pub(crate) fn announce_result(&mut self, won: bool, name: Vec<u8>) {
        self.outputs.push(Output::ResultAnnouncement { won, name });
    }

    #[cfg(not(test))]
    pub(crate) fn contagion_event(&mut self, event: ContagionEvent) {
        if self.shared.recording.active() {
            self.outputs.push(Output::Contagion(event));
        }
    }

    #[cfg(not(test))]
    pub(crate) fn finish_fire(&mut self, handle: EffectHandle) {
        self.outputs.push(Output::FinishFire(handle));
    }

    /// A game that nobody hears keeps its voices, but tells no device about them.
    pub(crate) fn request_audio(&mut self, request: crate::units::audio::Audio) {
        if !self.shared.sounds.unheard() {
            MediaRequest::audio(request).queue(self);
        }
    }

    pub(crate) fn sound_media(&mut self, handle: usize, load: bool) {
        MediaRequest::sound(handle, load).queue(self);
    }

    pub(crate) fn request_llm(&mut self, request: crate::ai::llm::LlmRequest) {
        self.outputs.push(Output::Llm(request));
    }

    pub(crate) fn open_alerts(&mut self) -> AlertChannel {
        self.last_alert_channel = self.last_alert_channel.checked_add(1).expect("alert channel IDs exhausted");
        let channel = AlertChannel(self.last_alert_channel);
        self.player_alert(PlayerAlert::Open(channel));
        channel
    }

    pub(crate) fn player_alert(&mut self, alert: PlayerAlert) {
        self.outputs.push(Output::PlayerAlert(alert));
    }

    #[cfg(not(test))]
    pub(crate) fn local_feedback(&mut self, player: Option<PlayerHandle>, event: Output) {
        if crate::units::player_units::Roster::Current.resolve(self) == PlayerHandle::opt_u64(player) {
            self.outputs.push(event);
        }
    }

    pub(crate) fn observe_calamity(&mut self, cast: crate::tech::calamity_record::CastObservation) {
        self.outputs.push(Output::ObserveCalamity(cast));
    }

    pub(crate) fn tech_media(&mut self, request: crate::tech::node_media::Media) {
        self.outputs.push(Output::TechMedia(request));
    }

    pub(crate) fn scenario_sound(&mut self, sound: std::num::NonZeroUsize) {
        self.outputs.push(Output::ScenarioSound(sound));
    }

    #[cfg(test)]
    pub(crate) fn researched(&mut self, id: i32) {
        self.outputs.push(Output::Researched(id));
    }

    /// Keep the epoch title in the owning tree before notifying the local UI.
    pub(crate) fn show_epoch_name(&mut self, tree: crate::ids::TechTreeId, epoch: i32) {
        let title = self.tech().epoch_title_id(epoch);
        self.tech_mut().tree_fields_mut(tree).mEpochNameID = title;
        self.outputs.push(Output::ShowEpochName);
    }

    pub fn update_tech_interface(&mut self, tree: crate::ids::TechTreeId, changed: bool) {
        let Some(current) = super::WorldView::from_world(self).and_then(|v| v.current_player()) else { return };
        let fields = self.tech().tree_fields(tree);
        let player_id = self.player_by_handle(current.handle()).map_or(0, |p| p.raw_id());
        if i64::from(fields.mPlayerIndex) != i64::from(player_id) {
            return;
        }
        if changed {
            self.show_epoch_name(tree, fields.mCurrentEpoch);
        } else {
            self.refresh_group();
        }
    }

    pub fn request_replant(&mut self, unit_id: u32) {
        self.outputs.push(Output::ProposeReplant { unit_id: crate::ids::SavedUnitId::new(unit_id) });
    }

    pub(crate) fn refresh_group(&mut self) {
        self.outputs.push(Output::RefreshGroup);
    }

    /// A wonder or its builder may be gone before a host displays the chat.
    pub(crate) fn announce_wonder(&mut self, builder: impl UnitHandleKey, building: impl UnitHandleKey) {
        let Some(id) = self.units().get_by_handle(builder).and_then(|u| u.rts.mPlayer) else { return };
        let Some(player) = self.player_by_handle(self.player_handle(id)) else { return };
        let Some(class) = self.units().get_by_handle(building).and_then(|u| self.class(u.unit.mUnitClass?)) else {
            return;
        };
        self.outputs.push(Output::WonderStarted {
            player: player.names.mName.bytes_vec(),
            name_id: class.fields.mNameStringID,
        });
    }

    pub(crate) fn begin_unit_swap(&mut self, old: UnitHandle, new: UnitHandle) -> UnitSwap {
        let pair = UnitSwap {
            old: self.units().id_of_handle(old).expect("held original unit"),
            new: self.units().id_of_handle(new).expect("held replacement unit"),
        };
        self.outputs.push(Output::SwapCamera(pair));
        pair
    }

    pub(crate) fn finish_unit_swap(&mut self, pair: UnitSwap, manager: Option<crate::ids::ScenarioManagerId>) {
        self.swap_contagions(pair);
        if let Some(manager) = manager {
            let old = self.units().get(pair.old).expect("held original unit").rts.mUnitID;
            let new = self.units().get(pair.new).expect("held replacement unit").rts.mUnitID;
            self.scenario_mut().replace_unit(manager, old, new);
        }
        #[cfg(not(test))]
        self.swap_projectiles(pair);
        self.outputs.push(Output::SwapEffects(pair));
    }

    pub fn show_group_marker(&mut self, marker: GroupMarker) {
        self.outputs.push(Output::GroupMarker(marker));
    }

    pub fn improvement_rejected(&mut self, bytes: Vec<u8>) {
        self.outputs.push(Output::ImprovementRejected(bytes));
    }

    pub(crate) fn has_outputs(&self) -> bool {
        !self.outputs.is_empty()
    }

    /// Return owned events in production order so no borrow spans host I/O.
    pub fn take_outputs(&mut self) -> Option<Vec<Output>> {
        #[cfg(not(test))]
        self.queued_endpoints.clear();
        self.has_outputs().then(|| std::mem::take(&mut self.outputs))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wonder_announcement_survives_builder_and_player_removal() {
        use crate::ids::{ClassId, PlayerId};
        use crate::world::{Player, Unit, UnitClass};

        let mut world = crate::World::new();
        let id = PlayerId::new(1).unwrap();
        let mut player = Box::<Player>::default();
        player.names.mName = crate::wide_text::WideText::new();
        player.names.mName.assign_bytes(b"builder");
        world.set_player(id, player);
        let class_id = ClassId::new(8);
        let mut class = UnitClass::new();
        class.fields.mNameStringID = 42;
        world.unit_classes_mut().insert(class_id, class);
        let mut actor = Unit::new(true);
        actor.rts.mPlayer = Some(id);
        let (key, builder) = world.units_mut().insert(Box::new(actor), true);
        let mut wonder = Unit::new(true);
        wonder.unit.mUnitClass = Some(class_id);
        let (_, building) = world.units_mut().insert(Box::new(wonder), true);

        world.announce_wonder(builder, building);
        world.units_mut().remove(key);
        world.take_player(id);
        world.announce_wonder(builder, building);
        world.refresh_group();
        assert_eq!(
            world.take_outputs().unwrap(),
            [Output::WonderStarted { player: b"builder".to_vec(), name_id: 42 }, Output::RefreshGroup]
        );
    }

    #[test]
    fn swaps_rewrite_only_the_selected_scenario_between_notifications() {
        use crate::scenario::lists::ScenarioElementKind::Objects;
        use crate::world::Unit;

        let mut world = crate::World::new();
        let mut insert = |id| {
            let mut unit = Unit::new(true);
            unit.rts.mUnitID = id;
            world.units_mut().insert_unit(Box::new(unit), false)
        };
        let (key, old) = insert(0xff00_0012);
        let (_, new) = insert(5);
        let store = world.scenario_mut();
        let a = store.new_manager();
        let b = store.new_manager();
        let [first, second, other] = [a, a, b].map(|manager| {
            let id = store.new_element(Objects);
            store.manager_mut(manager).unwrap().lists.list_mut(Objects).push(id);
            store.element_mut(id).unwrap().as_object_mut().unwrap().mUnits.items = vec![0xff00_0012, 3, 0xff00_0012];
            id
        });
        let ids =
            |world: &crate::World, id| world.scenario().element(id).unwrap().as_object().unwrap().mUnits.items.clone();
        let pair = world.begin_unit_swap(old, new);
        assert_eq!(world.take_outputs().unwrap(), [Output::SwapCamera(pair)]);
        assert_eq!(ids(&world, first), [0xff00_0012, 3, 0xff00_0012]);

        // The preceding operation can change the replacement's saved ID.
        world.units_mut().get_mut(pair.new).unwrap().rts.mUnitID = u32::MAX;
        world.finish_unit_swap(pair, Some(a));
        assert_eq!(world.take_outputs().unwrap(), [Output::SwapEffects(pair)]);
        for id in [first, second] {
            assert_eq!(ids(&world, id), [u32::MAX, 3, u32::MAX]);
        }
        assert_eq!(ids(&world, other), [0xff00_0012, 3, 0xff00_0012]);
        assert_eq!(pair.handles(&world), Some([old, new]));
        world.units_mut().remove(key);
        world.units_mut().insert(Box::new(Unit::new(true)), false);
        assert_eq!(pair.handles(&world), None);
    }

    #[test]
    fn outputs_are_ordered_and_isolated_and_do_not_cross_reset() {
        let mut first = crate::World::new();
        let mut second = crate::World::new();
        let marker = GroupMarker {
            player_id: 1,
            queue: 0,
            placement: crate::units::ag::MarkerPlacement::AttackGround([3., 4., 0.]),
        };
        first.request_replant(17);
        second.refresh_group();
        first.show_group_marker(marker);
        first.refresh_group();
        first.request_replant(0x8000_0001);
        first.improvement_rejected(vec![123]);
        assert_eq!(
            first.take_outputs().unwrap(),
            [
                Output::ProposeReplant { unit_id: crate::ids::SavedUnitId::new(17) },
                Output::GroupMarker(marker),
                Output::RefreshGroup,
                Output::ProposeReplant { unit_id: crate::ids::SavedUnitId::new(0x8000_0001) },
                Output::ImprovementRejected(vec![123]),
            ]
        );
        assert!(first.take_outputs().is_none());
        assert_eq!(second.take_outputs().unwrap(), [Output::RefreshGroup]);
        second.request_replant(12);
        second.clear();
        assert!(second.take_outputs().is_none());
    }
}
