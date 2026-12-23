//! Presentation effects execute synchronously against the active scenario run.

/// Only the first media input is detached. Dialogue evaluation still
/// resolves its speaker and sound filename after callbacks.
#[derive(Debug, PartialEq)]
pub(super) enum MediaAction {
    PlaySound(Vec<u8>),
    ChangeText { section: u32, clear: bool },
    Dialogue { recipients: u32, message: Vec<u8> },
    Chat { recipients: u32, log: bool, message: Vec<u8> },
}

impl MediaAction {
    pub(super) fn read(
        fields: &super::fields::EeScenarioEffectFields,
        filename: &[u8],
        message: &[u8],
    ) -> Option<Self> {
        use super::ids::*;
        if fields.mType != EE_SCENARIO_SM_EFFECT_MEDIA as u32 {
            return None;
        }
        let recipients = fields.mMessagePlayer;
        match fields.mMediaAction as i32 {
            EE_SCENARIO_SM_MEDIA_ACTION_PLAY_SOUND => Some(Self::PlaySound(filename.to_vec())),
            EE_SCENARIO_SM_MEDIA_ACTION_CHANGE_TEXT => {
                Some(Self::ChangeText { section: fields.mTextObject, clear: fields.mIsClearText })
            }
            EE_SCENARIO_SM_MEDIA_ACTION_SEND_DIALOGUE => Some(Self::Dialogue { recipients, message: message.to_vec() }),
            EE_SCENARIO_SM_MEDIA_ACTION_SEND_CHAT_MESSAGE => {
                Some(Self::Chat { recipients, log: fields.mDuration > 0, message: message.to_vec() })
            }
            _ => None,
        }
    }
}

/// Deliver the expanded text to one selected player. Duration is resolved
/// only after player choice and token expansion have finished.
pub enum MessageTarget {
    Dialogue { cinematic: bool },
    Log,
}

#[derive(Clone, Copy)]
pub enum FlareTarget {
    Tile(i32, i32),
    Object(u32),
}

pub trait MediaEffects {
    fn flare(&mut self, player: i32, target: FlareTarget, sim_world: &mut crate::World);
    fn play_sound(&mut self, filename: &[u8], sim_world: &mut crate::World);
    fn change_text(&mut self, section: u32, clear: bool, sim_world: &mut crate::World);
    fn expand_message(&mut self, message: &[u8], sim_world: &mut crate::World);
    fn deliver_message(&mut self, target: MessageTarget, sim_world: &mut crate::World);
    fn display_empty(&mut self, sim_world: &mut crate::World);
    fn chat_box(&mut self, sim_world: &mut crate::World);
    fn in_cinematic(&mut self, sim_world: &crate::World) -> bool;
    fn start_cinematic(&mut self, sim_world: &mut crate::World);
    fn end_after_dialogue(&mut self, sim_world: &mut crate::World);
    fn camera_reset(&mut self, sim_world: &mut crate::World);
    fn camera_path(
        &mut self,
        zoom: Option<f32>,
        keys: Vec<(crate::ids::SavedUnitId, i32)>,
        sim_world: &mut crate::World,
    );
    fn camera_mode(&mut self, sim_world: &mut crate::World);
    fn camera_move(
        &mut self,
        end: Option<u32>,
        start: Option<u32>,
        tracking: [bool; 2],
        duration: i32,
        level: f32,
        sim_world: &mut crate::World,
    );
}

