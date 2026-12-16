//! Live scenario text transport. Each import owns its line and error buffers.

use super::text::*;
use super::{fields::EeScenarioEffectFields, lists::ScenarioElementKind, world_views};
use crate::ids::{ScenarioElementId, ScenarioManagerId};
use crate::wide_text::WideText;
use ee_base::fs::spec::EeFsSpec;

#[derive(Debug, PartialEq, Eq)]
pub enum ErrorArgs<'a> {
    Id(i32, &'a [u8]),
    Name(&'a [u8], &'a [u8]),
}

pub trait FormatError {
    fn format(resource: u16, args: ErrorArgs<'_>) -> Vec<u8>;
}

pub(super) struct Document<'a> {
    world: &'a mut crate::World,
    view: Option<crate::world::WorldView<'a>>,
    manager: ScenarioManagerId,
    file: &'a mut EeFsSpec,
    eof: bool,
}

/// File access is synchronous. Only localization can call back into the
/// session. Publish each localized message before checking the next line.
pub(super) fn transfer<F: FormatError>(
    scene: world_views::ScenarioContext<'_>,
    manager: ScenarioManagerId,
    file: &mut EeFsSpec,
    export_file: bool,
    kind: u32,
    validate: bool,
) -> i32 {
    let mut import = Import::default();
    let mut pending: Option<Vec<u8>> = None;
    loop {
        let result = scene.edit(|mut edit| {
            let mut doc = edit.document(manager, file, pending.take());
            if export_file {
                Ok(export(&mut doc))
            } else {
                import.resume(&mut doc, kind, validate)
            }
        });
        match result {
            Ok(status) => return status,
            Err(error) => {
                pending = Some(error_message::<F>(error.kind, error.id, &error.line, &error.name));
            }
        }
    }
}

fn before_nul(bytes: &[u8]) -> &[u8] {
    bytes.split(|&b| b == 0).next().unwrap_or_default()
}

fn error_message<F: FormatError>(kind: u32, id: i32, line: &[u8], name: &[u8]) -> Vec<u8> {
    let line = before_nul(line);
    let args = if matches!(
        kind,
        EE_SCENARIO_TEXT_ERROR_EFFECT_ID | EE_SCENARIO_TEXT_ERROR_CONDITION_ID | EE_SCENARIO_TEXT_ERROR_PLAYER
    ) {
        ErrorArgs::Id(id, line)
    } else {
        ErrorArgs::Name(line, before_nul(name))
    };
    let mut message = F::format(ERROR_FORMATS[kind as usize] as u16, args);
    message.truncate(2047);
    message
}

impl<'a> Document<'a> {
    pub(super) fn resume(
        world: &'a mut crate::World,
        view: Option<crate::world::WorldView<'a>>,
        manager: ScenarioManagerId,
        file: &'a mut EeFsSpec,
        message: Option<Vec<u8>>,
    ) -> Self {
        if let Some(message) = message {
            if let Some(mgr) = world.scenario_mut().manager_mut(manager) {
                mgr.data.mImportErrors.push(&message);
            }
        }
        Self { world, view, manager, file, eof: false }
    }

    fn element_text(&mut self, slot: TextSlot, id: ScenarioElementId) -> Option<&mut WideText> {
        let elem = self.world.scenario_mut().element_mut(id)?;
        Some(match slot {
            TextSlot::Chat => &mut elem.as_condition_mut()?.mChatText,
            TextSlot::Description => &mut elem.as_effect_mut()?.mDescription,
            TextSlot::Message => &mut elem.as_effect_mut()?.mMessage,
            TextSlot::NewName => &mut elem.as_effect_mut()?.mNewName,
        })
    }
    fn player_handle(&self, index: u32) -> Option<u64> {
        Some(self.view?.player(index as usize)?.handle())
    }
}

