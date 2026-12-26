//! The save's other chunks (game core lane, round 9): the players' (was EEPPlayerHelper.cpp, 0x14b22d..0x14b7a5: the
//! slot count, the local player, each player with its type and, for a computer player, its engine, AI id, the next
//! engine's state and the per-unit Lua state), the header's (EEPSaveGameHeader.cpp, 0x14b7a5..0x14bd64), the
//! multiplayer state's (EEPMultiplayerHelper.cpp: the physics and the network's tick counters), the calamities'
//! (EEPCalamityHelper.cpp: the active calamities and the contagions) and the checksum's (EEPChecksum.cpp).

use ee_sim::save_versions::{SaveFeature, SaveVersion};
use std::ffi::CStr;

use crate::cp_engine::EECPEngineKind;
use ee_base::error::checksum::ErrorChecksum;
use ee_base::fs::{self, Error, FsFile as _, FsWrite as _, GameFile};
use ee_base::ustring::{load_wide_text, save_wide_text, ByteText};
use ee_sim::app::options::GameOptions;
use ee_sim::ids::{CalamityHelperHandle, CastHandle, PlayerHandle, PlayerId};
use ee_sim::scenario::elements::EESMMediaStrings;
use ee_sim::tech::calamity_helper::CalamityHelper;
use ee_sim::tech::calamity_record::RepairedCasts;
use ee_sim::units::player_units;

use crate::physics;

/// Local seat and load progress for a player roster.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EePPlayerHelperFields {
    pub local_player_index: u32,
    pub max_players: u32,
    pub is_for_loading: bool,
    pub loaded: bool,
}

/// The bytes a saved script state may hold (64 MB).
const PP_STATE_LIMIT: u32 = 64 << 20;
/// port: a computer's own difficulty in a save when it has none (the game's)
const PP_NO_DIFFICULTY: u8 = 0xff;

/// The players of a save (the world's, with its session) or of a load.
pub(crate) struct PlayerChunk {
    pub(super) players: Vec<PlayerHandle>,
    pub(super) fields: EePPlayerHelperFields,
    source: Option<&'static crate::sim_world::WorldCell>,
}

/// `ESVERIFY_AT` of the save and load bodies (the file was EESaveLoad.cpp's cases).
fn verify(ok: bool, line: u32, expression: &CStr) {
    if !ok {
        ee_base::error::verify_bytes(b"C:\\EEX\\Empire Earth\\Persistent\\EESaveLoad.cpp", line, expression.to_bytes());
    }
}

impl PlayerChunk {
    /// No player yet: three slots, local player 0.
    pub(super) fn for_loading() -> Self {
        let fields =
            EePPlayerHelperFields { local_player_index: 0, max_players: 3, is_for_loading: true, loaded: false };
        Self { players: Vec::new(), fields, source: None }
    }

    /// `EEPPlayerHelper(EEWorld&)`: for saving, the world's existing players, slot count and current player.
    pub(super) fn of_world(owner: &'static crate::sim_world::WorldCell, sim_world: &ee_sim::World) -> Self {
        let players = (0..17).filter_map(|i| crate::gamecpp::records::player_in(sim_world, i)).collect();
        let fields = EePPlayerHelperFields {
            local_player_index: sim_world.world_record.current_player as u32,
            max_players: sim_world.world_record.max_players as u32,
            is_for_loading: false,
            loaded: false,
        };
        Self { players, fields, source: Some(owner) }
    }

    /// `EEPPlayerHelper::GetLocalPlayerIndex`: the loaded local player index; none unless the chunk was loaded.
    pub(super) fn local_index(&self) -> Option<i32> {
        (self.fields.is_for_loading && self.fields.loaded).then_some(self.fields.local_player_index as i32)
    }
}

/// A length-prefixed byte block (a uint32 length, then the bytes; `limit` the most it may hold, `zero_fails` when 0 is
/// an error).
fn read_block(file: &mut GameFile, limit: u32, zero_fails: bool, fill: u8) -> fs::Result<Vec<u8>> {
    let len = file.read_u32()?;
    if len > limit || (zero_fails && len == 0) {
        return Err(Error::Failed);
    }
    let mut bytes = vec![fill; len as usize];
    if len != 0 && file.read_text(&mut bytes)? != bytes.len() {
        return Err(Error::Failed);
    }
    Ok(bytes)
}

/// `EEPPlayerHelper::Load`: the slot count, the local player index and each player (human or computer), then each
/// player's ally list filled with the allies that share line of sight; the first read error.
pub(super) fn load_players(
    destination: super::persistent::LoadDestination<'_>,
    chunk: &mut PlayerChunk,
    version: SaveVersion,
    file: &mut GameFile,
    sim_world: &mut ee_sim::World,
) -> fs::Result<()> {
    let count = match chunk.load_counts(file, sim_world.staged_game.fields.in_scenario_editor) {
        Ok(count) if count != 0 => count,
        nobody => {
            chunk.publish(None, true, sim_world)?;
            return nobody.map(drop);
        }
    };
    for index in 0..count {
        // (`load_counts` takes no more players than there are seats)
        let place = PlayerId::from_index(index as usize).ok_or(Error::Failed)?;
        let loaded = load_player(destination, place, file, version, sim_world);
        chunk.publish(Some(loaded), index + 1 == count, sim_world)?;
    }
    let fit = player_units::loaded_numbers_fit(sim_world, &chunk.players)
        && player_units::loaded_places_fit(sim_world, &chunk.players);
    fit.then_some(()).ok_or(Error::Failed)
}

struct StagedPlayer {
    player: PlayerHandle,
    script: Option<(ee_sim::ai::CpHandle, Vec<u8>)>,
}

impl PlayerChunk {
    /// The number of players in the file, the slot count and the local player's index; 0 players for a save's chunk.
    /// An error: no player, more than a world has, or a local player who gets no slot. A game takes a player for each
    /// of its slots from the file, the scenario editor all of them whatever the slots.
    fn load_counts(&mut self, file: &mut GameFile, in_editor: bool) -> fs::Result<u32> {
        if !self.fields.is_for_loading {
            return Ok(0);
        }
        let count = file.read_u32()?;
        let slots = file.read_u32()?;
        let local = file.read_u32()?;
        (self.fields.max_players, self.fields.local_player_index) = (slots, local);
        let (most, seated) = if in_editor { (PlayerId::MAX_SLOTS as u32, count) } else { (count, slots) };
        let fits = count as usize <= PlayerId::MAX_SLOTS && slots <= most && local < seated;
        fits.then_some(count).ok_or(Error::Failed)
    }