#[cfg(test)]
use super::effect_trace::Trace;
#[cfg(test)]
impl<T: super::host::Host> MediaEffects for T {
    fn flare(&mut self, player: i32, target: FlareTarget, sim_world: &mut crate::World) {
        let tile = match target {
            FlareTarget::Tile(x, y) => (x, y),
            FlareTarget::Object(object) => {
                use super::effect::{count, unit_at};
                let unit = (0..count(self, object, sim_world)).find_map(|i| {
                    let id = unit_at(self, object, i, sim_world);
                    self.effect_unit(id as u32, sim_world)
                });
                let Some(unit) = unit.filter(|u| u.complex()) else { return };
                let Some(target) =
                    unit.container.map_or(Some(unit), |id| self.effect_unit(id, sim_world)).filter(|u| u.on_tile)
                else {
                    return;
                };
                target.tile
            }
        };
        self.record(Trace::Flare, &[i64::from(player), i64::from(tile.0), i64::from(tile.1)]);
    }
    fn play_sound(&mut self, _: &[u8], _sim_world: &mut crate::World) {
        self.record(Trace::PlaySound, &[]);
    }
    fn change_text(&mut self, section: u32, clear: bool, _sim_world: &mut crate::World) {
        self.record(Trace::ChangeText, &[i64::from(section), i64::from(clear)]);
    }
    fn expand_message(&mut self, _: &[u8], _sim_world: &mut crate::World) {
        self.record(Trace::ExpandMessage, &[]);
    }
    fn deliver_message(&mut self, target: MessageTarget, _sim_world: &mut crate::World) {
        match target {
            MessageTarget::Dialogue { cinematic } => self.record(Trace::Dialogue, &[i64::from(cinematic)]),
            MessageTarget::Log => self.record(Trace::ChatLog, &[]),
        };
    }
    fn display_empty(&mut self, _sim_world: &mut crate::World) {
        self.record(Trace::DisplayEmpty, &[]);
    }
    fn chat_box(&mut self, _sim_world: &mut crate::World) {
        self.record(Trace::ChatBox, &[]);
    }
    fn in_cinematic(&mut self, sim_world: &crate::World) -> bool {
        self.record(Trace::InCinematic, &[]) != 0
    }
    fn start_cinematic(&mut self, _sim_world: &mut crate::World) {
        self.record(Trace::StartCinematic, &[]);
    }
    fn end_after_dialogue(&mut self, _sim_world: &mut crate::World) {
        let action = if self.record(Trace::DialogIdle, &[]) != 0 { Trace::EndCinematic } else { Trace::TimedNotRun };
        self.record(action, &[]);
    }
    fn camera_reset(&mut self, _sim_world: &mut crate::World) {
        self.record(Trace::CameraReset, &[]);
    }
    fn camera_path(
        &mut self,
        zoom: Option<f32>,
        keys: Vec<(crate::ids::SavedUnitId, i32)>,
        _sim_world: &mut crate::World,
    ) {
        self.record(Trace::CameraTurnReset, &[]);
        if let Some(level) = zoom {
            self.record(Trace::CameraZoom, &[i64::from(level.to_bits())]);
        }
        for (id, duration) in keys {
            self.record(Trace::CameraKey, &[i64::from(id.raw()), i64::from(duration)]);
        }
        self.record(Trace::CameraStart, &[]);
    }
    fn camera_mode(&mut self, _sim_world: &mut crate::World) {
        self.record(Trace::CameraMode, &[]);
    }
    fn camera_move(
        &mut self,
        end: Option<u32>,
        start: Option<u32>,
        tracking: [bool; 2],
        duration: i32,
        level: f32,
        _sim_world: &mut crate::World,
    ) {
        self.record(
            Trace::CameraMove,
            &[
                end.map_or(-1, i64::from),
                start.map_or(-1, i64::from),
                i64::from(tracking[0]) | (i64::from(tracking[1]) << 1),
                i64::from(duration),
                i64::from(level.to_bits()),
            ],
        );
    }
}

use super::{
    elements::{EESMDialogMessage, EESMMediaStrings},
    objeval::Start,
    store::{ScenarioCameraKey, ScenarioLists},
};
use crate::ids::ScenarioElementId;
use crate::world::unit_arrays::VecMember;
use ee_base::math::types::{Ge3DPoint, GeTransformation};

/// Both effects require a full-volume, registered one-shot. Resolve the
/// current session's catalog only when the trigger reaches the sound.
pub(super) fn trumpets(
    owner: &dyn crate::world::game_hooks::GameWorld,
    sounds: &crate::units::audio::Sounds,
    sim_world: &mut crate::World,
) {
    let handle = sounds.handle(crate::game_ids::EESoundID::kSoundTrumpets as u32);
    if handle != 0 {
        sounds.one_shot(owner, handle, [1., 0., 1.], sim_world);
    }
}

fn edit_section(strings: &mut EESMMediaStrings, section: u32, description: Option<&[u8]>) {
    let target = match section {
        0 => &mut strings.mHints,
        1 => &mut strings.mInstructions,
        2 => &mut strings.mHistory,
        _ => return,
    };
    if let Some(description) = description {
        let mut text = target.bytes_vec();
        text.push(b'\n');
        text.extend_from_slice(description);
        target.assign_bytes(&text);
    } else {
        target.assign_str("");
    }
}

