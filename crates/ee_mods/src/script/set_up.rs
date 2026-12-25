//! The state that a script runs in: its global `ee`, its limits, and what is taken away.

use super::*;

/// Runs a file of the running mod's folder, unless it has run; an error of the script's when it cannot.
pub(super) fn run_file(l: Context<'_>, name: &[u8]) {
    let mut chunk = c"";
    let source = answer(l, |s| {
        s.first_run_only()?;
        let name = String::from_utf8_lossy(name).replace('\\', "/");
        if !s.files_ran.insert(name.to_ascii_lowercase()) {
            return Ok(Out::Nil);
        }
        let text = s.source(&name);
        chunk = raised(l, &format!("@{}/{name}", s.running().folder));
        text.map(|t| Out::Value(Value::Text(t))).ok_or_else(|| format!("the mod has no file \"{name}\""))
    });
    match source {
        Ok(Flat::Text(source)) => {
            let source = source.strip_prefix(b"\xef\xbb\xbf").unwrap_or(source);
            if l.load_buffer_text(source, chunk) != LUA_OK {
                l.error();
            }
            l.call(0, 0);
        }
        Ok(_) => {}
        Err(message) => {
            l.error_msg(message);
        }
    }
}

pub(super) struct Budget;

impl Callback for Budget {
    fn invoke(l: Context<'_>) -> i32 {
        Budget::charge(l, HOOK_STEP as u64);
        0
    }
}

impl ee_lua::limits::Meter for Budget {
    fn charge(l: Context<'_>, instructions: u64) {
        let over = l.with_lent_job::<Lent, _>(|job| {
            let mut s = job.session.borrow_mut();
            s.instructions += instructions;
            s.instructions > if s.cause.is_some() { HANDLER_LIMIT } else { INSTRUCTION_LIMIT }
        });
        if over {
            // (at every instruction from here on, so that no pcall of the script's goes on after it)
            l.set_hook(Some(Hook::new::<Budget>()), LUA_MASKCOUNT, 1);
            l.error_msg(c"the mod's script does not end: it was stopped");
        }
    }
}

struct Sort;

impl Callback for Sort {
    fn invoke(l: Context<'_>) -> i32 {
        ee_lua::sort::table_sort(l)
    }
}

// ---- the state

fn set_function(l: Context<'_>, name: &CStr, f: Function) {
    l.push_cfunction(f);
    l.set_field(-2, name);
}

fn set_nil(l: Context<'_>, name: &CStr) {
    l.push_nil();
    l.set_field(-2, name);
}

