//! Format the EE-GAME events parsed by tools/game_log.py. The first physics tick
//! and a clock rewind open a game file if settings permit it. The header precedes
//! unit updates so the first tick's deliveries and losses reach the file. Epoch
//! changes and 30-second samples follow those updates. Simulation counters
//! accumulate independently. AI, order and chat lines use the same queue, which
//! preserves their position relative to the samples. A thread of its own writes the
//! file ([`write_records`]), so nothing in a tick waits for the disk.

use ee_data::known;
use ee_sim::game_ids::ResourceType;
use ee_sim::ids::{ClassId, PlayerHandle, PlayerId, TechnologyId, UnitHandle};
use ee_sim::unit_ids::EEUnitCategory;
use ee_sim::unit_ids::EEUnitGoalKind;
pub use ee_sim::world::game_log::Kind;
use ee_sim::world::game_log::{GameLog, LogRecord, Schedule, MAX_PLAYERS as EE_GAME_LOG_MAX_PLAYERS};
use ee_sim::world::{PlayerView, WorldView};

use std::io::Write;
use std::sync::Arc;

use crate::gamecpp::global_objects as gobj;

/// Match C text mode for the game file only. On Windows every LF is
/// expanded, including an LF preceded by an explicit CR.
struct GameText<W> {
    output: W,
    crlf: bool,
}

impl<W: Write> GameText<W> {
    /// The lines, flushed: a crash must not lose what came before it.
    fn write(&mut self, text: &str) -> std::io::Result<()> {
        if self.crlf {
            self.output.write_all(text.replace('\n', "\r\n").as_bytes())?;
        } else {
            self.output.write_all(text.as_bytes())?;
        }
        self.output.flush()
    }
}

/// Whether a crash report may quote `line`, a player's file to show others: the counts of the samples. The other lines
/// can hold chat, players' names and what they named (civilizations, maps), or a computer player's free text.
fn for_a_crash_report(line: &str) -> bool {
    let mut words = line.split(' ');
    words.next() == Some("EE-GAME")
        && words.next().is_some_and(|time| time.bytes().all(|b| b.is_ascii_digit()))
        && words.next().is_some_and(|player| player.starts_with('p'))
        && matches!(words.next(), Some("sample" | "fields" | "epoch" | "end"))
}

/// The writer thread: it owns the file and ends with the session's queue.
fn write_records(records: std::sync::mpsc::Receiver<LogRecord>) {
    let mut output = None;
    for record in records {
        match record {
            LogRecord::Open(file) => output = Some(GameText { output: file, crlf: cfg!(windows) }),
            LogRecord::Line(text) => {
                text.lines().filter(|line| for_a_crash_report(line)).for_each(ee_game_platform::crash_report::note);
                if let Some(output) = output.as_mut() {
                    let _ = output.write(&text);
                }
            }
            LogRecord::Close => output = None,
            LogRecord::Sync(done) => {
                let _ = done.send(());
            }
        }
    }
}

/// The log whose lines [`finish`] waits for: a process plays one session.
static PLAYED: std::sync::OnceLock<std::sync::Weak<GameLog>> = std::sync::OnceLock::new();

/// Before the process ends: every line sent is in the file.
pub(crate) fn finish() {
    if let Some(log) = PLAYED.get().and_then(std::sync::Weak::upgrade) {
        log.sync();
    }
}

/// Send the session's lines to `file` from here on. The first file starts the writer.
pub(crate) fn start(log: &Arc<GameLog>, file: std::fs::File) {
    PLAYED.get_or_init(|| Arc::downgrade(log));
    if let Some(records) = log.connect() {
        std::thread::Builder::new()
            .name("game log".into())
            .spawn(move || write_records(records))
            .expect("game log thread");
    }
    log.open(file);
}

/// One tick's lines and the schedule they advance.
struct Writer<'a> {
    log: &'a Arc<GameLog>,
    state: &'a mut Schedule,
    lines: String,
}