/// Build a presentation key from a scripted duration and the current camera and unit transforms.
pub fn camera_key(
    offset: Ge3DPoint,
    focus: Ge3DPoint,
    offset_turn: GeTransformation,
    duration: i32,
) -> ScenarioCameraKey {
    ScenarioCameraKey {
        offset,
        focus,
        offset_turn,
        changed: duration == 0,
        rate: if duration == 0 { 0.0 } else { 1.0 / duration as f32 },
        ..Default::default()
    }
}

fn speaker(
    world: &crate::World,
    object: ScenarioElementId,
    view: Option<crate::world::WorldView<'_>>,
    installed: bool,
) -> Option<(u32, u32)> {
    let o = world.scenario().element(object).and_then(|o| o.as_object()).expect("live object");
    let id = *o.mUnits.as_slice().first()?;
    let unit = if installed {
        crate::units::uu_cases::scenario_unit_in(world, id)
    } else {
        crate::units::uu_cases::world_unit_in_view(world, view?, id)
    };
    Some(
        crate::world::UnitView::from_world_handle(world, Some(unit?))
            .map_or((0, 0), |u| (u.class_in(world).map_or(0, |k| k.unit_type() as u32), u.id())),
    )
}

struct Dialogue {
    effect: ScenarioElementId,
    object: ScenarioElementId,
    speed: i32,
    duration: u32,
    cinematic: bool,
}

impl Dialogue {
    fn prepare(
        lists: ScenarioLists<'_>,
        effect: ScenarioElementId,
        cinematic: bool,
        seed: Option<u32>,
    ) -> (Start, Self) {
        let fields = &lists.by_id(effect).and_then(|e| e.as_effect()).expect("live effect").mFields;
        let duration = fields.mDuration.wrapping_mul(1000);
        let start = Start::at(&lists, fields.mObject, seed).expect("live dialogue object");
        let object = start.id;
        (start, Self { effect, object, speed: fields.mIntValue1, duration, cinematic })
    }
}

/// The speaker and filename may both have changed during object evaluation.
pub(super) struct DialogueMedia {
    speaker: Option<(u32, u32)>,
    file: Vec<u8>,
}

impl DialogueMedia {
    pub(super) fn read(
        world: &crate::World,
        view: Option<crate::world::WorldView<'_>>,
        installed: bool,
        effect: ScenarioElementId,
        object: ScenarioElementId,
    ) -> Self {
        let speaker = speaker(world, object, view, installed);
        let file = world
            .scenario()
            .element(effect)
            .and_then(|e| e.as_effect())
            .map(|e| e.mFileName.bytes_vec())
            .unwrap_or_default();
        Self { speaker, file }
    }

    fn apply(self, message: &mut EESMDialogMessage, speed: i32) -> Vec<u8> {
        if let Some((unit_type, unit_id)) = self.speaker {
            message.mFields.mUnitType = unit_type;
            message.mFields.mScrollSpeed = speed;
            message.mFields.mUnitID = unit_id;
        }
        self.file
    }
}

/// Detach text from the active run before any nested evaluation.
fn dialogue_text(text: &[u8]) -> EESMDialogMessage {
    let mut message = EESMDialogMessage::new();
    message.mText.assign_bytes(text);
    message
}

/// Nested effects queue their messages first. Resolve the media and manager
/// after evaluation, and keep the campaign prefix supplied for this round.
fn queue_dialogue(
    scene: super::world_views::ScenarioContext<'_>,
    edit: super::world_views::ScenarioEdit<'_, '_>,
    mut message: EESMDialogMessage,
    request: Dialogue,
) {
    message.mFields.mDuration = request.duration;
    message.mFields.mIsCinematic = request.cinematic;
    let media = edit.dialogue(request.effect, request.object);
    let file = media.apply(&mut message, request.speed);
    let mut path = scene.inputs.sound_prefix.to_vec();
    path.extend_from_slice(&file);
    message.mSound.assign_bytes(&path);
    if let Some(manager) = scene.manager(edit.world()).and_then(|id| edit.manager(id)) {
        manager.messages.items.push(message);
    }
}

#[cfg(not(test))]
mod live {
    use super::*;
    use crate::scenario::{cinematic, entry, host::EeScenarioHost};
    use crate::world::outputs::{MediaRequest, ScenarioCamera, ScenarioNotice};
    impl MediaEffects for EeScenarioHost<'_> {
        fn flare(&mut self, player: i32, target: FlareTarget, sim_world: &mut crate::World) {
            let mut events = None;
            while let Some(boundary) = self
                .scene
                .edit(|edit| edit.flare(player as usize, target, self.scene.offline_local, &mut events), sim_world)
            {
                boundary.deliver(self.scene.owner(), sim_world);
            }
        }