/// The state a mod's scripts run in: the libraries they may have, `ee` and the kinds' words.
fn set_up(l: Context<'_>) {
    for (name, open) in [
        (c"_G", Function::BASE),
        (c"table", Function::TABLE),
        (c"string", Function::STRING),
        (c"math", Function::MATH),
        (c"utf8", Function::UTF8),
    ] {
        l.requiref(name, open, true);
        l.pop(1);
    }
    let call = c"__call";
    let (get, set) = (c"__index", c"__newindex");
    let metatables: [(&CStr, &[(&CStr, Function)]); 11] = [
        (c"ee.kind", &[(call, function::<KindCall>()), (get, Function::new::<KindGet>())]),
        (
            c"ee.unmade",
            &[(call, function::<UnmadeCall>()), (get, function::<UnmadeUse>()), (set, function::<UnmadeUse>())],
        ),
        (c"ee.row", &[(call, function::<RowCall>()), (get, function::<RowGet>()), (set, function::<RowSet>())]),
        (
            c"ee.list",
            &[
                (get, Function::new::<TableListMember>()),
                (set, function::<ListSet>()),
                (c"__len", function::<ListLen>()),
            ],
        ),
        (
            c"ee.rule",
            &[
                (call, function::<RuleCall>()),
                (get, Function::new::<ListMember<RuleGet, RuleAppend, RuleRemove>>()),
                (set, function::<RuleSet>()),
                (c"__len", function::<RuleLen>()),
            ],
        ),
        (c"ee.civilization", &[(c"tag", function::<CivilizationTagged>())]),
        (
            c"ee.civilization_tag",
            &[
                (c"replace_unit", function::<TagReplaceUnit>()),
                (c"look_of", function::<TagLookOf>()),
                (c"texture_layer", function::<TagLayer>()),
                (c"retexture", function::<TagRetexture>()),
            ],
        ),
        (c"ee.builder_category", &[(c"power", function::<BuilderPower>())]),
        (c"ee.player", &[(get, ops::PLAYER_GET)]),
        (c"ee.properties", &[(call, ops::DECLARE), (get, ops::PROPERTIES_GET), (set, ops::PROPERTIES_SET)]),
        (c"ee.property_owner", &[(get, ops::PROPERTY_GET), (set, ops::PROPERTY_SET)]),
    ];
    for (name, functions) in metatables {
        l.new_table();
        for (key, f) in functions {
            set_function(l, key, *f);
        }
        // (a handle whose functions are its metatable's own)
        if matches!(name.to_bytes(), b"ee.civilization" | b"ee.civilization_tag" | b"ee.builder_category") {
            l.push_value(-1);
            l.set_field(-2, get);
        }
        l.push_boolean(false);
        l.set_field(-2, c"__metatable");
        l.set_field(LUA_REGISTRYINDEX, name);
    }

    l.push_global_table();
    for name in [c"dofile", c"loadfile", c"load", c"collectgarbage"] {
        set_nil(l, name);
    }
    set_function(l, c"print", Function::new::<Log>());
    l.get_field(-1, c"math");
    set_nil(l, c"random");
    set_nil(l, c"randomseed");
    for (name, f) in ops::MATH {
        set_function(l, name, f);
    }
    l.pop(1);
    l.get_field(-1, c"table");
    set_function(l, c"sort", Function::new::<Sort>());
    l.pop(1);
    ee_lua::limits::limit_library::<Budget>(l);
    for (i, kind) in KINDS.iter().enumerate() {
        l.push_bytes(kind.word.as_bytes());
        push_handle(l, Handle::Kind(KindId(i)));
        l.raw_set(-3);
    }

    l.new_table();
    set_function(l, c"log", Function::new::<Log>());
    set_function(l, c"include", Function::new::<Include>());
    set_function(l, c"text", function::<Text>());
    set_function(l, c"setting", function::<Setting>());
    set_function(l, c"upgrade_line", function::<UpgradeLine>());
    set_function(l, c"civilization", function::<Civilization>());
    set_function(l, c"has_civilization", function::<HasCivilization>());
    set_function(l, c"add_civilization", function::<AddCivilization>());
    set_function(l, c"leave_out_maps", function::<LeaveOutMaps>());
    set_function(l, c"map_size", function::<MapSize>());
    push_handle(l, Handle::Rule(0));
    l.set_field(-2, c"rules");
    set_function(l, c"civilization_tag", function::<CivilizationTag>());
    set_function(l, c"trait", function::<Trait>());
    set_function(l, c"texture_layer", function::<TextureLayer>());
    set_function(l, c"retexture", function::<Retexture>());
    set_function(l, c"camera_shape", function::<CameraShape>());
    set_function(l, c"on", ops::ON);
    set_function(l, c"command", ops::COMMAND);
    set_function(l, c"player", ops::PLAYER);
    l.new_table();
    for of in PropertyOf::ALL {
        l.push_bytes(of.word().as_bytes());
        push_handle(l, Handle::Properties(of));
        l.raw_set(-3);
    }
    l.set_field(-2, c"properties");
    l.new_table();
    l.new_table();
    set_function(l, get, ops::GAME_GET);
    l.set_metatable(-2);
    l.set_field(-2, c"game");
    l.new_table();
    for (key, part) in [(c"id", 0), (c"name", 1), (c"version", 2), (c"folder", 3)] {
        let text = answer(l, |s| {
            let m = s.running();
            let text = [&m.id, &m.name, &m.version, &m.folder][part].clone();
            Ok(Out::Value(Value::Text(text.into_bytes())))
        });
        push(l, text.unwrap_or(Flat::Nil));
        l.set_field(-2, key);
    }
    set_function(l, c"use", function::<ModUse>());
    l.set_field(-2, c"mod");
    l.new_table();
    set_function(l, c"get", machine::STORE_GET);
    set_function(l, c"set", machine::STORE_SET);
    l.set_field(-2, c"store");
    l.new_table();
    set_function(l, c"statistics", machine::SOUND_STATISTICS);
    l.set_field(-2, c"sound");
    l.new_table();
    for (name, f) in crate::ui::ops::FUNCTIONS.into_iter().chain(editor::FUNCTIONS) {
        set_function(l, name, f);
    }
    l.new_table();
    set_function(l, get, Function::new::<Member<NoScreenMember>>());
    l.set_metatable(-2);
    l.set_field(-2, c"ui");
    l.new_table();
    set_function(l, c"active", function::<ModsActive>());
    l.set_field(-2, c"mods");
    editor::set_up_actions(l);
    l.new_table();
    set_function(l, c"category", function::<CivBuilderCategory>());
    l.set_field(-2, c"civ_builder");
    l.new_table();
    set_function(l, c"add", function::<EpochAdd>());
    l.new_table();
    set_function(l, get, function::<EpochFind>());
    l.set_metatable(-2);
    l.set_field(-2, c"epochs");
    l.new_table();
    set_function(l, get, Function::new::<Member<NoMember>>());
    l.set_metatable(-2);
    l.set_field(-2, c"ee");

    // a word written wrong is an error, never a nil that a block drops without a word
    l.new_table();
    set_function(l, get, function::<NoGlobal>());
    l.set_metatable(-2);
    l.pop(1);
}