    /// File and AI callbacks finish before borrowing the destination. Only
    /// successful seats enter the roster. Even a failed read restores sight
    /// for the prefix already present, in archive order.
    fn publish(
        &mut self,
        loaded: Option<fs::Result<StagedPlayer>>,
        last: bool,
        sim_world: &mut ee_sim::World,
    ) -> fs::Result<()> {
        let mut status = Ok(());
        let mut script = None;
        if let Some(read) = loaded {
            match read {
                Ok(StagedPlayer { player, script: Some(data) }) => script = Some((player, data)),
                Ok(staged) => self.players.push(staged.player),
                Err(error) => status = Err(error),
            }
            if script.is_none() {
                self.fields.loaded = true;
            }
        }
        if script.is_some() || ((last || status.is_err()) && self.players.len() > 1) {
            ({
                let world = &mut *sim_world;
                if let Some((player, (computer, bytes))) = script {
                    if ee_sim::ai::units_bind::checkpoint::restore_player(world, computer, &bytes) {
                        self.players.push(player);
                    } else {
                        status = Err(Error::Failed);
                    }
                    self.fields.loaded = true;
                }
                if last || status.is_err() {
                    ee_sim::units::player_diplomacy::restore_shared_sight(world, &self.players);
                }
            });
        }
        status
    }
}

/// One player of Load: its type, the player made and loaded, a computer player's engine and AI (0.251, 0.253), the
/// next engine's state (0.252) and the per-unit Lua state (0.280). A player whose number is not its place in the file is
/// an error.
fn load_player(
    destination: super::persistent::LoadDestination<'_>,
    place: PlayerId,
    file: &mut GameFile,
    version: SaveVersion,
    sim_world: &mut ee_sim::World,
) -> fs::Result<StagedPlayer> {
    let owner = destination.owner;
    let kind = file.read_i32()?;
    // an unknown player type (a corrupt save) makes no player: the load fails
    let player = match kind {
        0 => super::player_alloc::new(owner, super::player_alloc::NewKind::Human, None, sim_world),
        1 => super::player_alloc::new(owner, super::player_alloc::NewKind::Computer, None, sim_world),
        _ => return Err(Error::Failed),
    };
    let archive = ee_sim::units::player_save::SaveFile { file, version, source: destination.source };
    Error::check(super::player_archive::load_player(owner, player, archive, sim_world))?;
    if super::records::player_id(player, sim_world) != place {
        return Err(Error::Failed);
    }
    if kind != 1 {
        return Ok(StagedPlayer { player, script: None });
    }
    let cp = ee_sim::ai::CpHandle::resolve(sim_world, player).ok_or(Error::Failed)?;
    // port: a computer player's engine from 0.251, from 0.253 the next engine's AI id after it; an AI the manifest
    // no longer lists fails the load; a seat saved with the deleted C++ classic plays the manifest's "classic"
    if version >= SaveVersion::minor(251) {
        let engine = file.read_u8()?;
        if engine == EECPEngineKind::kEECPEngineNext as u8 {
            let mut ai: Vec<u8> = b"boom".to_vec();
            if version >= SaveVersion::minor(253) {
                ai = read_block(file, 64, true, 0)?;
            }
            if ai != b"none" && crate::cp_engine::entry_by_id(&ai).is_none() {
                // SAFETY: the loaded player's record
                let id = super::records::player_id(player, sim_world).raw();
                crate::ai_host::engine_log(&sim_world.shared.log,&format!(
                    "the saved game's player {id} plays the AI '{}', which Data/ai/ais.json does not list: the game cannot be loaded",
                    String::from_utf8_lossy(&ai)
                ));
                return Err(Error::Failed);
            }
            ee_sim::ai::next_game::next_state_set_ai(owner, cp, &ai, sim_world);
        }
    }
    // port: from 0.252 the next engine's state and its script's memory (0 for none)
    if version >= SaveVersion::minor(252) {
        let bytes = read_block(file, PP_STATE_LIMIT, false, 0)?;
        if !bytes.is_empty() && !ee_sim::ai::next_game::next_load(owner, cp, &bytes, sim_world) {
            return Err(Error::Failed);
        }
    }
    // The optional per-unit Lua payload first appeared in 0.280.
    let script = if version.has(SaveFeature::UnitsLuaState) {
        let bytes = read_block(file, PP_STATE_LIMIT, false, b' ')?;
        (!bytes.is_empty()).then_some((cp, bytes))
    } else {
        None
    };
    // port: from 0.286 the computer's own difficulty (0xff: none, the game's; ComputerDifficulty)
    if version.has(SaveFeature::ComputerDifficulty) {
        let difficulty = file.read_u8()?;
        let own = (difficulty != PP_NO_DIFFICULTY).then_some(difficulty);
        ({
            let world = &mut *sim_world;
            if let Some(cp) = world.player_by_handle_mut(cp.player_handle()).and_then(|p| p.computer_mut()) {
                cp.objects.own_difficulty = own;
            }
        });
    }
    if version.has(SaveFeature::DefaultNames) {
        let default_name = file.read_bool()?;
        if let Some(cp) = sim_world.player_by_handle_mut(cp.player_handle()).and_then(|p| p.computer_mut()) {
            cp.objects.default_name = default_name;
        }
    }
    Ok(StagedPlayer { player, script })
}

fn write_block(file: &mut GameFile, bytes: &[u8]) -> fs::Result<()> {
    let length = u32::try_from(bytes.len()).map_err(|_| Error::Failed)?;
    file.write_u32(length)?;
    if !bytes.is_empty() && file.write_text(bytes)? != bytes.len() {
        return Err(Error::Failed);
    }
    Ok(())
}