        fn play_sound(&mut self, filename: &[u8], sim_world: &mut crate::World) {
            crate::world::outputs::MediaRequest::scenario_sound_file(self.scene.inputs.sound_prefix, filename)
                .submit(self.scene.owner(), sim_world);
        }

        fn change_text(&mut self, section: u32, clear: bool, sim_world: &mut crate::World) {
            MediaRequest::scenario_notice(ScenarioNotice::PrepareBriefing).submit(self.scene.owner(), sim_world);
            if section <= 2 && (clear || self.ctx.run_mut().is_some()) {
                let effect = if clear { None } else { self.ctx.effect() };
                self.scene.edit(
                    |edit| {
                        let Some((s, id)) = edit.current() else { return };
                        let desc = (!clear).then(|| {
                            effect
                                .and_then(|id| s.element(id)?.as_effect().map(|e| e.mDescription.bytes_vec()))
                                .unwrap_or_default()
                        });
                        if let Some(m) = s.manager_mut(id) {
                            edit_section(&mut m.media_strings, section, desc.as_deref());
                        }
                    },
                    sim_world,
                );
            }
            trumpets(self.scene.owner(), &self.scene.session().shared.sounds, sim_world);
            MediaRequest::scenario_notice(ScenarioNotice::BlinkBriefing).submit(self.scene.owner(), sim_world);
        }

        fn expand_message(&mut self, message: &[u8], sim_world: &mut crate::World) {
            entry::expand_message(self.scene, self.ctx.run_mut().expect("effect run"), message, sim_world);
        }

        fn display_empty(&mut self, sim_world: &mut crate::World) {
            if self.ctx.run_mut().is_some() {
                crate::world::outputs::MediaRequest::scenario_display(&[]).submit(self.scene.owner(), sim_world);
            }
        }

        fn chat_box(&mut self, sim_world: &mut crate::World) {
            if let Some(run) = self.ctx.run_mut() {
                crate::world::outputs::MediaRequest::scenario_display(run.text.bytes())
                    .submit(self.scene.owner(), sim_world);
            }
        }

        fn deliver_message(&mut self, target: MessageTarget, sim_world: &mut crate::World) {
            let scene = self.scene;
            let run = self.ctx.run_mut().expect("effect run");
            let effect = run.effect;
            let MessageTarget::Dialogue { cinematic } = target else {
                scene.edit(|edit| edit.chat_log(effect, run.text.bytes()), sim_world);
                return;
            };
            let text = dialogue_text(run.text.bytes());
            entry::evaluate_then(
                scene,
                false,
                |records, seed| Some(Dialogue::prepare(records.current_lists(), effect, cinematic, seed)),
                Some(|edit: super::super::world_views::ScenarioEdit<'_, '_>, request| {
                    queue_dialogue(scene, edit, text, request)
                }),
                sim_world,
            )
            .expect("live dialogue");
        }

        fn in_cinematic(&mut self, sim_world: &crate::World) -> bool {
            self.scene.cinematic(sim_world)
        }

        fn start_cinematic(&mut self, sim_world: &mut crate::World) {
            cinematic::start_cinematic(&mut self.scene.round(sim_world), sim_world);
        }

        fn end_after_dialogue(&mut self, sim_world: &mut crate::World) {
            let effect = self.ctx.effect();
            cinematic::end_after_dialogue(&mut self.scene.round(sim_world), effect, sim_world);
        }

        fn camera_reset(&mut self, sim_world: &mut crate::World) {
            MediaRequest::scenario_camera(ScenarioCamera::ResetPath).submit(self.scene.owner(), sim_world);
        }

        fn camera_path(
            &mut self,
            zoom: Option<f32>,
            keys: Vec<(crate::ids::SavedUnitId, i32)>,
            sim_world: &mut crate::World,
        ) {
            let keys = if self.ctx.run_mut().is_some() { keys } else { Vec::new() };
            MediaRequest::scenario_camera(ScenarioCamera::Path { zoom, keys }).submit(self.scene.owner(), sim_world);
        }

        fn camera_mode(&mut self, sim_world: &mut crate::World) {
            MediaRequest::scenario_camera(ScenarioCamera::CinematicMode).submit(self.scene.owner(), sim_world);
        }