/// `ee.<name>` that `ee` does not hold: an error, or a value that takes every use and does nothing.
struct Member<Missing>(PhantomData<Missing>);

impl<Missing: Op> Callback for Member<Missing> {
    fn invoke(l: Context<'_>) -> i32 {
        const NOTHING: &[u8] = b"local s, set = {}, ...
            return set(s, { __index = function() return s end, __call = function() return s end,
                            __newindex = function() end })";
        if let Err(message) = answer(l, |s| Missing::run(s, &Args::read(l))) {
            return l.error_msg(message);
        }
        if l.load_buffer_text(NOTHING, c"=ee") != LUA_OK {
            return l.error();
        }
        l.push_global_table();
        l.get_field(-1, c"setmetatable");
        l.insert(-2);
        l.pop(1);
        l.call(1, 1);
        1
    }
}

/// The mod's Lua files, in one order on every machine. The Data and Config folders hold the game's kind of files.
pub(super) fn scripts(folder: &Path) -> Vec<String> {
    fn walk(folder: &Path, inside: &str, files: &mut Vec<String>) {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            let Ok(name) = entry.file_name().into_string() else { continue };
            let lower = name.to_ascii_lowercase();
            if name.starts_with('.') || (inside.is_empty() && matches!(lower.as_str(), "data" | "config")) {
                continue;
            }
            if entry.path().is_dir() {
                walk(&entry.path(), &format!("{inside}{name}/"), files);
            } else if lower.ends_with(".lua") {
                files.push(format!("{inside}{name}"));
            }
        }
    }
    let mut files = Vec::new();
    walk(folder, "", &mut files);
    files.sort_by_key(|f| f.to_ascii_lowercase());
    files
}

/// (in the protected call) sets the state up and runs the mod's main.lua, or every Lua file of it when it has none.
pub(super) struct RunAll;

impl Callback for RunAll {
    fn invoke(l: Context<'_>) -> i32 {
        set_up(l);
        let files = l.with_lent_job::<Lent, _>(|job| {
            let files = job.session.borrow().first_files();
            l.copy_bytes(files.join("\n").as_bytes())
        });
        for name in files.split(|&b| b == b'\n').filter(|name| !name.is_empty()) {
            run_file(l, name);
        }
        freeze(l);
        0
    }
}

/// Closes the globals once the scripts have run: the handlers read them, and a name that one of them sets is an error.
/// What a global held would be in no saved game.
fn freeze(l: Context<'_>) {
    l.push_global_table();
    l.new_table();
    l.push_nil();
    while l.next(-3) {
        l.push_value(-2);
        l.push_value(-2);
        l.raw_set(-5);
        l.pop(1);
        // (a name that is there may be taken out on the way)
        l.push_value(-1);
        l.push_nil();
        l.raw_set(-5);
    }
    // the hidden table takes the globals' metatable, and the globals read through it
    if l.get_metatable(-2) {
        l.set_metatable(-2);
    }
    l.new_table();
    l.insert(-2);
    l.set_field(-2, c"__index");
    set_function(l, c"__newindex", function::<FrozenGlobal>());
    l.push_boolean(false);
    l.set_field(-2, c"__metatable");
    l.set_metatable(-2);
    l.pop(1);
}
