use super::*;

fn player(slot: u8) -> PlayerId {
    PlayerId::new(slot).unwrap()
}

fn handle(raw: usize) -> PlayerHandle {
    PlayerHandle::from_raw(raw).unwrap()
}

fn load() -> GameAction {
    GameAction::new(crate::commands::game_actions::ActionKind::ResetPlayers)
}

/// What the load thread or a text action asked its host for. Reads that change nothing are not recorded.
#[derive(Clone, Debug, PartialEq)]
enum Step {
    ReadLock,
    ReadUnlock,
    WriteLock,
    WriteUnlock,
    Player(PlayerId),
    AllMedia(PlayerHandle, bool),
    EpochMedia(PlayerHandle, u32, bool),
    ClassMedia(PlayerHandle, i32, bool),
    ClassButtons(PlayerHandle, i32, bool),
    TerrainMesh(usize, bool),
    Ghost(PlayerHandle, i32, bool),
    ReloadTech(PlayerHandle, bool),
    FlushPlacements,
    AddPending(PlayerHandle),
    RemoveKilled(PlayerHandle),
    ReleasePending(PlayerHandle),
    Progress(Vec<u8>),
    LeaveEditor,
    TestFromEditor,
    TestFromGame,
    PostEvent(usize),
    ShowLoaded(usize),
}
use Step::*;

/// The load thread's host: the classes that exist, the terrain and the player it answers with.
#[derive(Default)]
struct Loader {
    log: Vec<Step>,
    player: Option<PlayerHandle>,
    classes: Vec<(ClassId, PlacementClass)>,
    terrain: Option<TerrainMedia>,
    title_reads: usize,
}

impl LoadHost for Loader {
    fn reading<R>(&mut self, work: impl FnOnce(&mut Self) -> R) -> R {
        self.log.push(ReadLock);
        let result = work(self);
        self.log.push(ReadUnlock);
        result
    }
    fn writing<R>(&mut self, work: impl FnOnce(&mut Self) -> R) -> R {
        self.log.push(WriteLock);
        let result = work(self);
        self.log.push(WriteUnlock);
        result
    }
    fn player(&mut self, slot: PlayerId) -> Option<PlayerHandle> {
        self.log.push(Player(slot));
        self.player
    }
    fn class(&mut self, class: ClassId) -> Option<PlacementClass> {
        self.classes.iter().find(|(id, _)| *id == class).map(|(_, class)| *class)
    }
    fn terrain(&mut self, _: u32) -> Option<TerrainMedia> {
        self.terrain.clone()
    }
    fn has_map(&mut self) -> bool {
        true
    }
    fn epoch_titles(&mut self) -> ee_sim::tech::tech_ids::EpochTitles {
        self.title_reads += 1;
        ee_sim::tech::tech_ids::EpochTitles::sequential(15, 30145)
    }
    fn all_media(&mut self, player: PlayerHandle, load: bool) {
        self.log.push(AllMedia(player, load));
    }
    fn epoch_media(&mut self, player: PlayerHandle, epoch: u32, load: bool) {
        self.log.push(EpochMedia(player, epoch, load));
    }
    fn class_media(&mut self, player: PlayerHandle, class: i32, load: bool) {
        self.log.push(ClassMedia(player, class, load));
    }
    fn class_buttons(&mut self, player: PlayerHandle, class: i32, load: bool) {
        self.log.push(ClassButtons(player, class, load));
    }
    fn terrain_mesh(&mut self, terrain: usize, load: bool) {
        self.log.push(TerrainMesh(terrain, load));
    }
    fn make_ghost(&mut self, player: PlayerHandle, unit_type: i32, turned: bool) {
        self.log.push(Ghost(player, unit_type, turned));
    }
    fn reload_tech(&mut self, player: PlayerHandle, full: bool) {
        self.log.push(ReloadTech(player, full));
    }
    fn flush_placements(&mut self) {
        self.log.push(FlushPlacements);
    }
    fn add_pending_units(&mut self, player: PlayerHandle) {
        self.log.push(AddPending(player));
    }
    fn remove_killed_units(&mut self, player: PlayerHandle) {
        self.log.push(RemoveKilled(player));
    }
    fn release_pending_units(&mut self, player: PlayerHandle) {
        self.log.push(ReleasePending(player));
    }
    fn show_progress(&mut self, text: &[u8]) {
        self.log.push(Progress(text.to_vec()));
    }
    fn leave_editor(&mut self) {
        self.log.push(LeaveEditor);
    }
    fn test_from_editor(&mut self) {
        self.log.push(TestFromEditor);
    }
    fn test_from_game(&mut self) {
        self.log.push(TestFromGame);
    }
    fn post_event(&mut self, event: UiEvent) {
        self.log.push(PostEvent(event.number()));
    }
    fn show_loaded(&mut self, load: GameAction) {
        self.log.push(ShowLoaded(load.handle()));
    }
}