        fn camera_move(
            &mut self,
            end: Option<u32>,
            start: Option<u32>,
            tracking: [bool; 2],
            duration: i32,
            level: f32,
            sim_world: &mut crate::World,
        ) {
            let Some(state) = self.ctx.run_state_mut() else { return };
            let points = [state.mEnd, state.mStart];
            self.scene.edit(|edit| edit.camera_move([end, start], points, tracking, duration, level), sim_world);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn change_text_selects_sections_and_preserves_the_leading_newline() {
        let mut strings = EESMMediaStrings::new();
        strings.mHints.assign_bytes(b"old");
        edit_section(&mut strings, 0, Some(b"hint"));
        edit_section(&mut strings, 1, Some(b"order"));
        edit_section(&mut strings, 2, Some(b"history"));
        edit_section(&mut strings, 3, Some(b"ignored"));
        assert_eq!(strings.mHints.bytes_vec(), b"old\nhint");
        assert_eq!(strings.mInstructions.bytes_vec(), b"\norder");
        assert_eq!(strings.mHistory.bytes_vec(), b"\nhistory");
        assert!(strings.mAftermath.bytes_vec().is_empty());
        edit_section(&mut strings, 2, None);
        assert!(strings.mHistory.bytes_vec().is_empty());
        strings.destroy();
    }

    #[test]
    fn camera_keys_preserve_transform_and_reciprocal_duration() {
        let mut turn = GeTransformation::IDENTITY;
        turn.set_orientation(ee_base::math::transform::RotationOrder::Ypr, 0.5, 0., 0.);
        let offset = Ge3DPoint { x: 1., y: 2., z: 3. };
        let focus = Ge3DPoint { x: 4., y: 5., z: 6. };
        let outer = camera_key(offset, focus, turn, 4);
        let inner = camera_key(focus, offset, GeTransformation::IDENTITY, 0);
        assert_eq!((inner.changed, inner.rate.to_bits()), (true, 0));
        assert_eq!((outer.changed, outer.rate), (false, 0.25));
        assert_eq!((outer.offset, outer.focus), (offset, focus));
        assert_eq!(outer.offset_turn, turn);
        assert_eq!(outer.view_turn, GeTransformation::IDENTITY);
        assert_eq!(camera_key(offset, focus, turn, -2).rate, -0.5);
    }

    #[test]
    fn dialogue_resolves_the_first_evaluated_unit_in_the_player_bucket() {
        let sim_world = &mut crate::World::new();
        let f = crate::world::view_tests::fixture(sim_world);
        let view = crate::world::WorldView::fixture(&f.world);
        crate::scenario::world_views::write_world(|w| {
            let object = w.scenario_mut().new_element(crate::scenario::lists::ScenarioElementKind::Objects);
            let id = w.units().get(f.soldier_id).unwrap().rts.mUnitID;
            let first = f.soldier_addr;
            w.player_by_handle_mut(crate::ids::PlayerHandle::from_raw(f.player_addr)).unwrap().buckets
                [id as usize & 0x7f] = crate::units::player_objects::EeRtsUnitBucket {
                first: crate::ids::UnitHandle::from_raw(first),
                count: 1,
            };
            assert_eq!(speaker(w, object, Some(view), false), None);
            w.scenario_mut().element_mut(object).unwrap().as_object_mut().unwrap().mUnits.items.push(id);
            let effect = w.scenario_mut().new_element(crate::scenario::lists::ScenarioElementKind::Effects);
            let mut message = EESMDialogMessage::new();
            assert!(DialogueMedia::read(w, Some(view), false, effect, object).apply(&mut message, -2).is_empty());
            let fields = &message.mFields;
            assert_eq!((fields.mUnitType, fields.mUnitID, fields.mScrollSpeed), (0x2e7, id, -2));
            w.scenario_mut().remove_element(effect);
            w.scenario_mut().remove_element(object);
        });
    }

    #[test]
    fn chat_duration_is_live_and_does_not_require_a_speaker_object() {
        use crate::world::outputs::Output;
        let local = crate::scenario::world_views::TestOwner::new();
        let scene = local.scene();
        let id = scene
            .owner()
            .update(|world| world.scenario_mut().new_element(crate::scenario::lists::ScenarioElementKind::Effects));
        for duration in [4, u32::MAX] {
            scene.owner().update(|world| {
                world.scenario_mut().element_mut(id).unwrap().as_effect_mut().unwrap().mFields.mDuration = duration
            });
            scene.owner().update(|sim_world| scene.edit(|edit| edit.chat_log(id, b"line"), sim_world));
            assert_eq!(
                scene.owner().update(|world| world.take_outputs()).unwrap(),
                [Output::ScenarioChatLog { text: b"line".to_vec(), duration_ms: duration.wrapping_mul(1000) }]
            );
        }
    }

    #[test]
    fn sound_files_are_ordered_owned_requests_without_a_device() {
        use crate::world::{
            game_hooks::TestOwner,
            outputs::{MediaRequest, Output},
        };
        let owner = TestOwner::default();
        let mut name = b"voice.wav".to_vec();
        (&owner as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| MediaRequest::scenario_sound_file(b"campaign\\", &name).submit(&owner, sim_world));
        name.clear();
        (&owner as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| MediaRequest::scenario_sound_file(b"", b"chime").submit(&owner, sim_world));
        assert_eq!(
            owner.0.lock().unwrap().take_outputs().unwrap(),
            [
                Output::ScenarioSoundFile(b"Sounds\\campaign\\voice.wav".to_vec()),
                Output::ScenarioSoundFile(b"Sounds\\chime".to_vec()),
            ]
        );
    }

    #[test]
    fn nested_dialogue_queues_before_its_caller_and_preserves_speaker_defaults() {
        use crate::scenario::lists::ScenarioElementKind::*;
        let local = crate::scenario::world_views::TestOwner::new();
        let owner = local.scene().owner();
        let (manager, effect, object) = owner.update(|world| {
            let store = world.scenario_mut();
            let manager = store.new_manager();
            crate::scenario::lists::reset(store, manager, Some(manager));
            let lists = &store.manager(manager).unwrap().lists;
            let object = lists.list(Objects)[0];
            let effect = lists.list(Effects)[0];
            let fields = &mut store.element_mut(effect).unwrap().as_effect_mut().unwrap().mFields;
            fields.mObject = 0;
            fields.mDuration = 4;
            fields.mIntValue1 = -2;
            (manager, effect, object)
        });
        let prepare = |cinematic| {
            owner.inspect(|w| {
                let lists = ScenarioLists::new(w.scenario(), Some(manager));
                Dialogue::prepare(lists, effect, cinematic, Some(13))
            })
        };
        let mut scene = local.scene();
        scene.offline = Some(crate::scenario::trigger_members::OfflineTrigger {
            manager,
            difficulty: 0,
            time_of_day: 0.,
            cinematic: true,
        });
        scene.inputs.sound_prefix = b"een1ve1s_";
        let outer = dialogue_text(b"outer");
        let request = {
            let (start, request) = prepare(true);
            assert_eq!(start.id, object);
            assert_eq!(start.before.unwrap().mSeed, 13);
            owner.update(|world| {
                let e = world.scenario_mut().element_mut(effect).unwrap().as_effect_mut().unwrap();
                e.mFields.mDuration = u32::MAX;
                e.mFields.mIntValue1 = 7;
                e.mFileName.assign_bytes(b"talk.wav");
            });
            let inner = prepare(false).1;
            scene.owner().update(|sim_world| {
                scene.edit(|edit| queue_dialogue(scene, edit, dialogue_text(b"inner"), inner), sim_world)
            });
            request
        };
        scene.owner().update(|sim_world| scene.edit(|edit| queue_dialogue(scene, edit, outer, request), sim_world));
        owner.inspect(|world| {
            let m = world.scenario().manager(manager).expect("live manager");
            let [first, second] = &m.messages.items[..] else { panic!("two queued messages") };
            assert_eq!(first.mText.bytes_vec(), b"inner");
            assert_eq!(first.mFields.mDuration, u32::MAX.wrapping_mul(1000));
            assert!(!first.mFields.mIsCinematic);
            assert_eq!((first.mFields.mUnitType, first.mFields.mScrollSpeed), (0, -1));
            assert_eq!(second.mText.bytes_vec(), b"outer");
            assert_eq!(first.mSound.bytes_vec(), b"een1ve1s_talk.wav");
            assert_eq!(second.mSound.bytes_vec(), b"een1ve1s_talk.wav");
            assert_eq!(second.mFields.mDuration, 4000);
            assert!(second.mFields.mIsCinematic);
            assert_eq!((second.mFields.mUnitType, second.mFields.mUnitID, second.mFields.mScrollSpeed), (0, 0, -1));
        });
        owner.update(|world| world.scenario_mut().remove_manager(manager));
    }
}
