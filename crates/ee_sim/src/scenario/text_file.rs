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

/// State retained across localization. Neither the world nor its records
/// are borrowed while the editor formats a validation error.
pub struct Transfer<'a> {
    view: Option<crate::world::WorldView<'a>>,
    manager: ScenarioManagerId,
    file: &'a mut EeFsSpec,
    action: Action,
    import: Import,
}

pub enum Action {
    Export,
    Import { kind: u32, validate: bool },
}

struct Document<'a> {
    world: &'a mut crate::World,
    view: Option<crate::world::WorldView<'a>>,
    manager: ScenarioManagerId,
    file: &'a mut EeFsSpec,
    eof: bool,
}

impl<'a> Transfer<'a> {
    pub fn new(
        view: Option<crate::world::WorldView<'a>>,
        manager: Option<ScenarioManagerId>,
        file: &'a mut EeFsSpec,
        action: Action,
    ) -> Self {
        let manager = manager.or_else(|| world_views::published_manager(view)).expect("live text manager");
        Self { view, manager, file, action, import: Import::default() }
    }

    /// Run to completion or the next localization request. Publish the last
    /// localized message before looking up the next line in the live scenario.
    pub fn resume(&mut self, world: &mut crate::World, message: Option<Vec<u8>>) -> Result<i32, ValidationError> {
        let mut doc = Document::resume(world, self.view, self.manager, self.file, message);
        match self.action {
            Action::Export => Ok(export(&mut doc)),
            Action::Import { kind, validate } => self.import.resume(&mut doc, kind, validate),
        }
    }
}

fn before_nul(bytes: &[u8]) -> &[u8] {
    bytes.split(|&b| b == 0).next().unwrap_or_default()
}

impl ValidationError {
    pub fn details(&self) -> (u16, ErrorArgs<'_>) {
        let line = before_nul(&self.line);
        let args = if matches!(
            self.kind,
            EE_SCENARIO_TEXT_ERROR_EFFECT_ID | EE_SCENARIO_TEXT_ERROR_CONDITION_ID | EE_SCENARIO_TEXT_ERROR_PLAYER
        ) {
            ErrorArgs::Id(self.id, line)
        } else {
            ErrorArgs::Name(line, before_nul(&self.name))
        };
        (ERROR_FORMATS[self.kind as usize] as u16, args)
    }
}

impl<'a> Document<'a> {
    fn resume(
        world: &'a mut crate::World,
        view: Option<crate::world::WorldView<'a>>,
        manager: ScenarioManagerId,
        file: &'a mut EeFsSpec,
        message: Option<Vec<u8>>,
    ) -> Self {
        if let Some(mut message) = message {
            message.truncate(2047);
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
        let mut world = crate::World::new();
        let id = {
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
        };
        let (mut file, path) = temporary_file("validation");
        let data = "{first}\n{5_Effect:renamed}\nnew text\n{last}\n";
        assert_eq!(file.0.fopen(c"wb"), status::OK);
        assert_eq!(file.0.write_stream(data.as_bytes()), data.len());
        assert_eq!(file.0.close(), status::OK);
        assert_eq!(file.0.fopen(c"rb"), status::OK);
        let mut transfer = Transfer::new(None, Some(id), &mut file.0, Action::Import { kind: 1, validate: true });
        let first = transfer.resume(&mut world, None).unwrap_err();
        assert_eq!(first.details(), (10027, ErrorArgs::Name(b"first", b"")));
        let store = world.scenario_mut();
        let mgr = store.manager(id).unwrap();
        assert!(mgr.data.mImportErrors.as_slice().is_empty());
        let effect = mgr.lists.list(ScenarioElementKind::Effects)[0];
        store.element_mut(effect).unwrap().name_mut().assign_bytes(b"renamed");
        let last = transfer.resume(&mut world, Some(b"first".to_vec())).unwrap_err();
        assert_eq!(last.details(), (10027, ErrorArgs::Name(b"last", b"")));
        let errors = world.scenario().manager(id).unwrap().data.mImportErrors.as_slice();
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].bytes(), b"first");
        assert_eq!(transfer.resume(&mut world, Some(vec![b'!'; 2048])).unwrap(), 9);
        assert_eq!(file.0.close(), status::OK);
        std::fs::remove_file(path).unwrap();
        {
            let store = world.scenario_mut();
            let mgr = store.manager(id).unwrap();
            let errors = mgr.data.mImportErrors.as_slice();
            assert_eq!(errors.len(), 2);
            assert_eq!(errors[1].bytes(), vec![b'!'; 2047]);
            let effect = mgr.lists.list(ScenarioElementKind::Effects)[0];
            let e = store.element(effect).unwrap().as_effect().unwrap();
            assert_eq!(e.mName.bytes(), b"renamed");
            assert_eq!(e.mMessage.bytes(), b"original");
            store.remove_manager(id);
        }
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
    fn import_errors_keep_the_localized_arguments() {
        let error = ValidationError {
            kind: EE_SCENARIO_TEXT_ERROR_PLAYER,
            id: 9,
            line: b"line\0tail".to_vec(),
            name: b"name\0suffix".to_vec(),
        };
        assert_eq!(error.details(), (10056, ErrorArgs::Id(9, b"line")));
        let error = ValidationError { kind: EE_SCENARIO_TEXT_ERROR_EFFECT_NAME, ..error };
        assert_eq!(error.details(), (10030, ErrorArgs::Name(b"line", b"name")));
    }
}