#[test]
fn c_format_is_sprintf_s() {
    use EeScreensSeltArg::*;
    assert_eq!(
        c_format(b"Loading (%s), for Player (%d)", &[Text(b"Archer"), Number(3)]),
        b"Loading (Archer), for Player (3)"
    );
    assert_eq!(c_format(b"%ld%%-%u %x", &[Number(-2), Number(-1)]), b"-2%-4294967295 %x");
    assert_eq!(c_format(b"no args %s", &[]), b"no args ");
    assert_eq!(c_format(b"tail %", &[]), b"tail %");
}

#[test]
fn header_version_reads_the_braces() {
    assert_eq!(header_version(b"{Version_1}\n"), Some(1));
    assert_eq!(header_version(b"junk {Version_12}x"), Some(12));
    assert_eq!(header_version(b"{Version_-1}"), Some(u32::MAX));
    assert_eq!(header_version(b"{Version_1"), None);
    assert_eq!(header_version(b"Version_1}"), None);
}

#[test]
fn quit_cancels_late_barriers_and_releases_unprocessed_references() {
    for stop in [LoadJob::Quit, LoadJob::TestFromEditor, LoadJob::TestFromGame] {
        let inbox = Inbox::new();
        let t = inbox.id();
        let event = UiEvent::numbered(41);
        let load = load();
        let held = load.handle();
        for job in [stop, LoadJob::PostEvent(event.clone()), LoadJob::ShowLoaded(load)] {
            queue::send(t, Command::Job(job)).unwrap();
        }
        let (reply, wait) = std::sync::mpsc::channel();
        queue::send(t, Command::Barrier(reply)).unwrap();
        let mut h = Loader::default();
        main(&mut h, inbox);
        assert_eq!(event.holders(), 1);
        assert!(crate::gamecpp::game_actions_cpp_host::with_fields(held, |_| ()).is_none(), "still held");
        assert_eq!(h.log.len(), 1, "only the job that stops it runs: {:?}", h.log);
        assert_eq!(wait.try_recv(), Err(std::sync::mpsc::TryRecvError::Disconnected));
    }
}