impl Writer<'_> {
    fn write(&mut self, line: &str) {
        self.lines.push_str(line);
    }

    fn send(&mut self) {
        self.log.write(std::mem::take(&mut self.lines));
    }
}

impl Drop for Writer<'_> {
    fn drop(&mut self) {
        self.send();
    }
}

/// The log's file name in local time, without its ".log": "game-%Y%m%d-%H%M%S".
pub fn file_name(t: &ee_base::plat_core::time::DateTime) -> String {
    format!("game-{:04}{:02}{:02}-{:02}{:02}{:02}", t.year, t.month, t.day, t.hour, t.minute, t.second)
}

/// A new file in `dir` (in the game's form) and its path. Where another game took the name in the same second, the
/// process' number follows it: two games never write to one log.
fn create(dir: &str, name: &str) -> Result<(String, std::fs::File), String> {
    let process = std::process::id();
    let mut path = format!("{dir}/{name}.log");
    let mut again = 0;
    loop {
        let file = native(&path).ok_or_else(|| format!("{path}: not a path"))?;
        match std::fs::File::create_new(file) {
            Ok(file) => return Ok((path, file)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(format!("{path}: {e}")),
        }
        again += 1;
        path = if again == 1 {
            format!("{dir}/{name}-{process}.log")
        } else {
            format!("{dir}/{name}-{process}-{again}.log")
        };
    }
}

/// The log wanted (the settings' game log on, not EE-SIM) -> the data root.
fn wanted() -> Option<String> {
    let on = gobj::with_settings(|s| s.game_log != 0);
    if !on || ee_base::plat_core::sim::SIM_MODE.get() {
        return None;
    }
    let root = ee_base::plat_core::path::data_root().ok()?;
    Some(String::from_utf8_lossy(&root).into_owned())
}

/// A path in the game's form (the data root's drive form on POSIX too) as the system's.
fn native(path: &str) -> Option<std::path::PathBuf> {
    ee_base::plat_core::path::native_path(path.as_bytes()).ok()
}

const EE_GAME_LOG_SAMPLE_MS: u64 = 30000;

/// A text as one word: blanks, tabs, '=' and new lines as '_'; "-" for none.
pub fn narrow(text: &str) -> String {
    let s: String = text.chars().map(|c| if matches!(c, ' ' | '\t' | '=' | '\n' | '\r') { '_' } else { c }).collect();
    if s.is_empty() {
        "-".into()
    } else {
        s
    }
}

fn close(l: &mut Writer<'_>) {
    if l.log.is_open() {
        if !l.state.ended {
            let last_time = l.state.last_time;
            l.write(&format!("EE-GAME {last_time} p0 end\n"));
        }
        l.send();
        l.log.close();
    }
}

/// Sample the roster once per observation. Slot zero is neutral and
/// missing players and players without a technology tree report -1.
pub(crate) fn player_epochs(view: &WorldView, count: usize, sim_world: &ee_sim::World) -> Vec<i32> {
    let mut epochs = vec![-1; count];
    if count > 1 {
        {
            let world = sim_world;
            for (i, epoch) in epochs.iter_mut().enumerate().skip(1) {
                *epoch = view.in_arena(world).player(i).and_then(|p| p.epoch_in(world)).unwrap_or(-1);
            }
        };
    }
    epochs
}

/// The player's civilization's name (`mCivilization.GetName()`).
fn civ_name(_owner: &dyn ee_sim::world::game_hooks::GameWorld, pl: PlayerHandle, sim_world: &ee_sim::World) -> String {
    String::from_utf8_lossy(&crate::civilization::profile::Text::Civilization.read(pl, sim_world)).into_owned()
}

fn civilization(owner: &dyn ee_sim::world::game_hooks::GameWorld, p: &PlayerView, sim_world: &ee_sim::World) -> String {
    narrow(&civ_name(owner, p.key(), sim_world))
}

/// The custom civilization's display name alone cannot reproduce a playtest.
fn upgrades(p: &PlayerView, world: &ee_sim::World) -> String {
    let table = world.tech().civ_tables();
    let rules = &world.data().rules;
    let keys: Vec<_> = p
        .player()
        .civilization
        .purchased_upgrades
        .as_slice()
        .iter()
        .map(|&id| {
            table
                .upgrade_key(rules, id)
                .map_or_else(|| id.to_record().to_string(), |key| narrow(&String::from_utf8_lossy(&key)))
        })
        .collect();
    if keys.is_empty() {
        "-".into()
    } else {
        keys.join(",")
    }
}

fn open(l: &mut Writer<'_>) {
    close(l);
    if let Some(driver) = crate::sim_driver::driver::driver() {
        if let Some(path) = driver.game_log() {
            let file = std::fs::File::create(path).unwrap_or_else(|e| driver.fail(&format!("--game-log {path}: {e}")));
            start(l.log, file);
            l.state.restart();
        }
        return;
    }
    let Some(root) = wanted() else {
        return; // off, or the headless simulation (its own report and trace)
    };
    let dir = format!("{root}/Logs");
    if let Some(d) = native(&dir) {
        let _ = std::fs::create_dir(d);
    }
    let now = ee_base::plat_core::time::local_time();
    let (path, file) = match create(&dir, &file_name(&now)) {
        Ok(made) => made,
        Err(e) => {
            crate::fixture::host::stderr(&format!("EE-GAME: cannot write the game log {e}\n"));
            return;
        }
    };
    crate::fixture::host::stderr(&format!("EE-GAME: the game log is {path}\n"));
    start(l.log, file);
    l.state.restart();
}

fn write_header(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    l: &mut Writer<'_>,
    world: &WorldView,
    data: &std::sync::Arc<ee_data::tables::SimulationData>,
    sim_world: &ee_sim::World,
) {
    let lobby = &sim_world.lobby_options;
    let o = &lobby.fields;
    l.write(&format!(
        "EE-GAME 0 p0 start map={} size={} difficulty={} players={} seed={} local={}\n",
        narrow(&String::from_utf8_lossy(lobby.map_type.bytes())),
        o.map_size,
        o.difficulty,
        world.num_players() as u32,
        sim_world.ai_game_seed(),
        world.current_player_index()
    ));
    l.state.civ = vec![Default::default(); EE_GAME_LOG_MAX_PLAYERS];
    for i in 1..world.num_players() as usize {
        let Some(p) = world.in_arena(sim_world).player(i) else { continue };
        let pl = p.key();
        let ai = ee_sim::ai::CpHandle::for_player(p.player());
        let kind = if crate::gamecpp::records::player_is_human(pl, sim_world) {
            "human"
        } else if ai.is_some() {
            "computer"
        } else {
            "other"
        };
        // what it plays (EECPEngineName: its AI's id, "none" for a seat without one)
        let engine = if let Some(cp) = ai {
            String::from_utf8_lossy(&ee_sim::ai::next_game::engine_name_in(owner, cp, sim_world)).into_owned()
        } else {
            "-".to_string()
        };
        // the computer player's personality and cheats (ee_sim ai personality.rs)
        let (personality, cheats) = if ai.is_some() {
            let id = p.player_id();
            let settings = p.player().ai_switches(data.clone());
            let rule = settings.rule(id);
            let name = ee_base::ustring::until_nul(&rule.id);
            (String::from_utf8_lossy(name).into_owned(), settings.cheat_names(id, o.difficulty))
        } else {
            ("-".to_string(), "-".to_string())
        };
        let civ = civ_name(owner, pl, sim_world);
        let perks = upgrades(&p, sim_world);
        // color: the dbcolortable row (tools/game_log.py names it from the data); rgb its colour
        l.write(&format!(
            "EE-GAME 0 p{i} player kind={kind} name={} color={} rgb={:.2}/{:.2}/{:.2} civ={} personality={} cheats={} engine={} upgrades={perks}\n",
            narrow(&String::from_utf8_lossy(&crate::gamecpp::player_name(pl, sim_world))),
            crate::gamecpp::database::data().find_player_color(crate::gamecpp::pcolor(pl, sim_world)),
            crate::gamecpp::pcolor(pl, sim_world)[0],
            crate::gamecpp::pcolor(pl, sim_world)[1],
            crate::gamecpp::pcolor(pl, sim_world)[2],
            narrow(&civ),
            personality,
            cheats,
            engine
        ));
        if i < EE_GAME_LOG_MAX_PLAYERS {
            l.state.civ[i] = (narrow(&civ), p.player().civilization.purchased_upgrades.as_slice().to_vec());
        }
    }
}

/// A player's sample's counts (the units in its list).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Counts {
    pub citizens: i32,
    pub boats: i32,
    pub idle: i32,
    pub builders: i32,
    pub army: i32,
    pub buildings: i32,
    pub unfinished: i32,
    pub towers: i32,
    pub gather: [i32; 7],
}