/// `EEPPlayerHelper::Save`: the player count, slot count, local player index and each player with its type (and a
/// computer player's engine, AI id, next engine's state and per-unit Lua state); fails for a loading chunk or no
/// players.
pub(super) fn save_players(
    chunk: &PlayerChunk,
    version: SaveVersion,
    file: &mut GameFile,
    sim_world: &mut ee_sim::World,
) -> fs::Result<()> {
    let count = chunk.players.len() as u32;
    let f = &chunk.fields;
    if f.is_for_loading || count == 0 {
        return Err(Error::Failed);
    }
    let owner = chunk.source.expect("player save owner");
    file.write_u32(count)?;
    file.write_u32(f.max_players)?;
    file.write_u32(f.local_player_index)?;
    for &pl in &chunk.players {
        let kind = player_type(pl, sim_world);
        file.write_i32(kind)?;
        let source = ee_sim::save_versions::LoadSource::SavedGame;
        let archive = ee_sim::units::player_save::SaveFile { file, version, source };
        Error::check(super::player_archive::save_player(owner, pl, archive, sim_world))?;
        if kind != 1 {
            continue;
        }
        let Some(cp) = ee_sim::ai::CpHandle::resolve(sim_world, pl) else {
            return Err(Error::Failed);
        };
        // Keep the 0.251 discriminator for readers that also support classic saves.
        file.write_u8(EECPEngineKind::kEECPEngineNext as u8)?;
        // port: the next engine's AI id (Load: from 0.253)
        let mut ai = ee_sim::ai::next_game::engine_ai_in(owner, cp, sim_world);
        if ai.is_empty() {
            ai = crate::ai_host::classic_ai_id().unwrap_or_else(|| b"none".to_vec());
        }
        write_block(file, &ai)?;
        // port: the next engine's state (Load: from 0.252); a script's failure is logged, its state goes
        let mut bytes = Vec::new();
        ee_sim::ai::next_game::next_save(owner, cp, &mut bytes, sim_world);
        write_block(file, &bytes)?;
        // The per-unit state also retains the last scan from 0.292.
        let bytes = if version.has(SaveFeature::DangerLayers) {
            ee_sim::ai::units_bind::checkpoint::save_player(owner, sim_world, cp).ok_or(Error::Failed)?
        } else {
            let mut bytes = Vec::new();
            ee_sim::ai::units_bind::units_save(owner, cp, &mut bytes, sim_world);
            bytes
        };
        write_block(file, &bytes)?;
        // port: the computer's own difficulty (Load: from 0.286), and whether the game named it (from 0.305)
        let objects = sim_world.player_by_handle(cp.player_handle()).and_then(|p| p.computer()).map(|cp| &cp.objects);
        let (own, default_name) = objects.map_or((None, false), |o| (o.own_difficulty, o.default_name));
        file.write_u8(own.unwrap_or(PP_NO_DIFFICULTY))?;
        if version.has(SaveFeature::DefaultNames) {
            file.write_bool(default_name)?;
        }
    }
    Ok(())
}

/// GetPlayerType: 0 human, 1 computer, 3 both (asserts when neither).
fn player_type(pl: PlayerHandle, sim_world: &ee_sim::World) -> i32 {
    let computer = super::records::with_player(pl, |p| p.objects.computer_player, sim_world).is_some();
    let human = super::records::with_player(pl, |p| p.objects.human_player, sim_world).is_some();
    verify(computer || human, 274, c"a[0] != 0");
    if computer && human {
        return 3;
    }
    if human {
        return 0;
    }
    1
}

// ---------------------------------------------------------------------------------------------- the header

/// Saved fields are encoded individually in file order.
#[derive(Default)]
pub struct EeGameSaveHeaderFields {
    /// "Load game name"
    pub name: ByteText,
    /// "Load game description"
    pub description: ByteText,
    /// The header selects the text encoding. Each chunk has its own version.
    pub version: SaveVersion,
    pub player_names: ByteText,
    pub date: ByteText,
    pub l4e4: u32,
    /// (3)
    pub num_players: u32,
    pub checksum: u32,
    /// The ids of the units, technologies and epochs (empty before version 294).
    pub rows: std::sync::Arc<ee_data::saved_rows::Rows>,
    /// the chunks' tags in save order (was a C++ `std::vector<long>`)
    pub chunk_types: Vec<i32>,
}

/// A saved game's header with the options it holds.
pub(crate) struct Header {
    pub(crate) fields: EeGameSaveHeaderFields,
    pub(crate) media: EESMMediaStrings,
    options: GameOptions,
}

impl Header {
    pub(crate) fn new(sim_world: &ee_sim::World) -> Self {
        let options = super::options::constructed(sim_world.tech().epoch_count());
        let mut fields =
            EeGameSaveHeaderFields { version: SaveVersion::minor(1), num_players: 3, ..Default::default() };
        fields.name.assign_bytes(b"Load game name");
        fields.description.assign_bytes(b"Load game description");
        Self { fields, media: EESMMediaStrings::new(), options }
    }

    pub(crate) fn options(&self) -> &GameOptions {
        &self.options
    }

    pub(crate) fn options_mut(&mut self) -> &mut GameOptions {
        &mut self.options
    }
}

/// `EEPSaveGameHeader::Load`: the name and version part, then the body (a save older than 0.255 holds Windows-1252
/// text, converted as it loads); the first read error.
pub(crate) fn load_save_header(
    header: &mut Header,
    memory: &mut super::persistent::MemFile,
    sim_world: &ee_sim::World,
) -> fs::Result<()> {
    use ee_base::fs::TextDecoding;
    // The name and description precede the version and have always been auto-detected.
    memory.with_state(|s| s.set_text_decoding(TextDecoding::Auto));
    load_header_fields(&mut header.fields, memory.file())?;
    if !header.fields.version.has(SaveFeature::Utf8Text) {
        memory.with_state(|s| s.set_text_decoding(TextDecoding::Windows1252));
    }
    // The save version governs all chunks, including preview scans. Their
    // individual version numbers describe the payload layouts only.
    let result = load_body(header, memory.file(), sim_world);
    if result.is_err() {
        memory.with_state(|s| s.set_text_decoding(TextDecoding::Auto));
    }
    result
}

/// LoadHeader: the name, description and version; fails for saves older than 0.197.
fn load_header_fields(f: &mut EeGameSaveHeaderFields, file: &mut GameFile) -> fs::Result<()> {
    f.name.load(file)?;
    f.description.load(file)?;
    f.version.major = file.read_u32()?;
    f.version.minor = file.read_u32()?;
    if f.version < SaveVersion::minor(197) {
        return Err(Error::Failed);
    }
    Ok(())
}

/// The header's media strings read from or written to `file`; what they are after it. A failed load gives none.
fn media_io(strings: &EESMMediaStrings, file: &mut GameFile, save: bool) -> fs::Result<EESMMediaStrings> {
    let mut media = strings.clone();
    #[cfg(not(test))]
    Error::check(ee_sim::scenario::entry::media_strings_io(&mut media, file, save))?;
    #[cfg(test)]
    let _ = (&mut media, file, save);
    Ok(media)
}