/// Each call of the host takes the world's write lock. When the thread slept in one, the graphics thread got no frame
/// in and the editor's screen stood still.
#[test]
fn worker_leaves_the_world_alone_between_jobs() {
    let inbox = Inbox::new();
    let id = inbox.id();
    let worker = std::thread::spawn(move || {
        let mut h = Loader::default();
        main(&mut h, inbox);
        h.log
    });
    // both barriers are answered, with idle rounds between them
    for _ in 0..2 {
        let (reply, wait) = std::sync::mpsc::channel();
        queue::send(id, Command::Barrier(reply)).unwrap();
        wait.recv().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    queue::send(id, Command::Job(LoadJob::Quit)).unwrap();
    assert_eq!(worker.join().unwrap(), [LeaveEditor]);
}

#[test]
fn the_jobs_dispatch() {
    let mut h = Loader::default();
    let load = load();
    let held = load.handle();
    for job in [
        LoadJob::Quit,
        LoadJob::PostEvent(UiEvent::numbered(44)),
        LoadJob::ShowLoaded(load),
        LoadJob::TestFromEditor,
        LoadJob::TestFromGame,
    ] {
        run_job(&mut h, job);
    }
    assert_eq!(h.log, [LeaveEditor, PostEvent(44), ShowLoaded(held), TestFromEditor, TestFromGame,]);
}

#[test]
fn loading_epochs_shows_each_title() {
    let mut h = Loader { player: Some(handle(77)), ..Default::default() };
    run_job(&mut h, LoadJob::LoadEpochs { player: player(2), count: 2 });
    assert_eq!(h.title_reads, 1);
    let format = resource_string(EE_SCREENS_SELTX_IDS_LOADING_EPOCH_FOR_PLAYER).unwrap();
    assert!(format.windows(2).any(|w| w == b"%s"));
    let line = |epoch: i64| {
        let title = resource_string(30145 + epoch).unwrap();
        Progress(c_format(format, &[EeScreensSeltArg::Text(title), EeScreensSeltArg::Number(2)]))
    };
    assert_eq!(
        h.log,
        [
            ReadLock,
            Player(player(2)),
            ReadUnlock,
            line(0),
            AllMedia(handle(77), true),
            line(0),
            EpochMedia(handle(77), 0, true),
            line(1),
            EpochMedia(handle(77), 1, true),
            Progress(Vec::new()),
        ]
    );
}

#[test]
fn a_terrain_loads_and_unloads_its_classes() {
    let class = PlacementClass::default();
    let mut h = Loader {
        player: Some(handle(10)),
        classes: vec![(ClassId::new(5), class), (ClassId::new(7), class)],
        ..Default::default()
    };
    // no terrain: nothing past the reads
    run_job(&mut h, LoadJob::LoadTerrain(3));
    assert_eq!(h.log, [Player(player(0))]);
    h.log.clear();
    // class 6 does not exist
    h.terrain = Some(TerrainMedia { terrain: 20, name_id: 0, classes: [5, 6, 5, 7].into() });
    run_job(&mut h, LoadJob::LoadTerrain(3));
    assert!(matches!(h.log.remove(1), Progress(text) if !text.is_empty()));
    let media = |load| {
        [5, 5, 7]
            .into_iter()
            .flat_map(move |class| [ClassMedia(handle(10), class, load), ClassButtons(handle(10), class, load)])
    };
    let mut want = vec![Player(player(0)), TerrainMesh(20, true)];
    want.extend(media(true));
    want.push(Progress(Vec::new()));
    assert_eq!(h.log, want);
    h.log.clear();
    run_job(&mut h, LoadJob::UnloadTerrain(3));
    let mut want = vec![Player(player(0)), TerrainMesh(20, false)];
    want.extend(media(false));
    assert_eq!(h.log, want);
}

#[test]
fn a_ghost_is_made_between_loading_and_unloading_its_media() {
    let mut class = PlacementClass { unit_type: 12, ..Default::default() };
    let mut h = Loader { player: Some(handle(10)), classes: vec![(ClassId::new(4), class)], ..Default::default() };
    run_job(&mut h, LoadJob::Ghost { class: ClassId::new(4), player: player(1) });
    assert!(matches!(h.log.remove(3), Progress(text) if text.ends_with(b"(1)")));
    assert_eq!(
        h.log,
        [
            ReadLock,
            Player(player(1)),
            ReadUnlock,
            ClassMedia(handle(10), 12, true),
            Ghost(handle(10), 12, true),
            ClassMedia(handle(10), 12, false),
            Progress(Vec::new()),
        ]
    );
    // a land building is not turned
    class.land_building = true;
    h.classes = vec![(ClassId::new(4), class)];
    h.log.clear();
    run_job(&mut h, LoadJob::Ghost { class: ClassId::new(4), player: player(1) });
    assert!(h.log.contains(&Ghost(handle(10), 12, false)));
    // a missing class: nothing after the unlock
    h.log.clear();
    run_job(&mut h, LoadJob::Ghost { class: ClassId::new(9), player: player(1) });
    assert_eq!(h.log, [ReadLock, Player(player(1)), ReadUnlock]);
}

#[test]
fn a_tech_reload_settles_the_units_under_one_lock() {
    let mut h = Loader { player: Some(handle(10)), ..Default::default() };
    run_job(&mut h, LoadJob::ReloadTech { player: player(2), full: true });
    assert_eq!(
        h.log,
        [
            WriteLock,
            Player(player(2)),
            ReloadTech(handle(10), true),
            FlushPlacements,
            AddPending(handle(10)),
            RemoveKilled(handle(10)),
            ReleasePending(handle(10)),
            WriteUnlock,
        ]
    );
    h.log.clear();
    run_job(&mut h, LoadJob::UnloadEpochs { player: player(2), count: 3 });
    assert_eq!(h.log[..4], [ReadLock, Player(player(2)), ReadUnlock, AllMedia(handle(10), false)]);
    assert_eq!(
        h.log[4..],
        [EpochMedia(handle(10), 0, false), EpochMedia(handle(10), 1, false), EpochMedia(handle(10), 2, false)]
    );
}

#[derive(Clone, Debug, PartialEq)]
enum Text {
    New(Vec<u8>),
    Delete,
    Open(OpenMode),
    Close,
    WriteHeader,
    Export,
    Import(u32, bool),
    SetExportName,
    StoreGroup,
    ResumeGroup,
    Message(Vec<u8>),
    Post(Localization),
    Ask(Localization, Vec<u8>),
}

/// The text actions' host. Everything succeeds unless it is in `fails`.
#[derive(Default)]
struct Files {
    log: Vec<Text>,
    name: Vec<u8>,
    line: Option<Vec<u8>>,
    errors: Vec<Vec<u8>>,
    new_name: bool,
    fails: Vec<Text>,
}

impl Files {
    fn step(&mut self, step: Text) -> bool {
        let ok = !self.fails.contains(&step);
        self.log.push(step);
        ok
    }
}

impl TextHost for Files {
    fn typed_name(&mut self, form: Option<FormKey>) -> Vec<u8> {
        assert_eq!(form, FormKey::from_word(9));
        self.name.clone()
    }
    fn new_file(&mut self, name: &[u8]) -> FileHandle {
        self.step(Text::New(name.to_vec()));
        FileHandle::from_raw(60)
    }
    fn delete_file(&mut self, file: FileHandle) {
        assert_eq!(file.raw(), 60);
        self.step(Text::Delete);
    }
    fn open(&mut self, _: FileHandle, mode: OpenMode) -> bool {
        self.step(Text::Open(mode))
    }
    fn close(&mut self, _: FileHandle) {
        self.step(Text::Close);
    }
    fn read_line(&mut self, _: FileHandle) -> Option<Vec<u8>> {
        self.line.clone()
    }
    fn write_header(&mut self, _: FileHandle) -> bool {
        self.step(Text::WriteHeader)
    }
    fn export_text(&mut self, _: FileHandle) -> bool {
        self.step(Text::Export)
    }
    fn import_text(&mut self, _: FileHandle, version: u32, validate: bool) -> bool {
        self.step(Text::Import(version, validate))
    }
    fn import_errors(&mut self) -> Vec<Vec<u8>> {
        self.errors.clone()
    }
    fn is_new_export_name(&mut self, _: FileHandle) -> bool {
        self.new_name
    }
    fn set_export_name(&mut self, _: FileHandle) {
        self.step(Text::SetExportName);
    }
    fn store_group(&mut self) {
        self.step(Text::StoreGroup);
    }
    fn resume_group(&mut self) {
        self.step(Text::ResumeGroup);
    }
    fn message(&mut self, text: &[u8]) {
        self.step(Text::Message(text.to_vec()));
    }
    fn post(&mut self, job: Localization) {
        self.step(Text::Post(job));
    }
    fn ask(&mut self, job: Localization, question: &[u8]) {
        self.step(Text::Ask(job, question.to_vec()));
    }
}

fn camp() -> Vec<u8> {
    b"camp.lcl".to_vec()
}

fn message(id: i64) -> Text {
    Text::Message(resource_string(id).unwrap().to_vec())
}

/// A job's steps between making its file and deleting it.
fn job_steps(h: &mut Files, job: Localization) -> Vec<Text> {
    h.log.clear();
    job.run(h);
    assert_eq!((h.log.first(), h.log.last()), (Some(&Text::New(camp())), Some(&Text::Delete)));
    h.log[1..h.log.len() - 1].to_vec()
}

#[test]
fn export_reports_success_or_error() {
    let mut h = Files { new_name: true, ..Default::default() };
    let ok = resource_string(EE_SCREENS_SELTX_IDS_FILE_EXPORTED_SUCCESSFULLY).unwrap();
    let changed = resource_string(EE_SCREENS_SELTX_IDS_EXPORTED_FILE_NAME_HAS_CHANGED).unwrap();
    assert_eq!(
        job_steps(&mut h, Localization::Export(camp())),
        [
            Text::Open(OpenMode::Write),
            Text::StoreGroup,
            Text::WriteHeader,
            Text::Export,
            Text::SetExportName,
            Text::Message([ok, b"\n", changed].concat()),
            Text::Close,
        ]
    );
    let error = || message(EE_SCREENS_SELTX_IDS_FILE_ERROR);
    h.fails = vec![Text::Export];
    let steps = job_steps(&mut h, Localization::Export(camp()));
    assert!(steps.ends_with(&[Text::Export, error(), Text::Close]));
    // A failed header closes the open stream and skips the body.
    h.fails = vec![Text::WriteHeader];
    let steps = job_steps(&mut h, Localization::Export(camp()));
    assert!(steps.ends_with(&[Text::WriteHeader, Text::Close, error()]));
    // a failed open: the file error, no close
    h.fails = vec![Text::Open(OpenMode::Write)];
    let steps = job_steps(&mut h, Localization::Export(camp()));
    assert_eq!(steps, [Text::Open(OpenMode::Write), error()]);
}

#[test]
fn the_clicks_check_the_file_first() {
    // no name: the message, no file
    let mut h = Files::default();
    export_event(&mut h, FormKey::from_word(9));
    assert_eq!(h.log, [message(EE_SCREENS_SELTX_IDS_YOU_MUST_ENTER_FILE_NAME_BEFORE)]);
    // a new file: posted at once
    let mut h = Files { name: b"camp".to_vec(), fails: vec![Text::Open(OpenMode::Read)], ..Default::default() };
    export_event(&mut h, FormKey::from_word(9));
    let export = Localization::Export(camp());
    assert_eq!(h.log, [Text::New(camp()), Text::Open(OpenMode::Read), Text::Post(export.clone()), Text::Delete]);
    // a missing file cannot be imported
    h.log.clear();
    import_event(&mut h, FormKey::from_word(9));
    assert_eq!(h.log[2..], [message(EE_SCREENS_SELTX_IDS_FILE_NAME_NOT_FOUND), Text::Delete]);
    // an existing one asks, and the job keeps the name the question was about
    h.fails.clear();
    h.log.clear();
    export_event(&mut h, FormKey::from_word(9));
    let question = resource_string(EE_SCREENS_SELTX_IDS_REPLACE_FILE_ON_DISK).unwrap().to_vec();
    assert_eq!(h.log[2..], [Text::Close, Text::Ask(export, question), Text::Delete]);
    h.log.clear();
    import_event(&mut h, FormKey::from_word(9));
    let question = resource_string(EE_SCREENS_SELTX_IDS_IMPORTING_FILE_REPLACES_ALL_TEXT).unwrap().to_vec();
    let import = Localization::Import { file: camp(), validate: true };
    assert_eq!(h.log[2..], [Text::Ask(import, question), Text::Close, Text::Delete]);
}

#[test]
fn import_checks_the_version() {
    let job = |validate| Localization::Import { file: camp(), validate };
    let mut h = Files { line: Some(b"{Version_1}\n".to_vec()), ..Default::default() };
    assert_eq!(
        job_steps(&mut h, job(true)),
        [
            Text::Open(OpenMode::Read),
            Text::Import(1, true),
            message(EE_SCREENS_SELTX_IDS_FILE_IMPORTED_SUCCESSFULLY),
            Text::ResumeGroup,
            Text::Close,
        ]
    );
    // a validation run with errors: the question with the whole error list
    let error = "\u{e9}chec\0\u{30a8}\u{30e9}\u{30fc}".repeat(80).into_bytes();
    h.errors = vec![error.clone(), b"line 2".to_vec()];
    h.fails = vec![Text::Import(1, true), Text::Import(1, false)];
    let head = resource_string(EE_SCREENS_SELTX_IDS_FOLLOWING_ERRORS_OCCURRED_WHILE_IMPORTING).unwrap();
    let list = [head, b"\n\n", &error, b"\n\nline 2\n\n"].concat();
    let steps = job_steps(&mut h, job(true));
    assert_eq!(steps[2..], [Text::Ask(job(false), list), Text::ResumeGroup, Text::Close]);
    // the retry does not validate and offers no other retry
    let steps = job_steps(&mut h, job(false));
    assert_eq!(steps[1..], [Text::Import(1, false), Text::ResumeGroup, Text::Close]);
    // a newer version or no line: the invalid version message after the close
    for line in [Some(b"{Version_2}".to_vec()), None] {
        h.line = line;
        let steps = job_steps(&mut h, job(true));
        assert_eq!(steps[1..], [Text::Close, message(EE_SCREENS_SELTX_IDS_LCL_FILE_HAS_INVALID_VERSION)]);
    }
}

#[test]
fn land_building_accepts_fortresses_and_excludes_naval_and_space_buildings() {
    for category in 0..=255 {
        assert_eq!(is_land_building(category), matches!(category, 2 | 0x13 | 0x18 | 0x19 | 0x1d | 0x1e));
    }
    assert!(!is_land_building(u32::MAX));
}