/// One living unit of the player's counted: its kind, whether it is built and a tower, its active goal
/// (None: idle; the goal's kind is None when it is gone) and a gather goal's resource type.
pub fn count(
    c: &mut Counts,
    kind: Kind,
    built: bool,
    tower: bool,
    goal: Option<Option<EEUnitGoalKind>>,
    gather_type: impl FnOnce() -> ResourceType,
) {
    if !kind.counted() {
        return;
    }
    if kind.citizen() {
        c.citizens += 1;
        if kind.category == EEUnitCategory::kUnitCategoryNavalCitizen {
            c.boats += 1;
        }
        match goal {
            None => c.idle += 1,
            Some(Some(EEUnitGoalKind::kGoalGather)) => {
                let t = gather_type();
                c.gather[if (ResourceType::NONE..=ResourceType::IRON).contains(&t) { t.index() } else { 0 }] += 1;
            }
            Some(Some(EEUnitGoalKind::kGoalBuildRepair)) => c.builders += 1,
            _ => {}
        }
    } else if kind.building() {
        c.buildings += 1;
        if !built {
            c.unfinished += 1;
        } else if tower {
            c.towers += 1;
        }
    } else {
        c.army += 1;
    }
}

/// A unit class's value in a sample: the cost of the player's tech node of the class's technology, every resource.
pub fn unit_value(
    player: PlayerHandle,
    technology: Option<TechnologyId>,
    unit_type: ClassId,
    sim_world: &ee_sim::World,
) -> i32 {
    let tree = crate::tech_tree::objects::player_tree(player, sim_world);
    let node = technology.and_then(|id| crate::tech_tree::objects::get(tree, id, sim_world));
    let mut value: i32 = 0;
    if let Some(node) = node.filter(|&n| crate::tech_tree::objects::has_data(n, sim_world)) {
        for r in ResourceType::STOCKED {
            value =
                value.wrapping_add(crate::tech_tree::objects::tech_obj_cost(node, r, Some(unit_type), 1.0, sim_world));
        }
    }
    value
}