/// LoadBody: the player names, date, game options, player count, chunk tags, media strings and checksum.
fn load_body(header: &mut Header, file: &mut GameFile, sim_world: &ee_sim::World) -> fs::Result<()> {
    let f = &mut header.fields;
    f.player_names.load(file)?;
    f.date.load(file)?;
    f.l4e4 = file.read_u32()?;
    super::options::load(&mut header.options, f.version, file, sim_world.tech().epoch_count())?;
    f.num_players = file.read_u32()?;
    f.chunk_types.clear();
    for _ in 0..file.read_i32()? {
        f.chunk_types.push(file.read_i32()?);
    }
    header.media = media_io(&header.media, file, false)?;
    f.checksum = file.read_u32()?;
    load_rows(f, file)
}

fn load_rows(f: &mut EeGameSaveHeaderFields, file: &mut GameFile) -> fs::Result<()> {
    f.rows = Default::default();
    if !f.version.has(SaveFeature::Rows) {
        return Ok(());
    }
    let mut text = Vec::new();
    load_wide_text(file, &mut text)?;
    let rows = std::str::from_utf8(&text).ok().and_then(ee_data::saved_rows::Rows::from_text);
    f.rows = std::sync::Arc::new(rows.ok_or(Error::Failed)?);
    Ok(())
}

/// `EEPSaveGameHeader::LoadFromFile`: a save file opened, copied into memory and its header read from there.
pub(crate) fn load_header_file(header: &mut Header, file: &mut GameFile, sim_world: &ee_sim::World) -> fs::Result<()> {
    let mut memory = super::persistent::MemFile::new(1000, 1);
    file.as_file_mut().open(ee_base::lle_enums::FileAccess::Read)?;
    memory.load(file)?;
    let _ = file.as_file_mut().close();
    let loaded = load_save_header(header, &mut memory, sim_world);
    let _ = memory.file().as_file_mut().close();
    loaded
}

/// `EEPSaveGameHeader::Save`: the name and version part, then the body; the first write error.
pub(super) fn save_header(header: &Header, file: &mut GameFile) -> fs::Result<()> {
    let f = &header.fields;
    // the header part
    save_wide_text(file, &f.name)?;
    save_wide_text(file, &f.description)?;
    file.write_u32(f.version.major)?;
    file.write_u32(f.version.minor)?;
    // the body
    save_wide_text(file, &f.player_names)?;
    save_wide_text(file, &f.date)?;
    file.write_u32(f.l4e4)?;
    super::options::save(header.options(), file)?;
    file.write_u32(f.num_players)?;
    file.write_i32(f.chunk_types.len() as i32)?;
    for &tag in &f.chunk_types {
        file.write_i32(tag)?;
    }
    media_io(&header.media, file, true)?;
    file.write_u32(f.checksum)?;
    save_wide_text(file, f.rows.to_text().as_bytes())
}

// ---------------------------------------------------------------------------------------------- the multiplayer state

/// `EEPMultiplayerHelper::Load`: the physics state and the eight network tick counters; only the server's or client's
/// physics tick restored from them; the first read error.
pub(super) fn pmh_load(
    version: SaveVersion,
    file: &mut GameFile,
    destination: super::persistent::LoadDestination<'_>,
    sim_world: &mut ee_sim::World,
) -> fs::Result<()> {
    let Some(physics) = destination.owner.try_physics() else { return Err(Error::Failed) };
    let v = physics::load_multiplayer(physics.worker(), file, version, destination.session, sim_world)?;
    if super::net::present() {
        let comms = super::net::global();
        if comms.is_server() {
            if let Some(server) = &comms.server {
                server.set_current_physics_tick(v[7]).ok();
            }
        } else if comms.is_client() {
            super::session_objs::with_current_client(|t| t.current_physics_tick = v[2]);
        }
    }
    Ok(())
}