impl Text for Document<'_> {
    type Key = ScenarioElementId;
    fn elements(&self, list: ScenarioElementKind) -> &[ScenarioElementId] {
        self.world.scenario().manager(self.manager).map_or(&[], |mgr| mgr.lists.list(list).as_slice())
    }
    fn id(&self, key: ScenarioElementId) -> u32 {
        self.world.scenario().element(key).map_or(0, |e| e.id())
    }
    fn name(&self, key: ScenarioElementId) -> Vec<u8> {
        self.world.scenario().element(key).map_or_else(Vec::new, |e| e.name().bytes_vec())
    }
    fn set_name(&mut self, key: ScenarioElementId, name: &[u8]) {
        if let Some(e) = self.world.scenario_mut().element_mut(key) {
            e.name_mut().assign_bytes(before_nul(name));
        }
    }
    fn effect(&self, key: ScenarioElementId) -> Option<&EeScenarioEffectFields> {
        Some(&self.world.scenario().element(key)?.as_effect()?.mFields)
    }
    fn condition_type(&self, key: ScenarioElementId) -> Option<u32> {
        Some(self.world.scenario().element(key)?.as_condition()?.mFields.mType)
    }
    fn text(&mut self, slot: TextSlot, element: ScenarioElementId) -> Vec<u8> {
        self.element_text(slot, element).map_or_else(Vec::new, |s| s.bytes_vec())
    }
    fn set_text(&mut self, slot: TextSlot, element: ScenarioElementId, text: &[u8]) {
        if let Some(field) = self.element_text(slot, element) {
            field.assign_bytes(before_nul(text));
        }
    }
    fn players(&self) -> u32 {
        self.view.map_or(0, |v| v.num_players() as u32)
    }
    fn player_name(&mut self, player: u32) -> Option<Vec<u8>> {
        let handle = self.player_handle(player)?;
        Some(
            crate::units::player::with_player_in(self.world, handle, |pl| pl.names.mName.bytes_vec())
                .unwrap_or_default(),
        )
    }
    fn set_player_name(&mut self, player: u32, name: &[u8]) {
        if let Some(handle) = self.player_handle(player) {
            crate::units::player::with_player_mut_in(self.world, handle, |pl| {
                pl.names.mName.assign_bytes(before_nul(name))
            });
        }
    }
    fn write(&mut self, text: &[u8]) -> bool {
        let bytes = before_nul(text);
        self.file.write_stream(bytes) == bytes.len()
    }
    fn eof(&mut self) -> bool {
        self.eof
    }
    fn read_line(&mut self) -> Option<Vec<u8>> {
        // Match fgets(512), including the final unterminated line setting EOF
        // during the successful read. Embedded NULs truncate only the returned text.
        let mut line = Vec::new();
        let mut byte = [0u8; 1];
        while line.len() < 511 {
            if self.file.read_stream_chunk(&mut byte) == 0 {
                self.eof = true;
                break;
            }
            line.push(byte[0]);
            if byte[0] == b'\n' {
                break;
            }
        }
        if line.is_empty() {
            return None;
        }
        line.truncate(before_nul(&line).len());
        Some(line)
    }
    fn clear_errors(&mut self) {
        if let Some(mgr) = self.world.scenario_mut().manager_mut(self.manager) {
            mgr.data.mImportErrors.clear();
        }
    }
    fn media(&mut self, slot: u32) -> Vec<u8> {
        self.world
            .scenario_mut()
            .manager_mut(self.manager)
            .map(|mgr| mgr.media_strings.section(slot as usize).bytes_vec())
            .unwrap_or_default()
    }
    fn set_media(&mut self, slot: u32, text: &[u8]) {
        if let Some(mgr) = self.world.scenario_mut().manager_mut(self.manager) {
            mgr.media_strings.section(slot as usize).assign_bytes(before_nul(text));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Format;
    impl FormatError for Format {
        fn format(resource: u16, args: ErrorArgs<'_>) -> Vec<u8> {
            match resource {
                10056 => {
                    assert_eq!(args, ErrorArgs::Id(9, b"line"));
                    b"invalid player".to_vec()
                }
                10030 => {
                    assert_eq!(args, ErrorArgs::Name(b"line", b"name"));
                    vec![b'!'; 2048]
                }
                _ => panic!("unexpected resource {resource}"),
            }
        }
    }
    fn temporary_file(label: &str) -> (ee_base::fs::spec::TempSpec, std::path::PathBuf) {
        use ee_base::fs::spec::TempSpec;
        let dir = std::env::temp_dir();
        let filename = format!("scenario-text-{label}-{}.txt", std::process::id());
        let native = format!("{}{}", dir.display(), std::path::MAIN_SEPARATOR);
        let game = if cfg!(windows) { native } else { format!("C:{}", native.replace('/', "\\")) };
        let mut file = TempSpec::new();
        file.0.volume.assign_bytes(&game.as_bytes()[..2]);
        file.0.directory.assign_bytes(&game.as_bytes()[2..]);
        file.0.file.assign_bytes(filename.as_bytes());
        (file, dir.join(filename))
    }

    #[test]
    fn the_text_stream_keeps_fgets_boundaries_and_embedded_nul_rules() {
        use ee_base::fs::status;
        let mut sim = crate::World::new();
        let (mut file, path) = temporary_file("lines");
        let manager = sim.scenario_mut().new_manager();
        assert_eq!(file.0.fopen(c"wb"), status::OK);
        let mut doc = Document { world: &mut sim, view: None, file: &mut file.0, manager, eof: false };
        assert!(doc.write(&[b'x'; 511]));
        assert!(doc.write(b"end\n\0ignored"));
        let extra = b"part\0tail\nlast";
        assert_eq!(doc.file.write_stream(extra), extra.len());
        assert_eq!(doc.file.close(), status::OK);
        assert_eq!(doc.file.fopen(c"rb"), status::OK);
        assert_eq!(doc.read_line().unwrap(), vec![b'x'; 511]);
        assert_eq!(doc.read_line().unwrap(), b"end\n");
        assert_eq!(doc.read_line().unwrap(), b"part");
        assert!(!doc.eof());
        assert_eq!(doc.read_line().unwrap(), b"last");
        assert!(doc.eof());
        assert_eq!(doc.file.close(), status::OK);
        sim.scenario_mut().remove_manager(manager);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn import_releases_the_manager_for_localization_and_resumes_with_live_records() {
        use ee_base::fs::status;
        use world_views::write_world;
        struct Reentrant;
        impl FormatError for Reentrant {
            fn format(resource: u16, args: ErrorArgs<'_>) -> Vec<u8> {
                assert_eq!(resource, 10027);
                let ErrorArgs::Name(token, _) = args else { panic!("expected token") };
                let (which, raw) = std::str::from_utf8(token).unwrap().split_once('-').unwrap();
                let id = ScenarioManagerId::from_raw(raw.parse().unwrap()).unwrap();
                write_world(|world| {
                    let store = world.scenario_mut();
                    let mgr = store.manager(id).unwrap();
                    let errors = mgr.data.mImportErrors.as_slice();
                    if which == "first" {
                        assert!(errors.is_empty());
                        let effect = mgr.lists.list(ScenarioElementKind::Effects)[0];
                        store.element_mut(effect).unwrap().name_mut().assign_bytes(b"renamed");
                    } else {
                        assert_eq!(which, "last");
                        assert_eq!(errors.len(), 1);
                        assert_eq!(errors[0].bytes(), b"first");
                    }
                });
                which.as_bytes().to_vec()
            }
        }
        let id = write_world(|world| {
            let store = world.scenario_mut();
            let id = store.new_manager();
            let effect = store.new_element(ScenarioElementKind::Effects);
            let e = store.element_mut(effect).unwrap().as_effect_mut().unwrap();
            e.mFields.mID = 5;
            e.mFields.mType = 4;
            e.mFields.mMediaAction = 2;
            e.mMessage.assign_bytes(b"original");
            let mgr = store.manager_mut(id).unwrap();
            mgr.lists.list_mut(ScenarioElementKind::Effects).push(effect);
            mgr.data.mImportErrors.push(b"old error");
            id
        });
        let scene = world_views::fixture_scene(None);
        let (mut file, path) = temporary_file("validation");
        let raw = id.to_raw();
        let data = format!("{{first-{raw}}}\n{{5_Effect:renamed}}\nnew text\n{{last-{raw}}}\n");
        assert_eq!(file.0.fopen(c"wb"), status::OK);
        assert_eq!(file.0.write_stream(data.as_bytes()), data.len());
        assert_eq!(file.0.close(), status::OK);
        assert_eq!(file.0.fopen(c"rb"), status::OK);
        assert_eq!(transfer::<Reentrant>(scene, id, &mut file.0, false, 1, true), 9);
        assert_eq!(file.0.close(), status::OK);
        std::fs::remove_file(path).unwrap();
        write_world(|world| {
            let store = world.scenario_mut();
            let mgr = store.manager(id).unwrap();
            let errors = mgr.data.mImportErrors.as_slice();
            assert_eq!(errors.len(), 2);
            assert_eq!(errors[1].bytes(), b"last");
            let effect = mgr.lists.list(ScenarioElementKind::Effects)[0];
            let e = store.element(effect).unwrap().as_effect().unwrap();
            assert_eq!(e.mName.bytes(), b"renamed");
            assert_eq!(e.mMessage.bytes(), b"original");
            store.remove_manager(id);
        });
    }

    #[test]
    fn text_transfer_uses_its_own_published_player_slots() {
        let mut sim = crate::World::new();
        let mut file = ee_base::fs::spec::TempSpec::new();
        let manager = sim.scenario_mut().new_manager();
        let mut world = crate::world::view_tests::FakeWorld::default();
        world.rts.mNumPlayers = 4;
        let mut doc = Document {
            world: &mut sim,
            view: Some(crate::world::WorldView::fixture(&world)),
            file: &mut file.0,
            manager,
            eof: false,
        };
        assert_eq!(doc.players(), 4);
        doc.set_player_name(1, b"missing");
        assert_eq!(doc.player_name(1), None);
        doc.view = None;
        assert_eq!(doc.players(), 0);
        sim.scenario_mut().remove_manager(manager);
    }

    #[test]
    fn import_errors_keep_the_localized_arguments_and_buffer_limit() {
        assert_eq!(error_message::<Format>(EE_SCENARIO_TEXT_ERROR_PLAYER, 9, b"line\0tail", b""), b"invalid player");
        assert_eq!(
            error_message::<Format>(EE_SCENARIO_TEXT_ERROR_EFFECT_NAME, 0, b"line", b"name\0suffix"),
            vec![b'!'; 2047]
        );
    }
}