/// Count distinct finished fields with a gather order. A citizen can be
/// walking to the field or returning a load. A builder is not a farmer yet.
#[derive(Default)]
struct Fields {
    granaries: usize,
    unfinished: usize,
    farms: Vec<u64>,
    food_targets: std::collections::BTreeSet<u64>,
}

impl Fields {
    fn observe(&mut self, kind: ClassId, handle: u64, built: bool) {
        if kind == known::unit::B_FARM || kind == known::unit::B_ROBOTIC_FARM {
            if built {
                self.farms.push(handle);
            } else {
                self.unfinished += 1;
            }
        } else if built && (kind == known::unit::B_GRANARY || kind == known::unit::B_GRANARY_IMPROVED) {
            self.granaries += 1;
        }
    }

    fn staffed(&self) -> usize {
        self.farms.iter().filter(|handle| self.food_targets.contains(*handle)).count()
    }
}

// Cumulative player statistics include the drop-off bonus. The interval's
// positive stock credits ("got") also include refunds, e.g. a full queue.
fn collected(stats: &ee_sim::units::player_stats::EeUnitsPlayerStats) -> [u32; 5] {
    use ee_sim::units::player_stats::Statistic;
    ResourceType::STOCKED.map(|r| stats.last(Statistic::for_resource(r).expect("stocked resource has a series")))
}