/// `EEPMultiplayerHelper::Save`: the physics state and the server's or client's network tick counters (nothing for
/// versions up to 0.12); the first write error.
pub(super) fn pmh_save(
    worker: Option<&physics::Physics>,
    version: SaveVersion,
    file: &mut GameFile,
    sim_world: &mut ee_sim::World,
) -> fs::Result<()> {
    if version <= SaveVersion::minor(12) {
        return Ok(());
    }
    let mut v: [u32; 8] = [0; 8];
    let comms = super::net::global();
    v[3] = comms.cts_processed();
    // the last tick received: -2 before the connection
    v[4] = comms.next_tick().map_or(-2i32 as u32, |next| next.wrapping_sub(1));
    if let Some(server) = &comms.server {
        // (a freed server: 0; one before its first tick: the original's -1)
        v[5] = server.last_ct_message_id().map_or(0, |id| id.unwrap_or(u32::MAX));
        v[6] = comms.current_ct();
        v[7] = server.current_physics_tick().unwrap_or(0);
        // (a freed server: no message numbered yet)
        v[0] = server.message_manager_current_number().unwrap_or(0);
    } else {
        v[1] = comms.current_ct();
        // (no client: the tick a game starts at)
        if comms.is_client() {
            v[2] = super::session_objs::with_current_client(|t| t.current_physics_tick);
        }
    }
    let Some(worker) = worker else { return Err(Error::Failed) };
    physics::physics_save(worker.worker(), file, sim_world)?;
    for value in v {
        file.write_u32(value)?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------- the calamities

/// `EEPCalamityHelper::Load`: the active calamities, then the contagion manager; the first error.
pub fn pch_load(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    helper: &mut CalamityHelper,
    version: SaveVersion,
    file: &mut GameFile,
    sim_world: &mut ee_sim::World,
) -> fs::Result<()> {
    let mut list = Vec::new();
    for _ in 0..file.read_i32()? {
        let mut calamity = ee_sim::world::heads::CalamityHead::empty();
        // Load fills only the record. No address escapes the file operation.
        Error::check(super::calamity_io::load_or_save_calamity(&mut calamity, file, true, sim_world))?;
        list.push(sim_world.calamity_classes.stage_restore(calamity, version));
    }
    helper.staged = Some(list);
    // the open file (EEContagionManager::Load)
    Error::check(helper.contagion_manager().load(
        &mut crate::gamecpp::calamity_io::contagion(owner),
        file,
        version,
        sim_world,
    ))?;
    // Each contagion has its own number. It spreads by the class of its calamity, which ends it by that number.
    let mut numbers = std::collections::BTreeSet::new();
    let loaded = helper.contagion_manager();
    let contagions: Vec<_> =
        loaded.helpers().map(|h| h.fields.helper_id).zip(loaded.calamity_indexes.iter().copied()).collect();
    let casts = helper.staged.as_deref().unwrap_or_default();
    for (number, index) in contagions {
        let cast = casts.get(index as usize).and_then(Option::as_ref);
        let fits = cast.is_none_or(|cast| {
            let class = ee_sim::tech::calamity_class::ClassKey::Handle(cast.links.class);
            let class = sim_world.calamity_classes.class(class);
            cast.fields.int_place_holder1 == number && class.is_none_or(|class| class.functor_handle.is_some())
        });
        if !numbers.insert(number) || !fits {
            return Err(Error::Failed);
        }
    }
    Ok(())
}

/// `EEPCalamityHelper::RepairPointers`: the loaded calamities reconnected to their caster and target units and their
/// media loaded (those whose units are gone deleted); then the contagions reconnected.
pub fn pch_repair(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    helper: CalamityHelperHandle,
    sim_world: &mut ee_sim::World,
) {
    let Some(staged) = live(helper, sim_world).staged.take() else {
        return;
    };
    let list = RepairedCasts::repair(owner, staged, sim_world);
    let sources = list.sources(&sim_world.calamity_classes);
    live(helper, sim_world).calamities = Some(list);
    // (EEContagionManager::RestorePointers) The restore reaches the world, so the manager is out of it meanwhile.
    let mut contagions = std::mem::take(live(helper, sim_world).contagion_manager());
    contagions.restore(&mut crate::gamecpp::calamity_io::contagion(owner), &sources, sim_world);
    *live(helper, sim_world).contagion_manager() = contagions;
}

/// The helper of the staged game or of the world.
fn live(helper: CalamityHelperHandle, sim_world: &mut ee_sim::World) -> &mut CalamityHelper {
    sim_world.calamity_helpers.get_mut(helper).expect("live calamity helper")
}

/// `EEPCalamityHelper::Save`: the calamity manager's active calamities (with their current target ids) and the world's
/// contagions.
pub fn pch_save(version: SaveVersion, file: &mut GameFile, sim_world: &ee_sim::World) -> fs::Result<()> {
    let owner = calamity_owner(sim_world).filter(|_| sim_world.calamity_classes.loaded());
    verify(owner.is_some(), 334, c"a[0] != 0");
    if owner.is_none() {
        return Ok(());
    }
    // Contagion helpers refer to the indices of the same ordered cast list.
    // Capture both before entering the legacy file writer.
    let (list, contagions) = {
        let world = sim_world;
        (world.active_casts.active_handles(), world.contagions.archive(world.units()))
    };
    save_active_calamities(&list, file, sim_world);
    Error::check(contagions.save(&mut crate::gamecpp::calamity_io::GameContagion, file, version, &list))
}

/// The file writer obtains the current ID from the retained unit. A
/// pending disaster unit can gain an ID after binding. Updating the cast's
/// cached ID here would change the simulation checksum just by saving.
fn save_active_calamities(list: &[CastHandle], file: &mut GameFile, sim_world: &ee_sim::World) {
    let _ = file.write_i32(list.len() as i32);
    for &calamity in list {
        let found =
            sim_world.calamity_classes.id_of(super::records::calamity(calamity, sim_world).links.class).is_some();
        verify(
            found,
            349,
            c"EECalamityManager::Instance()->GetCalamityClassOffsetToSave(theCurrentCalamityClass, theCurrentClassOffset)",
        );
        // SAFETY: a live calamity and the open file (EECalamity::Save)
        super::calamity_save(calamity, file, sim_world);
    }
}

// ---------------------------------------------------------------------------------------------- the checksum

/// The session of the calamities in play; none before a game's are installed.
pub(crate) fn calamity_owner(
    sim_world: &ee_sim::World,
) -> Option<std::sync::Arc<ee_sim::world::environment::Environment>> {
    let helper = sim_world.world_record.calamity_helper?;
    sim_world.calamity_helpers.get(helper).expect("live calamity helper").owner.clone()
}

/// `EEPChecksum::Load`: the verbose flag and the described checksum entries; the first read error.
pub(super) fn load_checksum(set: &mut ErrorChecksum, file: &mut GameFile) -> fs::Result<()> {
    set.clear();
    set.verbose = file.read_bool()?;
    let mut description = ByteText::new();
    for _ in 0..file.read_i32()? {
        description.load(file)?;
        set.push(description.bytes(), file.read_u32()?);
    }
    Ok(())
}

/// `EEPChecksum::Save`: the verbose flag and the described checksum entries; the first write error.
pub(super) fn save_checksum(set: &ErrorChecksum, file: &mut GameFile) -> fs::Result<()> {
    file.write_bool(set.verbose)?;
    file.write_i32(set.entries.len() as i32)?;
    for entry in &set.entries {
        save_wide_text(file, &entry.description)?;
        file.write_u32(entry.checksum)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ee_sim::game_ids::EECalamityEnum as Calamity;
    use ee_sim::ids::CalamityClassHandle;
    use ee_sim::tech::calamity_class::EeCalamityClassFields;

    #[test]
    fn a_staged_calamity_chunk_cannot_alias_the_live_session() {
        use std::sync::Arc;
        let mut first = ee_sim::World::new();
        let mut second = ee_sim::World::new();
        // Otherwise both worlds issue the same handles, and a foreign one names a record of its own.
        second.skip_handles(9);
        let activate = |world: &mut ee_sim::World| {
            let class = ee_sim::tech::calamity_class::ClassSnapshot {
                handle: CalamityClassHandle::from_u64(1),
                kind: Some(Calamity::kCalamityConscription),
                ..Default::default()
            };
            let mut head = Box::new(ee_sim::world::heads::CalamityHead::empty());
            head.links.class = class.handle;
            world.active_casts.activate_order(head, &class).0
        };
        let live_handle = activate(&mut first);
        let pending_handle = activate(&mut second);
        assert_ne!(live_handle, pending_handle);
        for (world, owner) in [(&mut first, true), (&mut second, false)] {
            assert!(calamity_owner(world).is_none());
            let owner = owner.then(|| world.shared.environment.clone());
            world.world_record.calamity_helper = Some(world.calamity_helpers.insert(CalamityHelper::new(owner)));
        }
        assert!(calamity_owner(&second).is_none());
        let in_flight = calamity_owner(&first).unwrap();
        let retired = Arc::downgrade(&in_flight);
        drop(first.calamity_helpers.remove(first.world_record.calamity_helper.unwrap()));
        let pending = second.world_record.calamity_helper.unwrap();
        live(pending, &mut second).owner = Some(second.shared.environment.clone());
        assert!(!Arc::ptr_eq(&in_flight, &calamity_owner(&second).unwrap()));
        assert_eq!(first.active_casts.active_handles(), [live_handle]);
        drop(first);
        assert_eq!(second.active_casts.active_handles(), [pending_handle]);
        drop(in_flight);
        assert!(retired.upgrade().is_none());
    }

    #[test]
    fn the_header_checks_both_words_before_reading_the_player_names() {
        for (version, expected) in [
            (SaveVersion::minor(196), Err(Error::Failed)),
            (SaveVersion::minor(197), Ok(())),
            (SaveVersion::new(1, 0), Ok(())),
        ] {
            let mut memory = super::super::persistent::MemFile::new(64, 1);
            let file = memory.file();
            for _ in 0..2 {
                save_wide_text(file, b"").unwrap();
            }
            file.write_u32(version.major).unwrap();
            file.write_u32(version.minor).unwrap();
            file.write_u32(0x77665544).unwrap();
            memory.with_state(|file| file.set_position(0, 0)).unwrap();
            let mut fields = EeGameSaveHeaderFields::default();
            assert_eq!(load_header_fields(&mut fields, memory.file()), expected);
            assert_eq!(fields.version, version);
            assert_eq!(memory.file().read_u32(), Ok(0x77665544));
        }
    }

    #[test]
    fn header_version_changes_decoding_only_after_the_description_and_resets_on_failure() {
        let sim_world = &mut ee_sim::World::new();
        use ee_base::fs::{FsFile, TextDecoding};
        for (minor, player) in [(254_u32, "\u{c3}\u{a9}"), (255, "é")] {
            let mut header = Header::new(sim_world);
            let mut memory = super::super::persistent::MemFile::new(64, 1);
            let text = [3, 0, 0, 0, 0xc3, 0xa9, 0];
            memory.with_state(|file| {
                assert_eq!(file.write(&text), Ok(7));
                assert_eq!(file.write(&text), Ok(7));
                assert_eq!(file.write(&0_u32.to_le_bytes()), Ok(4));
                assert_eq!(file.write(&minor.to_le_bytes()), Ok(4));
                assert_eq!(file.write(&text), Ok(7));
                assert_eq!(file.set_position(0, 0), Ok(()));
                file.set_text_decoding(TextDecoding::Windows1252);
            });
            // Stop before the date to exercise the failed header cleanup.
            assert_eq!(load_save_header(&mut header, &mut memory, sim_world), Err(Error::EndOfFile));
            let f = &header.fields;
            assert_eq!(f.name.bytes(), "é".as_bytes());
            assert_eq!(f.description.bytes(), "é".as_bytes());
            assert_eq!(f.player_names.bytes(), player.as_bytes());
            assert_eq!(memory.with_state(|s| s.text_decoding()), TextDecoding::Auto);
        }
    }

    #[test]
    fn new_headers_own_distinct_names_media_and_chunk_lists() {
        let sim_world = &mut ee_sim::World::new();
        let mut a = Header::new(sim_world);
        let b = Header::new(sim_world);
        assert_eq!(a.fields.name.bytes(), b"Load game name");
        assert_eq!(a.fields.num_players, 3);
        assert_eq!(a.fields.version, SaveVersion::minor(1));
        a.fields.name.assign_bytes(b"First");
        a.media.map_file.assign_str("intro");
        a.fields.chunk_types.push(77);
        assert_eq!(a.fields.chunk_types, [77]);
        drop(a);
        assert_eq!(b.fields.name.bytes(), b"Load game name");
        assert_eq!(b.media.map_file.length(), 0);
        assert!(b.fields.chunk_types.is_empty());
    }

    /// The texts as a save holds them: the byte count with the terminator, the bytes as they are, a NUL.
    #[test]
    fn the_header_starts_with_its_texts_and_version() {
        let mut header = Header::new(&ee_sim::World::new());
        let f = &mut header.fields;
        f.name.assign_bytes(b"Ch\xe9teau\0rest");
        f.description.assign_bytes(b"");
        f.version = SaveVersion::minor(293);
        f.l4e4 = 9;
        f.player_names.assign_bytes("Zo\u{eb} Al".as_bytes());
        f.date.assign_bytes(b"Sun\n");
        let mut memory = super::super::persistent::MemFile::new(64, 1);
        assert_eq!(save_header(&header, memory.file()), Ok(()));
        let want = [
            &b"\x08\0\0\0Ch\xe9teau\0"[..],
            b"\x01\0\0\0\0",
            b"\0\0\0\0\x25\x01\0\0",
            b"\x08\0\0\0Zo\xc3\xab Al\0",
            b"\x05\0\0\0Sun\n\0",
            b"\x09\0\0\0",
        ]
        .concat();
        memory.with_state(|file| assert_eq!(file.contents()[..want.len()], want));
    }

    #[test]
    fn saving_a_registered_storm_archives_its_id_without_changing_the_live_checksum() {
        use ee_sim::world::{heads::CalamityHead, Unit};
        let world = &crate::sim_world::WorldCell::isolated();
        let caller = std::panic::Location::caller();
        let fields =
            EeCalamityClassFields { class_enum: Some(Calamity::kCalamityHurricane), id: 0, ..Default::default() };
        let snapshot =
            world.update(caller, |world| crate::gamecpp::calamity_objects::install_test_class(fields, world));
        let class = snapshot.handle;
        let mut unit = Box::new(Unit::new(true));
        unit.rts.unit_id = u32::MAX;
        let (key, target) = world.update(caller, |world| world.units_mut().insert(unit, false));
        let mut storm = Box::new(CalamityHead::empty());
        storm.links.class = snapshot.handle;
        storm.links.target_unit = Some(target);
        storm.fields.has_target_unit = true;
        let (handle, _) = world.update(caller, |world| world.active_casts.activate_order(storm, &snapshot));
        // The roster assigns an ID after the pending storm is bound.
        world.update(caller, |world| world.units_mut().get_mut(key).unwrap().rts.unit_id = 0x0100_0037);
        let checksum = world.update(caller, |world| world.active_casts.sync_checksum());
        let mut memory = crate::gamecpp::persistent::MemFile::new(512, 1);
        let file = memory.file();
        let handles = world.update(caller, |world| world.active_casts.active_handles());
        assert_eq!(handles, [handle]);
        world.command(|sim_world| save_active_calamities(&handles, file, sim_world));
        world.inspect(caller, |world| {
            assert_eq!(world.active_casts.head(handle).fields.target_unit_id, u32::MAX);
            assert_eq!(world.active_casts.sync_checksum(), checksum);
        });

        crate::gamecpp::mem_file_rewind(file);
        assert_eq!(file.read_i32(), Ok(1));
        let mut decoded = CalamityHead::empty();
        assert_eq!(
            world.command(|sim_world| crate::gamecpp::calamity_io::load_or_save_calamity(
                &mut decoded,
                file,
                true,
                sim_world
            )),
            0
        );
        assert!(decoded.fields.has_target_unit);
        assert_eq!(decoded.fields.target_unit_id, 0x0100_0037);
    }

    #[test]
    fn a_player_of_no_known_type_is_an_error() {
        let sim_world = &mut ee_sim::World::new();
        let owner: &'static crate::sim_world::WorldCell = Box::leak(Box::new(crate::sim_world::WorldCell::isolated()));
        let session = &owner.shared();
        for kind in [-1, 2, 3, 4] {
            let mut memory = crate::gamecpp::persistent::MemFile::new(512, 1);
            let file = memory.file();
            assert_eq!(file.write_i32(kind), Ok(()));
            crate::gamecpp::mem_file_rewind(file);
            let source = ee_sim::save_versions::LoadSource::SavedGame;
            let destination = crate::gamecpp::persistent::LoadDestination { owner, session, source };
            assert!(
                load_player(destination, PlayerId::GAIA, file, SaveVersion::minor(302), sim_world).is_err(),
                "{kind}"
            );
        }
    }

    /// A count that the file does not have the calamities for is an error at the first one that is missing.
    #[test]
    fn calamities_that_are_not_in_the_file_are_an_error() {
        let sim_world = &mut ee_sim::World::new();
        let owner = crate::sim_world::WorldCell::isolated();
        for count in [1, 1 << 24] {
            let mut memory = crate::gamecpp::persistent::MemFile::new(512, 1);
            let file = memory.file();
            assert_eq!(file.write_i32(count), Ok(()));
            crate::gamecpp::mem_file_rewind(file);
            let mut loaded = CalamityHelper::new(None);
            assert!(pch_load(&owner, &mut loaded, SaveVersion::minor(302), file, sim_world).is_err());
            assert!(loaded.staged.is_none());
        }
    }

    /// Likewise the numbers of its effects, the first list in a calamity's record.
    #[test]
    fn effects_that_are_not_in_the_file_are_an_error() {
        let mut memory = crate::gamecpp::persistent::MemFile::new(512, 1);
        let file = memory.file();
        // a rectangle and two places, then how many numbers there are, and two of them
        for word in [&[0; 10][..], &[1 << 24, 7, 8]].concat() {
            assert_eq!(file.write_u32(word), Ok(()));
        }
        crate::gamecpp::mem_file_rewind(file);
        let mut calamity = ee_sim::world::heads::CalamityHead::empty();
        let made = calamity.tail.effect_generation.len();
        let world = ee_sim::World::new();
        assert_ne!(crate::gamecpp::calamity_io::load_or_save_calamity(&mut calamity, file, true, &world), 0);
        assert_eq!(calamity.tail.effect_generation[made..], [7, 8]);
    }

    #[test]
    fn repair_preserves_missing_class_slots_without_loading_media() {
        let sim_world = &mut ee_sim::World::new();
        let owner = crate::sim_world::WorldCell::isolated();
        let missing = ee_sim::world::heads::CalamityHead::empty();
        let mut missing_with_caster = ee_sim::world::heads::CalamityHead::empty();
        missing_with_caster.fields.originating_unit_id = 123;
        let db = &sim_world.calamity_classes;
        let staged = vec![
            db.stage_restore(missing, SaveVersion::minor(30)),
            db.stage_restore(missing_with_caster, SaveVersion::minor(30)),
        ];
        let mut loaded = CalamityHelper::new(None);
        loaded.staged = Some(staged);
        let helper = sim_world.calamity_helpers.insert(loaded);
        for _ in 0..2 {
            pch_repair(&owner, helper, sim_world);
            let record = live(helper, sim_world);
            assert!(record.staged.is_none());
            assert_eq!(record.calamities.as_ref().unwrap().handles(), [None, None]);
        }
    }

    #[test]
    fn pre_030_contagions_do_not_resolve_casters_or_publish_helper_links() {
        let owner = crate::sim_world::WorldCell::isolated();
        owner.command(|sim_world| {
            let fields =
                EeCalamityClassFields { class_enum: Some(Calamity::kCalamityPlague), id: 0, ..Default::default() };
            let class = crate::gamecpp::calamity_objects::install_test_class(fields, sim_world);
            let mut plague = ee_sim::world::heads::CalamityHead::empty();
            plague.links.class = class.handle;
            let mut memory = crate::gamecpp::persistent::MemFile::new(512, 1);
            let file = memory.file();
            assert_eq!(file.write_i32(1), Ok(()));
            assert_eq!(crate::gamecpp::calamity_io::load_or_save_calamity(&mut plague, file, false, sim_world), 0);
            // One helper referencing slot zero, one saved unit ID, helper ID
            // and spread timer. Version 0.29 has no update timer or counter.
            for word in [1, 0, 1, 123, 5, 0] {
                assert_eq!(file.write_u32(word), Ok(()));
            }
            crate::gamecpp::mem_file_rewind(file);
            let mut loaded = CalamityHelper::new(None);
            assert_eq!(pch_load(&owner, &mut loaded, SaveVersion::minor(29), file, sim_world), Ok(()));
            assert!(matches!(loaded.staged.as_deref(), Some([None])));
            assert!(loaded.contagion_manager().helper_mut(5).is_some());
            let helper = sim_world.calamity_helpers.insert(loaded);
            pch_repair(&owner, helper, sim_world);
            let record = live(helper, sim_world);
            assert_eq!(record.calamities.as_ref().unwrap().handles(), [None]);
            assert!(record.contagion_manager().helpers().next().is_none());
        });
    }

    #[test]
    fn a_saved_contagion_belongs_to_a_calamity_that_spreads_it() {
        let load = |functor, contagions: &[u32]| {
            let owner = crate::sim_world::WorldCell::isolated();
            owner.command(|sim_world| {
                let fields =
                    EeCalamityClassFields { class_enum: Some(Calamity::kCalamityPlague), id: 0, ..Default::default() };
                let class = ee_sim::tech::calamity_class::CalamityClassRecord { fields, functor };
                crate::gamecpp::calamity_objects::install_classes(vec![Some(class)], sim_world);
                let mut cast = ee_sim::world::heads::CalamityHead::empty();
                let class = sim_world
                    .calamity_classes
                    .class(ee_sim::tech::calamity_class::ClassKey::Index(ee_sim::ids::CalamityId::new(0)))
                    .unwrap();
                cast.links.class = class.handle;
                cast.fields.int_place_holder1 = 5;
                let mut memory = crate::gamecpp::persistent::MemFile::new(512, 1);
                let file = memory.file();
                assert_eq!(file.write_i32(1), Ok(()));
                assert_eq!(crate::gamecpp::calamity_io::load_or_save_calamity(&mut cast, file, false, sim_world), 0);
                // each of the first calamity: a unit, the contagion's number and two timers; then the last number
                assert_eq!(file.write_u32(contagions.len() as u32), Ok(()));
                for word in contagions.iter().flat_map(|&number| [0, 1, 123, number, 0, 0]).chain([6]) {
                    assert_eq!(file.write_u32(word), Ok(()));
                }
                crate::gamecpp::mem_file_rewind(file);
                let mut loaded = CalamityHelper::new(None);
                let result = pch_load(&owner, &mut loaded, SaveVersion::minor(302), file, sim_world);
                assert!(matches!(loaded.staged.as_deref(), Some([Some(_)])));
                result
            })
        };
        assert_eq!(load(Some(Default::default()), &[5]), Ok(()));
        assert_eq!(load(None, &[5]), Err(Error::Failed));
        // The calamity ends number 5 only, and only one of them.
        assert_eq!(load(Some(Default::default()), &[6]), Err(Error::Failed));
        assert_eq!(load(Some(Default::default()), &[5, 5]), Err(Error::Failed));
    }

    #[test]
    fn failed_seat_publishes_sight_for_the_loaded_prefix_only() {
        let owner = crate::sim_world::WorldCell::isolated();
        let [first, second] = owner.update(std::panic::Location::caller(), |world| {
            [1, 2].map(|id| {
                let mut player = Box::new(ee_sim::world::Player::new());
                player.rts.player_id = PlayerId::new(id).unwrap();
                player.saved.shared_los = true;
                player.lists = Some(Box::default());
                world.register_unplaced_player(player)
            })
        });
        let mut chunk = PlayerChunk::for_loading();
        assert_eq!(
            (&owner as &dyn ee_sim::world::game_hooks::GameWorld)
                .update(|sim_world| chunk.publish(None, true, sim_world)),
            Ok(())
        );
        assert!(!chunk.fields.loaded);
        for player in [first, second] {
            let read = Ok(StagedPlayer { player, script: None });
            assert_eq!(
                (&owner as &dyn ee_sim::world::game_hooks::GameWorld).update(|sim_world| chunk.publish(
                    Some(read),
                    false,
                    sim_world
                )),
                Ok(())
            );
        }
        assert!(chunk.fields.loaded);
        assert_eq!(
            (&owner as &dyn ee_sim::world::game_hooks::GameWorld).update(|sim_world| chunk.publish(
                Some(Err(Error::Failed)),
                false,
                sim_world
            )),
            Err(Error::Failed)
        );
        assert_eq!(chunk.players, [first, second]);
        owner.inspect(std::panic::Location::caller(), |world| {
            for (me, other) in [(first, second), (second, first)] {
                let lists = world.player_by_handle(me).unwrap().lists.as_ref().unwrap();
                assert_eq!(lists.allies, [other]);
            }
        });
    }

    #[test]
    fn a_roster_has_a_player_for_each_slot_and_a_slot_for_the_local_player() {
        let read = |numbers: [u32; 3], in_editor| {
            let mut memory = crate::gamecpp::persistent::MemFile::new(512, 1);
            let file = memory.file();
            for number in numbers {
                assert_eq!(file.write_u32(number), Ok(()));
            }
            crate::gamecpp::mem_file_rewind(file);
            PlayerChunk::for_loading().load_counts(file, in_editor)
        };
        // the players, the slots and the local player
        for (numbers, game, editor) in [
            ([4, 4, 1], true, true),
            ([4, 4, 3], true, true),
            ([17, 17, 16], true, true),
            ([17, 3, 1], true, true),
            ([17, 3, 3], false, true),
            ([2, 3, 1], false, true),
            ([4, 4, 4], false, false),
            ([4, 4, u32::MAX], false, false),
            ([4, 0, 0], false, true),
            ([0, 0, 0], false, false),
            ([18, 4, 1], false, false),
            ([4, 18, 1], false, false),
            ([4, u32::MAX, 1], false, false),
            ([u32::MAX, u32::MAX, 1], false, false),
        ] {
            for (in_editor, fits) in [(false, game), (true, editor)] {
                let want = fits.then_some(numbers[0]).ok_or(Error::Failed);
                assert_eq!(read(numbers, in_editor), want, "{numbers:?} {in_editor}");
            }
        }
    }

    #[test]
    fn a_loading_roster_starts_empty_and_without_a_local_player() {
        let mut chunk = PlayerChunk::for_loading();
        assert_eq!(
            chunk.fields,
            EePPlayerHelperFields { local_player_index: 0, max_players: 3, is_for_loading: true, loaded: false }
        );
        assert!(chunk.players.is_empty());
        assert_eq!(chunk.local_index(), None);
        (chunk.fields.loaded, chunk.fields.local_player_index) = (true, 2);
        assert_eq!(chunk.local_index(), Some(2));
    }

    #[test]
    fn the_engines_and_limits() {
        assert_eq!((EECPEngineKind::kEECPEngineClassic as u8, EECPEngineKind::kEECPEngineNext as u8), (0, 1));
        assert_eq!(PP_STATE_LIMIT, 64 * 1024 * 1024);
    }
}