fn sample(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    l: &mut Writer<'_>,
    world: &WorldView,
    time: u64,
    epochs: &[i32],
    sim_world: &ee_sim::World,
) {
    for (i, &epoch) in epochs.iter().enumerate().skip(1) {
        let Some(p) = world.in_arena(sim_world).player(i) else { continue };
        let civ = civilization(owner, &p, sim_world);
        let purchases = p.player().civilization.purchased_upgrades.as_slice();
        if civ != l.state.civ[i].0 || purchases != l.state.civ[i].1 {
            // chosen after the start (the civilization screen opens in the game)
            l.write(&format!("EE-GAME {time} p{i} civ name={civ} upgrades={}\n", upgrades(&p, sim_world)));
            l.state.civ[i] = (civ, purchases.to_vec());
        }
        let mut c = Counts::default();
        let mut fields = Fields::default();
        let mut strength = 0i32;
        let mut classes = std::collections::BTreeMap::<(Option<TechnologyId>, ClassId), i32>::new();
        crate::gamecpp::records::visit_player_units(
            &p,
            |world, u| {
                let Some(x) = u.complex_unit() else { return };
                if u.hit_points() <= 0 {
                    return;
                }
                let Some(kind) = Kind::of(&u) else { return };
                if let Some(class) = u.class() {
                    fields.observe(class.unit_type(), u.key().raw_u64(), x.is_built());
                }
                if kind.counted() {
                    if let Some(class) = u.class() {
                        *classes.entry((class.technology(), class.unit_type())).or_default() += 1;
                    }
                    if !kind.citizen() && !kind.building() {
                        if let Some(stats) = u.stats() {
                            let power = u.hit_points() as f32 * stats.upgrade().fields.attack;
                            strength = strength.wrapping_add(ee_sim::units::player::trunc_long(power));
                        }
                    }
                }
                let tower = u.class().is_some_and(|k| k.unit_class().fields.is_tower);
                let goal = x.active_goal_id();
                let goal_kind = goal.map(|goal| world.goals().kind(goal));
                count(&mut c, kind, x.is_built(), tower, goal_kind, || {
                    let resource = ee_sim::units::gather::resource_type_in(world, goal);
                    if resource == ResourceType::FOOD {
                        fields
                            .food_targets
                            .insert(UnitHandle::opt_u64(ee_sim::units::gather::gather_units_in(world, goal).0));
                    }
                    resource
                });
            },
            sim_world,
        );
        // Price each living class once, after releasing the arena walk.
        let value = classes.into_iter().fold(0i32, |total, ((tech, class), n)| {
            total.wrapping_add(n.wrapping_mul(unit_value(p.key(), tech, class, sim_world)))
        });
        let result = p.player().saved.game_result;
        let s: [i32; 7] = p.player().saved.resource_caps;
        let population: i32 = p.player().saved.population_count;
        let ee_sim::world::game_log::Sample { income: got, lost, lost_by: by } = l.log.take(i);
        let [food, wood, stone, gold, iron] = collected(&p.player().stats_store);
        let g = c.gather;
        l.write(&format!(
            "EE-GAME {time} p{i} sample epoch={} pop={population} citizens={} boats={} idle={} gather={}/{}/{}/{}/{} build={} army={} \
             buildings={} unfinished={} towers={} stock={}/{}/{}/{}/{} got={}/{}/{}/{}/{} lost={}/{}/{} lost_by={}/{}/{} value={value} strength={strength} result={result} \
             collected_total={food}/{wood}/{stone}/{gold}/{iron}\n",
            epoch,
            c.citizens,
            c.boats,
            c.idle,
            g[2],
            g[3],
            g[4],
            g[5],
            g[6],
            c.builders,
            c.army,
            c.buildings,
            c.unfinished,
            c.towers,
            s[2],
            s[3],
            s[4],
            s[5],
            s[6],
            got[2],
            got[3],
            got[4],
            got[5],
            got[6],
            lost[0],
            lost[1],
            lost[2],
            by[0],
            by[1],
            by[2]
        ));
        if fields.granaries + fields.unfinished + fields.farms.len() > 0 {
            l.write(&format!(
                "EE-GAME {time} p{i} fields granaries={} built={} unfinished={} staffed={}\n",
                fields.granaries,
                fields.farms.len(),
                fields.unfinished,
                fields.staffed()
            ));
        }
    }
}

/// Open before any unit can deliver resources or die. Opening the queue also
/// clears its counters, so doing this at sample time loses the first tick.
pub(crate) fn begin_tick(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    log: &Arc<GameLog>,
    header: ee_sim::world::view::Header,
    tick: &ee_sim::units::tick_driver::TickDriver<'_>,
    sim_world: &mut ee_sim::World,
) {
    let time = u64::from(sim_world.saved_physics().game_time as u32);
    if sim_world.game_log.started && time + 1000 >= sim_world.game_log.last_time {
        return;
    }
    let mut schedule = std::mem::take(&mut sim_world.game_log);
    {
        let mut l = Writer { log, state: &mut schedule, lines: String::new() };
        open(&mut l);
        l.state.started = true;
        log.set_time(time);
        if log.is_open() {
            write_header(owner, &mut l, &header.of(sim_world), tick.data(), sim_world);
        }
    }
    sim_world.game_log = schedule;
}

/// Sample after unit updates and before AI decisions.
pub fn log_tick(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    log: &Arc<GameLog>,
    tick: &ee_sim::units::tick_driver::TickLog<'_>,
    world: &WorldView<'_>,
    schedule: &mut Schedule,
    sim_world: &ee_sim::World,
) {
    let time = u64::from(tick.time());
    let mut l = Writer { log, state: schedule, lines: String::new() };
    l.state.last_time = time;
    log.set_time(time);
    if !log.is_open() {
        return;
    }
    let epochs = player_epochs(world, (world.num_players() as usize).min(EE_GAME_LOG_MAX_PLAYERS), sim_world);
    for (i, &epoch) in epochs.iter().enumerate().skip(1) {
        let e = i64::from(epoch);
        if e > l.state.epoch[i] {
            if l.state.epoch[i] >= 0 {
                l.write(&format!("EE-GAME {time} p{i} epoch to={e}\n"));
            }
            l.state.epoch[i] = e;
        }
    }
    if crate::gamecpp::records::PhysicsStatus::of(sim_world).game_over && !l.state.ended {
        // the game's result: a last sample and the end line
        sample(owner, &mut l, world, time, &epochs, sim_world);
        l.write(&format!("EE-GAME {time} p0 end result=over\n"));
        l.state.ended = true;
        return;
    }
    if l.state.ended {
        return;
    }
    if time >= l.state.next_sample {
        sample(owner, &mut l, world, time, &epochs, sim_world);
        l.state.next_sample = time - time % EE_GAME_LOG_SAMPLE_MS + EE_GAME_LOG_SAMPLE_MS;
    }
}

fn chat_text(bytes: &[u8]) -> String {
    // CString::new used to reject the whole message on an interior NUL.
    if bytes.contains(&0) {
        return String::new();
    }
    String::from_utf8_lossy(bytes).replace(['\n', '\r'], " ")
}

/// Record an in-game chat message as a single line.
pub fn log_chat(world: &ee_sim::World, player: PlayerId, bytes: &[u8]) {
    message(world, player, "chat", bytes);
}

/// Local notes bypass cheats, the chat packet and scenario chat triggers.
pub(crate) fn playtest_note(world: &ee_sim::World, bytes: &[u8]) {
    let player = WorldView::from_world(world).and_then(|view| view.current_player_id()).unwrap_or(PlayerId::GAIA);
    message(world, player, "note", bytes);
}

fn message(world: &ee_sim::World, player: PlayerId, kind: &str, bytes: &[u8]) {
    let shared = &world.shared;
    if !shared.log.is_open() {
        return;
    }
    let text = chat_text(bytes);
    let time = crate::gamecpp::records::PhysicsStatus::of(world).game_ms as u32;
    shared.log.write(format!("EE-GAME {time} p{} {kind} text={text}\n", player.raw()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collection_totals_use_stock_order_and_survive_sampling() {
        use ee_sim::units::player_stats::{EeUnitsPlayerStats, Recording, Statistic};
        let mut stats = EeUnitsPlayerStats::default();
        assert_eq!(collected(&stats), [0; 5]);
        stats.set(Statistic::Gold, 19, 1, Recording::On);
        stats.set(Statistic::Stone, 7, 2, Recording::On);
        stats.set(Statistic::Food, 15, 3, Recording::On);
        assert_eq!(collected(&stats), [15, 0, 7, 19, 0]);
        stats.set(Statistic::Gold, 38, 4, Recording::On);
        assert_eq!(collected(&stats), [15, 0, 7, 38, 0]);
    }

    #[test]
    fn a_crash_report_quotes_no_chat_and_no_names() {
        for line in ["EE-GAME 30000 p1 sample epoch=2 pop=9", "EE-GAME 5 p2 epoch to=3", "EE-GAME 9 p0 end result=over"]
        {
            assert!(for_a_crash_report(line), "{line}");
        }
        for line in [
            "EE-GAME 5 p1 chat text=sample",
            "EE-GAME 5 p1 note text=my town",
            "EE-GAME 5 p1 civ name=Ann upgrades=1",
            "EE-GAME 0 p1 player name=Ann",
            "EE-GAME start map=Ann",
            "EE-AI 5 p2 sample text",
            "EE-RUST panic at a.rs:1: sample",
            "",
        ] {
            assert!(!for_a_crash_report(line), "{line}");
        }
    }

    #[test]
    fn field_counts_separate_empty_farms_from_foundations_and_other_food() {
        let mut fields = Fields::default();
        fields.observe(known::unit::B_GRANARY, 1, true);
        fields.observe(known::unit::B_GRANARY_IMPROVED, 2, false);
        fields.observe(known::unit::B_FARM, 3, true);
        fields.observe(known::unit::B_FARM, 4, false);
        fields.observe(known::unit::B_ROBOTIC_FARM, 5, true);
        fields.food_targets.extend([3, 3, 4, 8]);
        assert_eq!((fields.granaries, fields.farms.len(), fields.unfinished, fields.staffed()), (1, 2, 1, 1));
    }

    #[test]
    fn game_files_expand_each_lf_only_in_windows_text_mode() {
        for (crlf, expected) in [(false, b"a\nb\r\nc\0d\n".as_slice()), (true, b"a\r\nb\r\r\nc\0d\r\n".as_slice())] {
            let mut text = GameText { output: Vec::new(), crlf };
            text.write("a\nb\r\nc\0d\n").unwrap();
            assert_eq!(text.output, expected);
        }
    }

    #[test]
    fn chat_uses_the_clock_of_the_session_writing_the_line() {
        use ee_sim::units::physics_save::EeUnitsPhysicsSaved;
        let mut first = ee_sim::World::new();
        let mut other = ee_sim::World::new();
        first.install_legacy_physics(EeUnitsPhysicsSaved { game_time: 123, ..Default::default() });
        other.install_legacy_physics(EeUnitsPhysicsSaved { game_time: 456, ..Default::default() });
        let path = std::env::temp_dir().join(format!("ee-chat-{}.log", std::process::id()));
        let file = std::fs::File::create_new(&path).unwrap();
        start(&first.shared.log, file);
        log_chat(&other, PlayerId::new(1).unwrap(), b"elsewhere");
        log_chat(&first, PlayerId::new(2).unwrap(), b"here");
        first.shared.log.close();
        first.shared.log.sync();
        let line = std::fs::read_to_string(&path).unwrap();
        std::fs::remove_file(path).unwrap();
        assert_eq!(line.lines().collect::<Vec<_>>(), ["EE-GAME 123 p2 chat text=here"]);
    }

    #[test]
    fn chat_stays_on_one_line_and_preserves_the_legacy_text_rules() {
        assert_eq!(chat_text(b"hi\r\nthere\xff"), "hi  there�");
        assert_eq!(chat_text(b"bad\0input"), "");
    }

    #[test]
    fn the_file_name_uses_local_time() {
        let t = ee_base::plat_core::time::DateTime {
            year: 2026,
            month: 3,
            day: 9,
            hour: 7,
            minute: 5,
            second: 4,
            ..Default::default()
        };
        assert_eq!(file_name(&t), "game-20260309-070504");
    }

    #[test]
    fn games_of_the_same_second_write_to_logs_of_their_own() {
        let process = std::process::id();
        let folder = std::env::temp_dir().join(format!("ee_game_log_{process}"));
        std::fs::create_dir_all(&folder).unwrap();
        for text in ["one", "two", "three"] {
            create(folder.to_str().unwrap(), "game-20260309-070504").unwrap().1.write_all(text.as_bytes()).unwrap();
        }
        let read = |end: &str| std::fs::read_to_string(folder.join(format!("game-20260309-070504{end}.log"))).unwrap();
        let logs = [read(""), read(&format!("-{process}")), read(&format!("-{process}-2"))];
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(logs, ["one", "two", "three"]);
        assert!(create(folder.to_str().unwrap(), "game").is_err(), "without its folder");
    }

    #[test]
    fn narrow_words() {
        assert_eq!(narrow("Hard AI = x\n"), "Hard_AI___x_");
        assert_eq!(narrow(""), "-");
    }

    #[test]
    fn counts_by_kind_and_work() {
        let mut c = Counts::default();
        let citizen = Kind { category: EEUnitCategory::kUnitCategoryLandCitizen, land_building: false };
        let boat = Kind { category: EEUnitCategory::kUnitCategoryNavalCitizen, land_building: false };
        let house = Kind { category: EEUnitCategory::kUnitCategoryBuilding, land_building: true };
        let tower = Kind { category: EEUnitCategory::kUnitCategoryFortress, land_building: false };
        count(&mut c, citizen, true, false, None, || ResourceType::NONE);
        count(&mut c, citizen, true, false, Some(Some(EEUnitGoalKind::kGoalGather)), || ResourceType::WOOD);
        count(&mut c, boat, true, false, Some(Some(EEUnitGoalKind::kGoalGather)), || ResourceType::new(99));
        count(&mut c, citizen, true, false, Some(Some(EEUnitGoalKind::kGoalBuildRepair)), || ResourceType::NONE);
        count(&mut c, house, false, false, None, || ResourceType::NONE);
        count(&mut c, tower, true, true, None, || ResourceType::NONE);
        count(
            &mut c,
            Kind { category: EEUnitCategory::kUnitCategoryNaval, land_building: false },
            true,
            false,
            None,
            || ResourceType::NONE,
        );
        count(
            &mut c,
            Kind { category: EEUnitCategory::kUnitCategoryResource, land_building: false },
            true,
            false,
            None,
            || ResourceType::NONE,
        );
        assert_eq!(
            c,
            Counts {
                citizens: 4,
                boats: 1,
                idle: 1,
                builders: 1,
                army: 1,
                buildings: 2,
                unfinished: 1,
                towers: 1,
                gather: [1, 0, 0, 1, 0, 0, 0]
            }
        );
    }
}
