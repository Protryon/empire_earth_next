//! TEST ONLY: the scripted scenario editor's digests (was EESimEditor.cpp's): the save's chunks and a saved file's, the
//! world's, the scenario lists' state and texts, the area screen, the trigger screens' controls, the form's controls,
//! the players, the terrain tab, the tech lists, the form's own state, the trigger-only save's report, the open trigger
//! and object. Each reads the objects through the editor host ([`super::sed_host`]); the lines and their formats are
//! those of the C++ game.

use crate::gamecpp as gc;
use ee_base::string_ids;

use ee_sim::scenario::lists::{self, ScenarioElementKind};

use super::digest::{hex, Hash};
use super::sed_host::{self as x, num};
use ee_render::cformat::format_g;
use ee_sim::scenario::fields::{EeScenarioConditionFields, EeScenarioEffectFields};
use ee_sim::scenario::kinds::Join;
use ee_sim::scenario::trigger_members::{TriggerEffect, TriggerList};

use crate::civilization::profile::Text;
use crate::editor::editor_players::{options::GameOptions, SliderField};
use crate::editor::editor_records::{Fields, RecordText};
use crate::editor::editor_tsubs::TriggerSubScreen;
use ee_sim::ids::{PlayerHandle, ScenarioElementId, ScenarioManagerId};
use ee_sim::scenario::store::ScenarioStore;

fn fields(
    owner: &'static crate::sim_world::WorldCell,
    element: ScenarioElementId,
    sim_world: &ee_sim::World,
) -> Fields {
    Fields::read(owner, element, sim_world).expect("live element")
}

/// The save's chunks that differ by run though the editor writes none of them: the checksum (1, over the players),
/// the players (5: per player a few words the computer players' AI thread and timers write), the multiplayer helper
/// (8: the server's times) and the environment manager (12: one byte of its state).
pub fn chunk_by_run(tag: i64) -> bool {
    matches!(tag, 1 | 5 | 8 | 12)
}

/// A chunk's line after "chunk ": its tag, its result, its length and hash (or "differs by run").
pub fn chunk_text(tag: i64, result: i64, data: &[u8]) -> String {
    if chunk_by_run(tag) {
        return format!("{tag} result={result} (differs by run)");
    }
    let mut hash = Hash::default();
    hash.bytes(data);
    format!("{tag} result={result} bytes={} {}", data.len(), hex(hash.value))
}

/// `%g` of a float (the C++ passed every float to printf as a double).
pub fn g(v: f32) -> String {
    format_g(v as f64)
}

/// `std::to_string(float)`: `%f`.
pub fn f6(v: f32) -> String {
    format!("{:.6}", v as f64)
}

/// A rectangle's four sides as "%g,%g,%g,%g" (left, top, right, bottom).
pub fn rect_text(r: [f32; 4]) -> String {
    format!("{},{},{},{}", g(r[0]), g(r[1]), g(r[2]), g(r[3]))
}

const EDITOR_YELLOW: [f32; 3] = [254.0 / 255.0, 247.0 / 255.0, 32.0 / 255.0];

/// `Colour`: "%g,%g,%g".
pub fn colour(c: [f32; 3]) -> String {
    format!("{},{},{}", g(c[0]), g(c[1]), g(c[2]))
}

/// A line count's selection: the index, or "none".
fn selection_text(s: Option<u32>) -> String {
    s.map_or_else(|| "none".to_string(), |v| v.to_string())
}

// ------------------------------------------------------------------------------------------------ the save

/// The save's body: the game's save chunks (each written as WriteSaveGameChunks writes it) -> one line per chunk:
/// its tag, length and hash. The header (the date, the time) is not written.
pub fn save_digest(owner: &crate::sim_world::WorldCell, out: &mut Vec<String>, sim_world: &mut ee_sim::World) {
    let version = ee_sim::save_versions::SaveVersion::CURRENT;
    for persistent in gc::persist_save::build_chunks(owner, sim_world) {
        let mut chunk = gc::persist_save::Chunk::new();
        let mut file = gc::persistent::MemFile::new(0x400, 1000);
        let result = chunk.write_persistent(&persistent, version, file.file(), sim_world);
        let result = i64::from(ee_base::fs::status_code(&result));
        out.push(format!("  chunk {}", chunk_text(i64::from(persistent.tag()), result, &file.contents())));
        persistent.release(sim_world);
    }
}

/// A saved file's chunks: the file read whole, its header loaded, then each chunk as written (tags in the order of
/// the save's list).
pub fn file_digest(
    owner: &crate::sim_world::WorldCell,
    name: &str,
    out: &mut Vec<String>,
    sim_world: &mut ee_sim::World,
) {
    let mut spec = x::scenario_spec(name);
    if spec.0.open(ee_base::lle_enums::FileAccess::Read).is_err() {
        out.push("  missing".into());
        return;
    }
    let mut file = gc::persistent::MemFile::new(1000, 1);
    let mut header = gc::persist_parts::Header::new(sim_world);
    let result = file.load(ee_base::fs::GameFile::of_temp(&mut spec));
    drop(spec);
    if result.and_then(|()| gc::persist_parts::load_save_header(&mut header, &mut file, sim_world)).is_err() {
        out.push("  unreadable".into());
        return;
    }
    let length = file.contents().len() as u32;
    let position = |file: &mut gc::persistent::MemFile| file.file().position().unwrap_or(0);
    for persistent in gc::persist_save::build_chunks(owner, sim_world) {
        let start = position(&mut file);
        let mut chunk = gc::persist_save::Chunk::new();
        let read = if (start as u32) < length {
            i64::from(ee_base::fs::status_code(&chunk.load_from_file(file.file())))
        } else {
            9
        };
        let end = position(&mut file);
        let contents = file.contents();
        let data = contents.get(start as usize..end as usize).unwrap_or_default();
        out.push(format!("  chunk {}", chunk_text(i64::from(persistent.tag()), read, data)));
        persistent.release(sim_world);
    }
    let end = position(&mut file);
    out.push(format!("  rest {}", length.wrapping_sub(end as u32)));
}

/// Preserve the position of a deleted unit in the script's selection line.
pub fn selection_line(sim_world: &ee_sim::World) -> String {
    let mut line = String::from("  selection");
    for unit in x::selected_units(sim_world) {
        line.push_str(&format!(" {}", gc::unit_id(unit, sim_world) as u32));
    }
    line
}

/// The world as the editor left it: the map's tiles and mesh, every player's units, the editor's selection and paint
/// area, the save's body. Under the world's write lock (a step).
pub fn digest(owner: &crate::sim_world::WorldCell, label: &str, out: &mut Vec<String>, sim_world: &mut ee_sim::World) {
    out.push(format!("digest {label}"));
    if !crate::sim_world::WorldScope::borrowed(sim_world, None)
        .apply(|scope| super::digest::world_digest(scope.token(), out))
    {
        return;
    }
    out.push(selection_line(sim_world));
    out.push(format!("  paint area {}", rect_text(x::editor_snapshot().brush.rect)));
    save_digest(owner, out, sim_world);
}

// ------------------------------------------------------------------------------------------------ the scenario lists

/// The scenario manager's list in `kind` (triggers, conditions, effects, pending effects, objects, areas): its
/// elements.
fn sm_list(list: ScenarioElementKind, sim_world: &ee_sim::World) -> &[ScenarioElementId] {
    x::manager(sim_world).map_or(&[], |manager| manager.lists.list(list))
}

/// Script setup has no UI callbacks. Resolve the typed lists once, then
/// finish all related edits before producing output or calling the form.
enum Setup {
    Text,
    Fill,
    Report,
}
impl Setup {
    fn run(self, sim_world: &mut ee_sim::World) {
        let Some(manager) = sim_world.world_record.scenario_manager else { return };
        ({
            let world = &mut *sim_world;
            self.apply(world.scenario_mut(), manager)
        });
    }
    fn apply(self, store: &mut ScenarioStore, manager: ScenarioManagerId) {
        use ScenarioElementKind::*;
        let Some(m) = store.manager(manager) else { return };
        let conditions = m.lists.list(Conditions).clone();
        let effects = m.lists.list(Effects).clone();
        let rows = |conditions, effects| ScriptLists {
            conditions,
            effects,
            triggers: m.lists.list(Triggers).clone(),
            objects: m.lists.list(Objects).clone(),
            areas: m.lists.list(Areas).len() as u32,
        };
        match self {
            Self::Fill => rows(conditions, effects).fill(store, manager),
            Self::Report => rows(conditions, effects).report(store),
            Self::Text => Self::text(store, effects, conditions),
        }
    }
    fn text(store: &mut ScenarioStore, ids: Vec<ScenarioElementId>, conditions: Vec<ScenarioElementId>) {
        // sm text: types and texts on the effects and conditions the script left
        const MEDIA: u32 = 4; // kSMEffectMedia
        const OBJECT: u32 = 1; // kSMEffectObject
        const CHANGE_TEXT: u32 = 1; // kSMMediaActionChangeText
        let effects: [(u32, u32, &str); 4] = [
            (MEDIA, CHANGE_TEXT, "Briefing \u{fc}\nsecond line"),
            (MEDIA, 2, "Hello \u{65e5}\u{672c}"), // kSMMediaActionSendDialogue
            (OBJECT, 10, "Class X"),              // kSMObjectActionClassName
            (MEDIA, 3, "chat msg"),               // kSMMediaActionSendChatMessage
        ];
        for (id, (kind, action, text)) in ids.into_iter().skip(1).zip(effects) {
            let effect = store.element_mut(id).unwrap().as_effect_mut().unwrap();
            effect.fields.kind = kind;
            if kind == MEDIA {
                effect.fields.media_action = action;
            } else {
                effect.fields.object_action = action;
            }
            effect.description.assign_bytes(b"desc only");
            effect.message.assign_bytes(b"message only");
            effect.new_name.assign_bytes(b"new name only");
            if kind == OBJECT {
                effect.new_name.assign_bytes(text.as_bytes());
            } else if action == CHANGE_TEXT {
                effect.description.assign_bytes(text.as_bytes());
            } else {
                effect.message.assign_bytes(text.as_bytes());
            }
        }
        let chats = ["gg", "multi\nline", "not exported", ""];
        for (i, (id, text)) in conditions.into_iter().skip(1).zip(chats).enumerate() {
            let c = store.element_mut(id).unwrap().as_condition_mut().unwrap();
            c.fields.kind = if i == 2 { 2 } else { 7 };
            c.chat_text.assign_bytes(text.as_bytes());
        }
    }
}

struct ScriptLists {
    conditions: Vec<ScenarioElementId>,
    effects: Vec<ScenarioElementId>,
    triggers: Vec<ScenarioElementId>,
    objects: Vec<ScenarioElementId>,
    areas: u32,
}

impl ScriptLists {
    fn report(self, store: &mut ScenarioStore) {
        let Self { triggers, conditions, effects, objects, areas } = self;
        if triggers.len() < 2 || effects.len() < 3 || conditions.len() < 2 {
            return;
        }
        let t = store.element_mut(triggers[0]).unwrap().as_trigger_mut().unwrap();
        t.fields.is_on = false;
        t.fields.is_looping = true;
        t.fields.condition_duration = 7;
        t.name.assign_bytes(b"Report One");
        t.text.assign_bytes(b"A described trigger");
        let mut entries = store.trigger_entries(triggers[0]);
        entries.set_condition(0, true, 1);
        entries.set_operator(TriggerList::Conditions, 0, Join::Or);
        entries.set_condition(1, false, conditions.len() as u32 + 3);
        entries.set_effect(0, TriggerEffect { delay: 4, effect: 1 });
        entries.set_operator(TriggerList::Effects, 0, Join::And);
        entries.set_effect(1, TriggerEffect { delay: 0, effect: effects.len() as u32 + 2 });
        let f = &mut store.element_mut(effects[1]).unwrap().as_effect_mut().unwrap().fields;
        f.kind = 1;
        f.object_action = 10;
        store.element_mut(effects[2]).unwrap().as_effect_mut().unwrap().fields.kind = 0;
        store.element_mut(triggers[1]).unwrap().as_trigger_mut().unwrap().fields.is_looping = true;
        store.trigger_entries(triggers[1]).set_effect(0, TriggerEffect { delay: 0, effect: 2 });
        if objects.len() >= 4 && areas >= 4 {
            store.element_mut(effects[1]).unwrap().as_effect_mut().unwrap().objects.items.push(1);
            store.element_mut(objects[3]).unwrap().as_object_mut().unwrap().fields.parent = 2;
            store.element_mut(objects[1]).unwrap().as_object_mut().unwrap().fields.area = 2;
            store.element_mut(effects[2]).unwrap().as_effect_mut().unwrap().fields.task_area = 3;
        }
    }
    fn fill(self, store: &mut ScenarioStore, manager: ScenarioManagerId) {
        let Self { triggers, conditions, effects, objects, areas } = self;
        let (nt, nc, ne) = (triggers.len() as u32, conditions.len() as u32, effects.len() as u32);
        let (no, na) = (objects.len() as u32, areas);

        for (j, &t) in triggers.iter().enumerate() {
            let j = j as u32;
            let mut entries = store.trigger_entries(t);
            entries.set_condition(0, false, (j + 1) % nc);
            entries.set_operator(TriggerList::Conditions, 0, Join::And);
            entries.set_condition(1, true, (j + 2) % nc);
            entries.set_effect(0, TriggerEffect { delay: 0, effect: (j + 1) % ne });
            entries.set_operator(TriggerList::Effects, 0, Join::And);
            entries.set_effect(1, TriggerEffect { delay: 5, effect: (j + 2) % ne });
        }
        for (j, &c) in conditions.iter().enumerate() {
            let j = j as u32;
            let f = &mut store.element_mut(c).unwrap().as_condition_mut().unwrap().fields;
            if f.kind != 1 {
                // kSMConditionObject
                f.object_index = (j + 1) % no;
            }
            f.trigger = if nt != 0 { (j + 1) % nt } else { 0 };
        }
        for (j, &e) in effects.iter().enumerate() {
            let j = j as u32;
            let effect = store.element_mut(e).unwrap().as_effect_mut().unwrap();
            let f = &mut effect.fields;
            f.task_area = j % na;
            f.target_area = (j + 1) % na;
            f.place_area = (j + 2) % na;
            f.location_area = (j + 3) % na;
            f.object = j % no;
            f.location_object = (j + 1) % no;
            f.task_object = (j + 2) % no;
            f.place_object = (j + 3) % no;
            f.target_object = (j + 4) % no;
            f.trigger = if nt != 0 { (j + 1) % nt } else { 0 };

            let items = &mut effect.objects.items;
            items.clear();
            let mut o = 0;
            while o < no {
                items.push((o + j) % no);
                o += 2;
            }
            store.manager_mut(manager).unwrap().timed.add(j as i32, 1000 * (ne - j), false);
        }
        for (j, &o) in objects.iter().enumerate() {
            let j = j as u32;
            let f = &mut store.element_mut(o).unwrap().as_object_mut().unwrap().fields;
            f.area = (j + 2) % na;
            f.parent = (j + 1) % no;
            f.near_object = (j + 2) % no;
        }
        if ne > 1 {
            store.add_pending_copy(manager, Some(effects[1]));
        }
    }
}

fn write_lists(store: &ScenarioStore, m: &ee_sim::scenario::store::ScenarioManager, out: &mut Vec<String>) {
    use ScenarioElementKind::*;
    let list = |kind| m.lists.list(kind).iter().map(|&id| store.element(id).expect("live element"));
    for (i, row) in list(Conditions).enumerate() {
        let f = &row.as_condition().unwrap().fields;
        out.push(format!(
            "  condition {i} {} id {} type {} object {} trigger {}",
            String::from_utf8_lossy(row.name().bytes()),
            num(f.id),
            num(f.kind),
            num(f.object_index),
            num(f.trigger)
        ));
    }
    for (i, row) in list(Effects).chain(list(Pending)).enumerate() {
        let e = row.as_effect().unwrap();
        let f = &e.fields;
        let mut line = format!(
            "{}{i} {} id {} areas {} {} {} {} objects {} {} {} {} {} trigger {} list",
            if i < m.lists.list(Effects).len() { "  effect " } else { "  pending " },
            String::from_utf8_lossy(e.name.bytes()),
            num(f.id),
            num(f.task_area),
            num(f.target_area),
            num(f.place_area),
            num(f.location_area),
            num(f.object),
            num(f.location_object),
            num(f.task_object),
            num(f.place_object),
            num(f.target_object),
            num(f.trigger)
        );
        for &o in &e.objects.items {
            line += &format!(" {}", num(o));
        }
        out.push(line);
    }
    for (i, row) in list(Objects).enumerate() {
        let f = &row.as_object().unwrap().fields;
        out.push(format!(
            "  object {i} {} id {} area {} parent {} near {}",
            String::from_utf8_lossy(row.name().bytes()),
            num(f.l64),
            num(f.area),
            num(f.parent),
            num(f.near_object)
        ));
    }
    for (i, row) in list(Areas).enumerate() {
        out.push(format!(
            "  area {i} {} id {}",
            String::from_utf8_lossy(row.name().bytes()),
            num(row.as_area().unwrap().fields.id)
        ));
    }
    let mut line = "  timed".to_string();
    for entry in &m.timed.entries {
        line += &format!(" {}@{}", num(entry.effect_index), num(entry.time));
    }
    out.push(line);
    let f = &m.fields;
    out.push(format!(
        "  next {} {} {} {} {}",
        num(f.next_trigger_id),
        num(f.next_condition_id),
        num(f.next_effect_id),
        num(f.next_object_id),
        num(f.next_area_id)
    ));
}

/// The trigger tab's lists, every element's name, id and index references, the trigger entries, the timed effects
/// and the name lists the screens show.
pub fn scenario_list_state(
    owner: &'static crate::sim_world::WorldCell,
    out: &mut Vec<String>,
    sim_world: &mut ee_sim::World,
) {
    ({
        let world = &*sim_world;
        let lists = ee_sim::scenario::store::ScenarioLists::current(world);
        for i in 0..lists.list(ScenarioElementKind::Triggers).len() {
            let trigger = lists.trigger(i).expect("live trigger");
            let name = trigger.name.bytes_vec();
            let mut s = format!("  trigger {i} {} id {} c", String::from_utf8_lossy(&name), num(trigger.fields.id));
            for k in 0..trigger.conditions.items.len() {
                let c = lists.trigger_condition(i, k).expect("live condition entry");
                s += &format!(" {}", num(c.value));
            }
            s += " e";
            for k in 0..trigger.effects.items.len() {
                let e = lists.trigger_effect(i, k).expect("live effect entry");
                s += &format!(" {}", num(e.effect_index));
            }
            out.push(s);
        }
        let manager = world
            .scenario()
            .manager(world.world_record.scenario_manager.expect("live manager id"))
            .expect("live manager");
        write_lists(world.scenario(), manager, out);
    });
    const LABELS: [&str; 9] = [
        "triggers",
        "conditions",
        "user conditions",
        "effects",
        "user effects",
        "objects",
        "user objects",
        "areas",
        "user areas",
    ];
    for debug in 0..2 {
        let names = {
            let world = &mut *sim_world;
            let id = world.world_record.scenario_manager.expect("live manager id");
            let store = world.scenario_mut();
            let old =
                std::mem::replace(&mut store.manager_mut(id).expect("live manager").fields.show_debug_ids, debug != 0);
            let names = ee_sim::scenario::lists::NameList::ALL.map(|which| x::sm_names(store, id, which));
            store.manager_mut(id).unwrap().fields.show_debug_ids = old;
            names
        };
        for (k, list) in names.iter().enumerate() {
            let mut s = format!("  {}", LABELS[k]);
            for n in list {
                s += &format!(" |{n}");
            }
            out.push(s);
        }
    }
    let mut s = "  find".to_string();
    for id in 0..8 {
        use ScenarioElementKind::{Conditions, Effects, Objects};
        let (condition, effect, object, index) = x::edit_lists(
            |l| {
                let object = lists::find(l, Objects, id);
                let index = object.map_or(-2, |object| lists::index_of(l, Objects, Some(object)));
                (lists::find(l, Conditions, id), lists::find(l, Effects, id), object, index)
            },
            sim_world,
        );
        let name = |element: Option<ScenarioElementId>, text| {
            element.map_or_else(|| "-".to_string(), |element| x::text(owner, text, element, sim_world))
        };
        s += &format!(
            " {id}:{}/{}/{}/{index}",
            name(condition, RecordText::ConditionName),
            name(effect, RecordText::EffectName),
            name(object, RecordText::ObjectName),
        );
    }
    out.push(s);
}

/// Every effect's and condition's name and texts, every player's name.
pub fn text_elements(owner: &'static crate::sim_world::WorldCell, out: &mut Vec<String>, sim_world: &ee_sim::World) {
    for &e in sm_list(ScenarioElementKind::Effects, sim_world) {
        out.push(format!(
            "  effect {} {} |{}|{}|{}|",
            num(fields(owner, e, sim_world).effect().unwrap().id),
            x::text(owner, RecordText::EffectName, e, sim_world),
            x::text(owner, RecordText::EffectDescription, e, sim_world),
            x::text(owner, RecordText::EffectMessage, e, sim_world),
            x::text(owner, RecordText::EffectNewName, e, sim_world)
        ));
    }
    for &c in sm_list(ScenarioElementKind::Conditions, sim_world) {
        out.push(format!(
            "  condition {} {} |{}|",
            num(fields(owner, c, sim_world).condition().unwrap().id),
            x::text(owner, RecordText::ConditionName, c, sim_world),
            x::text(owner, RecordText::ConditionChat, c, sim_world)
        ));
    }
    let mut s = "  players".to_string();
    for p in 0..gc::map::num_players(sim_world) {
        let player = crate::tech_tree::objects::published_player(p, sim_world);
        let name = player.map_or_else(|| "-".into(), |player| player_text(Text::Name, player, sim_world));
        s += &format!(" |{name}");
    }
    out.push(s);
}

fn player_text(text: Text, player: PlayerHandle, sim_world: &ee_sim::World) -> String {
    String::from_utf8_lossy(&text.read(Some(player), sim_world)).into_owned()
}

/// The import files of `sm import` (each ends with a new line: a last line without one leaves the original's text
/// list a line short and ImportText reads past it); 4 is made by [`text_file_content`].
pub const TEXT_FILES: [&[u8]; 4] = [
    // 0: valid (version 1): the four media strings, the texts of three effects and a condition, two player names
    b"{1_After Math}\nAftermath text\nline two\n\n{0_Hints}\nHints \xc3\xbc\n\n{3_Instructions}\nDo this.\n\n\n\n\
{2_History}\nLong ago\n\n{5_Effect:<Effect0_Copy>}\nNew briefing\n{2_Effect:<Effect1>}\nNew dialogue\n\n\
{9_Condition:<Condition3_Copy>}\nnew chat\n\n{1_Player Name:Alice}\n{2_Player Name:Bob \xc3\xbc}\n",
    // 1: errors of every kind (validated: listed; not validated: applied up to the first)
    b"preamble before any entry\n{3_Effect:Renamed}\nRenamed class\n\n{0_Hints}\nHints two\n{3_Player Name:Carol}\n\
{0_Player Name:Zero}\n{99_Player Name:Nobody}\n{6_Condition:<Condition5>}\nchat 6\n{4_Effect:<Effect3>}\nchat 4\n\
{7_Bogus}\nbogus\n{99_Effect:x}\ny\n{0_Effect:Do Nothing}\nz\n{99_Condition:x}\ny\n{5_Condition:<Condition4>}\n\
t\n{6_Condition:Wrong}\nt\n{\xc3\xbc3_Effect:x}\nt\nx{y\na{b}c\n{a}{b}\n{}\n{2_History}\nhistory two\n",
    // 2: version 0 entries ("<id>_<name>"; a condition entry reads as an effect's)
    b"{5_<Effect0_Copy>}\nkind zero\n\n{2_Effect:<Effect1>}\nkind zero two\n{9_Condition:<Condition3_Copy>}\nxx\n",
    // 3: empty
    b"",
];

/// Import file `index`'s bytes (4: long lines: fgets reads 511 bytes at a time, so an entry can start inside a
/// line).
pub fn text_file_content(index: u64) -> Vec<u8> {
    if let Some(f) = TEXT_FILES.get(index as usize) {
        return f.to_vec();
    }
    let (a, b, c) = ("a".repeat(600), "b".repeat(511), "c".repeat(509));
    format!("{{2_History}}\n{a}\n{b}{{3_Effect:<Effect2>}}\nafter\n{c}\u{fc}\u{fc}\n{{0_Hints}}\n{b}\n\n").into_bytes()
}

/// `sm text | sm export | sm import FILE KIND VALIDATE`
pub fn scenario_text_step(
    owner: &'static crate::sim_world::WorldCell,
    w: &[String],
    out: &mut Vec<String>,
    sim_world: &mut ee_sim::World,
) {
    let op = w[1].as_str();
    if op == "text" {
        Setup::Text.run(sim_world);
        text_elements(owner, out, sim_world);
        return;
    }
    if op == "export" {
        // sm export: ExportText's result and the file's lines
        let mut spec = x::text_spec(9);
        let result = if spec.0.as_file_mut().fopen(c"w").is_ok() {
            x::transfer_text(owner, &mut spec.0, ee_sim::scenario::text_file::Action::Export, sim_world)
        } else {
            -1
        };
        let _ = spec.0.close();
        out.push(format!("  export {result}"));
        if spec.0.as_file_mut().fopen(c"r").is_ok() {
            append_export_lines(out, &spec.0.read_stream());
            let _ = spec.0.close();
        }
        return;
    }
    // sm import FILE KIND VALIDATE: ImportTriggerText over file FILE; its result, the errors, the texts
    let index = super::options::c_atol(&w[2]) as u32;
    let mut spec = x::text_spec(index as i64);
    if spec.0.as_file_mut().fopen(c"w").is_ok() {
        spec.0.write_stream(ee_base::ustring::until_nul(&text_file_content(index as u64)));
        let _ = spec.0.close();
    }
    let manager = sim_world.world_record.scenario_manager.expect("live manager id");
    if let Some(manager) = sim_world.scenario_mut().manager_mut(manager) {
        manager.data.import_errors.clear();
    }
    let mut result = -1;
    if spec.0.as_file_mut().fopen(c"r").is_ok() {
        use ee_sim::scenario::text::TextFormat;
        // This command skips the editor's header check. Every nonzero value selects tagged effects.
        let format = if super::options::c_atol(&w[3]) as u32 == 0 { TextFormat::Legacy } else { TextFormat::Tagged };
        let validate = super::options::c_atol(&w[4]) != 0;
        let action = ee_sim::scenario::text_file::Action::Import { format, validate };
        result = x::transfer_text(owner, &mut spec.0, action, sim_world);
    }
    let _ = spec.0.close();
    out.push(format!("  import {} {} {} result {result}", w[2], w[3], w[4]));
    for error in x::manager(sim_world).iter().flat_map(|manager| &manager.data.import_errors.items) {
        out.push(format!("  error {}", String::from_utf8_lossy(&error.bytes_vec())));
    }
    text_elements(owner, out, sim_world);
}

/// `sm OP LIST [INDEX]`: LIST 0 triggers, 1 conditions, 2 effects, 3 objects, 4 areas; OP new, sort, up, down,
/// delete, dup; `sm fill`: every element's index references set from its place (each list's size modulo), two
/// trigger entries of each kind, a timed entry per effect and a pending copy of effect 1; `sm state`: the state.
pub fn scenario_list_step(
    owner: &'static crate::sim_world::WorldCell,
    w: &[String],
    out: &mut Vec<String>,
    sim_world: &mut ee_sim::World,
) {
    let op = w.get(1).map_or("", |s| s.as_str());
    let k = if w.len() > 2 { super::options::c_atol(&w[2]) } else { 0 };
    let i = if w.len() > 3 { super::options::c_atol(&w[3]) as u32 } else { 0 };
    if op == "state" {
        scenario_list_state(owner, out, sim_world);
        return;
    }
    if op == "text" || op == "export" || op == "import" {
        scenario_text_step(owner, w, out, sim_world);
        return;
    }
    if op == "fill" {
        Setup::Fill.run(sim_world);
        return;
    }
    out.push(format!("  {op} {k} {i}"));
    let list = ScenarioElementKind::from_slot(k as u32);
    match op {
        "new" => {
            x::edit_lists(|l| lists::new(l, list), sim_world);
        }
        "sort" => x::edit_lists(|l| lists::sort(l, list), sim_world),
        "up" | "down" => x::edit_lists(|l| lists::move_entry(l, list, i, op == "up"), sim_world),
        "delete" => {
            let deleted = x::edit_lists(|l| lists::delete(l, list, i), sim_world);
            out.push(format!("  deleted {}", u8::from(deleted)));
        }
        "dup" => {
            x::edit_lists(|l| lists::duplicate(l, list, i), sim_world);
        }
        _ => {}
    }
}

// ------------------------------------------------------------------------------------------------ the screens

/// The area screen: its state and centre, the brush group's highlight and paint area, every scenario area's name,
/// text, select mode, rectangle and anchor.
pub fn area_digest(owner: &'static crate::sim_world::WorldCell, out: &mut Vec<String>, sim_world: &mut ee_sim::World) {
    let model = x::editor_snapshot();
    let area = model.trigger_area;
    let (flags, r, p) = (area.flags(), area.rectangle, area.point);
    let brush = model.brush;
    let c = area.center().map_or_else(|| "none".into(), |[x, y]| format!("{},{}", f6(x), f6(y)));
    out.push(format!(
        "  areascreen flags={flags} rect={} point={},{} center={c} highlight={} paint={}",
        rect_text(r),
        g(p[0]),
        g(p[1]),
        u8::from(brush.shown),
        rect_text(brush.rect)
    ));
    for (i, &a) in sm_list(ScenarioElementKind::Areas, sim_world).iter().enumerate() {
        let area = fields(owner, a, sim_world).area().expect("an area");
        out.push(format!(
            "  area {i} mode={} rect={} {} anchor={} {},{} '{}' '{}'",
            area.select_mode,
            area.has_rectangle as i64,
            rect_text([area.rect.left, area.rect.top, area.rect.right, area.rect.bottom]),
            area.has_anchor as i64,
            area.anchor.x,
            area.anchor.y,
            x::text(owner, RecordText::AreaName, a, sim_world),
            x::text(owner, RecordText::AreaText, a, sim_world)
        ));
    }
}

/// A script step must describe a single state, including any transfers between effect lists.
pub fn controls_digest(condition: bool, out: &mut Vec<String>) {
    trigger_controls(&x::editor_snapshot(), condition, out);
}

fn trigger_controls(model: &crate::editor::editor_form::EditorModel, condition: bool, out: &mut Vec<String>) {
    let draft = &model.trigger_draft;
    if condition {
        use ee_sim::scenario::kinds::ConditionKind;
        out.push("  condition controls".into());
        let ty = model.trigger_types.condition;
        for (i, caption) in draft.condition_captions.items.iter().enumerate() {
            let text = caption.text(draft.hour.value(), editor_string);
            out.push(format!("  label{i} mode={} '{text}'", u8::from(caption.visible)));
        }
        out.push("  label4 mode=0 ''".into());
        let mode = u8::from(ty == Some(ConditionKind::GameAttribute) && draft.condition_checks[2]);
        out.push(format!("  slider0 mode={mode} value={}", draft.hour.value()));
        for (i, checked) in draft.condition_checks.iter().enumerate() {
            let mode = u8::from(
                ty == Some(ConditionKind::GameAttribute) || (ty == Some(ConditionKind::TriggerAttribute) && i < 2),
            );
            out.push(format!("  check{i} mode={mode} checked={}", u8::from(*checked)));
        }
        let mode = u8::from(ty == Some(ConditionKind::PlayerAttribute));
        for i in 0..2 {
            out.push(format!("  radio{i} mode={mode}"));
        }
        for (i, choice) in draft.choices.iter().enumerate() {
            out.push(format!("  combo{i} mode={} lines={}", u8::from(choice.visible), choice.lines.len()));
        }
        let target = &draft.condition_trigger;
        let mode = u8::from(ty == Some(ConditionKind::TriggerAttribute));
        out.push(format!(
            "  scenario0 mode={mode} kind=0 lines={} selection={}",
            target.names.len(),
            selection_text(target.selected.map(|i| i as u32))
        ));
        // Three reserved rows were never populated.
        for i in 1..4 {
            out.push(format!("  scenario{i} mode=0 kind=0 lines=0 selection=none"));
        }
    } else {
        out.push("  effect controls".into());
        for (i, caption) in draft.effect_captions.iter().enumerate() {
            let first = String::from_utf8_lossy(&caption.text);
            out.push(format!("  label{i} mode={} '{first}'", u8::from(caption.visible)));
        }
        for (i, slider) in draft.effect_sliders.iter().enumerate() {
            out.push(format!("  slider{i} mode={} value={}", u8::from(slider.visible), slider.track.value));
        }
        for (i, field) in draft.effect_checks.iter().enumerate() {
            out.push(format!(
                "  check{i} mode={} checked={}",
                u8::from(field.bounds.is_some()),
                u8::from(field.checked)
            ));
        }
        for (i, radio) in draft.effect_radios.iter().enumerate() {
            out.push(format!("  radio{i} mode={}", u8::from(radio.visible)));
        }
        for (i, choice) in draft.effect_choices[..4].iter().enumerate() {
            out.push(format!("  combo{i} mode={} lines={}", u8::from(choice.bounds.is_some()), choice.lines.len()));
        }
        let targets = &draft.effect_targets;
        for (i, field) in targets.choices.iter().enumerate() {
            out.push(format!(
                "  scenario{i} mode={} kind={} lines={} selection={}",
                u8::from(field.bounds.is_some()),
                targets.pages[i] as u32,
                field.lines.len(),
                selection_text(field.selected)
            ));
        }
        let group = &draft.military;
        for i in 0..2 {
            let lines = group.lines(i);
            let mut s = format!("  list{i} mode={} lines={}", u8::from(group.visible), lines.len());
            for (index, line) in lines.iter().enumerate() {
                s += &format!("{}'{line}'", if index == 0 { " " } else { ", " });
            }
            out.push(s);
        }
    }
}

/// `typeid(...).name()` without Microsoft's "class " prefix.
pub fn strip_class(name: String) -> String {
    name.strip_prefix("class ").map(str::to_string).unwrap_or(name)
}

pub(crate) fn brush_label(row: crate::editor::editor_brush::BrushRow) -> &'static str {
    ee_base::util::strings::resource_string(row.string() as u16).unwrap_or_default()
}

pub(crate) fn editor_string(id: u32) -> String {
    ee_base::util::strings::resource_string(id as u16).unwrap_or_default().to_owned()
}

/// The form query exposes logical controls in design coordinates, including the hidden slider.
pub(crate) fn elevation_control(
    index: u32,
    row: crate::editor::editor_elevation::ElevationRow,
    group: &str,
    state: crate::editor::editor_elevation::ElevationState,
    text: &str,
) -> String {
    use crate::editor::editor_elevation::{ElevationRow, ElevationTool};
    let [x, y, w, h] = row.bounds();
    let rect = rect_text([x, y, x + w - 1.0, y + h - 1.0]);
    let fg = colour(EDITOR_YELLOW);
    let label = |height: u32| format!(" fg={fg} tr=1 fh={height} '' lines=1 '{text}'");
    let (kind, style, details) = match row {
        ElevationRow::Radio(tool) => (
            "UIRadioButton",
            "0,0,0,0 b=0",
            format!(" k={}{} btn fg=none e1=EEScreenEvent", u8::from(tool == state.tool), label(14)),
        ),
        ElevationRow::Slider(tool) => {
            let (kind, event) = if tool == ElevationTool::Hills {
                ("EEUIFSEESElevation", "")
            } else {
                ("UISlider", " e0=UIESliderChange")
            };
            (kind, "0.4,0.2,0.2,0.2 b=2", format!(" v={} max={}{event}", state.position(tool), tool.maximum()))
        }
        _ => ("UITextLabel", "0.4,0,0,0 b=0", label(11)),
    };
    format!(
        "  c{index} {kind} id=0x{:x} ix={index} g={group} r={rect} m={} bg={style} h=0{details}",
        row.id(),
        u8::from(row.visible(state.tool))
    )
}

/// Serialize the iced panel in the form query's native control vocabulary.
pub(crate) fn brush_control(
    index: u32,
    row: crate::editor::editor_brush::BrushRow,
    groups: &str,
    selected: u32,
    text: &str,
) -> String {
    use crate::editor::editor_brush::BrushRow;
    let [x, y, w, h] = row.bounds();
    let rect = rect_text([x, y, x + w - 1.0, y + h - 1.0]);
    let fg = colour(EDITOR_YELLOW);
    let label = format!(" fg={fg} tr=1 fh={} '' lines=1 '{}'", g(BrushRow::FONT_HEIGHT), text);
    let (kind, details) = match row {
        BrushRow::Header => ("UITextLabel", label),
        BrushRow::Preset(size) => ("EEUIFSERBBrush", format!(" k={}{label} btn fg=none", u8::from(size == selected))),
    };
    format!(
        "  c{index} {kind} id=0x{:x} ix={index} g={groups} r={rect} m=1 bg={},0,0,0 b=0 h=0{details}",
        row.id(),
        g(BrushRow::OPACITY)
    )
}

fn terrain_control(
    index: u32,
    row: crate::editor::editor_terrain::TerrainRow,
    group: &str,
    mode: crate::editor::editor_terrain::TerrainPaintMode,
) -> String {
    use crate::editor::editor_terrain::TerrainRow;
    let [l, t, r, b] = row.bounds();
    let id = row.id();
    let visible = u8::from(row.visible(mode));
    let fg = colour(EDITOR_YELLOW);
    let label = format!(" fg={fg} tr=1 fh=11 '' lines=1 '{}'", row.text(editor_string));
    let (kind, style, details) = match row {
        TerrainRow::Radio(m) => {
            ("EEUIFSETRBPaintType", "0,0,0,0 b=0", format!(" k={}{label} btn fg=none", u8::from(m == mode)))
        }
        TerrainRow::TypeLabel | TerrainRow::ColourLabel => ("UITextLabel", "0.4,0,0,0 b=0", label),
        TerrainRow::Types | TerrainRow::Colours => (
            if row == TerrainRow::Types { "EESEUITerrainTypeLB" } else { "EESEUITerrainColorLB" },
            "0.4,0,0,0 b=2",
            " e3=EESEERust".into(),
        ),
        TerrainRow::Preview => ("UIBitmap", "0,0,0,0 b=0", String::new()),
    };
    format!("  c{index} {kind} id={id:#x} ix={index} g={group} r={l},{t},{r},{b} m={visible} bg={style} h=0{details}")
}

/// Preserve the script's original form vocabulary, including the elevation selection event.
fn map_control(
    index: u32,
    row: crate::editor::editor_map::MapRow,
    group: &str,
    m: &crate::editor::editor_form::EditorModel,
) -> String {
    use crate::editor::editor_map::{MapChoice, MapRow};
    let (text, lines, selected) = row.value(&m.map, &mut editor_string);
    let [l, t, r, b] = row.bounds();
    let id = row.id();
    let visible = u8::from(row.visible(&m.map, m.map_mode));
    let help = row.help_id();
    let fg = colour(EDITOR_YELLOW);
    let label = format!(" fg={fg} tr=1 fh=11 '' lines=1 '{text}'");
    let (kind, style, details) = match row {
        MapRow::Choice(choice) => {
            let file = choice == MapChoice::ElevationFile;
            let mut list = format!(" tb=1{label} n={} sel={}", lines.len(), selection_text(selected.map(|v| v as u32)));
            for (k, line) in lines.iter().take(6).enumerate() {
                list += &format!("{}'{line}'", if k == 0 { " " } else { "|" });
            }
            if file {
                list += " e3=EESEERust";
            }
            (if file { "EEUIFileComboBox" } else { "UIComboBox" }, "0,0,0,0 b=0", list)
        }
        MapRow::Mode(mode) => {
            ("UIRBMap", "0,0,0,0 b=0", format!(" k={}{label} btn fg=none", u8::from(mode == m.map_mode)))
        }
        MapRow::Create => ("UIBMap", "1,0,0,0 b=2", format!(" fg=1,1,1 tr=1 fh=11 '{text}'")),
        MapRow::ChoiceLabel(_) | MapRow::LevelLabel(_) => ("UITextLabel", "0.4,0,0,0 b=0", label),
        MapRow::DrawnSeed | MapRow::Edit(_) => {
            let (kind, bg) =
                if row == MapRow::DrawnSeed { ("UITextLabel", "0.4,0,0,0 b=2") } else { ("UIEditBox", "1,0,0,0 b=2") };
            (kind, bg, format!(" fg=1,1,1 tr=1 fh=11 '' lines=1 '{text}'"))
        }
    };
    format!(
        "  c{index} {kind} id={id:#x} ix={index} g={group} r={l},{t},{r},{b} m={visible} bg={style} h={help}{details}"
    )
}

/// Preserve the external script format for the iced strip, including the original event class names.
fn toolbar_control(
    index: u32,
    row: crate::editor::editor_form::ToolbarRow,
    group: &str,
    state: &crate::editor::editor_form::EditorModel,
) -> String {
    use crate::editor::editor_form::*;
    let (kind, x, y, help, details) = match row {
        ToolbarRow::Tab(page) => {
            let tab = page.tab();
            let checked = u8::from(state.current_tab == page);
            ("EEUIFSEMainButton", page as u32 * 44, 735, tab.help, format!(" k={checked} label=none btn fg=none"))
        }
        ToolbarRow::CivBuilder => {
            ("UIButton", CIV_LEFT, 735, string_ids::IDS_CIVILIZATION_BUILDER_TOOL, " fg=none e8=EEScreenEvent".into())
        }
        ToolbarRow::Button(i) => {
            let button = TOOLBAR_BUTTONS[i];
            let event = if matches!(button.action, ToolbarAction::QuickLoad | ToolbarAction::QuickSave) {
                "EESEERust"
            } else {
                "EEScreenEvent"
            };
            let [x, y] = button.origin();
            ("UIButton", x, y, button.help, format!(" fg=none e8={event}"))
        }
        ToolbarRow::HideUi => {
            let checked = u8::from(!state.viewport.hide_requested);
            (
                "UICheckBox",
                849,
                718,
                ee_base::string_ids::IDS_HIDE_UI,
                format!(" k={checked} label=none e1=EESEERust e2=EESEERust"),
            )
        }
    };
    let side = if row == ToolbarRow::HideUi { 19 } else { 31 };
    let (r, b) = (x + side, y + side);
    let visible = u8::from(row.visible(state));
    let id = row.id();
    format!("  c{index} {kind} id={id:#x} ix={index} g={group} r={x},{y},{r},{b} m={visible} bg=0,0,0,0 b=0 h={help}{details}")
}

/// The panel's 23 logical slots, including the bonus labels whose values depend on
/// when the load thread refreshes the technology tree.
fn unit_status_control(
    i: u32,
    slot: u32,
    group: &str,
    status: &crate::editor::editor_unit::status::UnitStatus,
) -> String {
    use crate::editor::editor_unit::status::UnitStatus;
    let id = 0x41a + slot;
    let head = |kind: &str| format!("  c{i} {kind} id=0x{id:x} ix={i} g={group}");
    let shown = u8::from(status.shown);
    match slot {
        0 => format!("{} r=6,619,36,649 m={shown} bg=0,0,0,0 b=0 h=0", head("EEUICPortrait")),
        1 => format!(
            "{} r=40,619,239,633 m={shown} bg=0,0,0,0 b=0 h=0 fg=0,0,0 tr=1 fh=14 '' lines=1 '{}'",
            head("UITextLabel"),
            status.name
        ),
        2 | 3 => {
            let top = 656 + (slot - 2) * 37;
            let mode = u8::from(status.bars[(slot - 2) as usize].is_some());
            format!("{} r=6,{top},56,{} m={mode} bg=1,0,0,0 b=1 h=0 fg=none", head("EEUIFMGStatusBar"), top + 34)
        }
        4..=21 => {
            let row = (slot as usize - 4) / 2;
            let [x, y, width] = UnitStatus::row_rect(row);
            let right = x + width + 18;
            let bottom = y + 16;
            let mode = u8::from(status.rows[row].is_some());
            if slot.is_multiple_of(2) {
                format!(
                    "{} r={x},{y},{right},{bottom} m={mode} bg=0.14902,0,0,0 b=1 h=0 fg=none",
                    head("EEUIFMGAttribute")
                )
            } else {
                format!(
                    "{} r={},{y},{right},{bottom} m={mode} bg=0,0,0,0 b=0 h=0 (an attribute value)",
                    head("UITextLabel"),
                    x + 19
                )
            }
        }
        _ => format!(
            "{} r=156,634,240,650 m=0 bg=0,0,0,0 b=0 h=0 fg=0,0,0 tr=1 fh=14 '' lines=1 '{}'",
            head("UITextLabel"),
            editor_string(string_ids::IDS_GAME_ARMOR)
        ),
    }
}

/// Project the model-backed Units panel into the editor replay's original control format.
fn unit_control(i: u32, group: &str, model: &crate::editor::editor_form::EditorModel) -> Option<String> {
    use crate::editor::editor_unit::{UnitFilter, UnitPalette};
    let first = model.unit_start?;
    let panel = first + 19;
    if (panel..panel + crate::editor::editor_unit::status::SLOTS).contains(&i) {
        return Some(unit_status_control(i, i - panel, group, &model.unit_status));
    }
    let cargo = &model.cargo;
    let mode = u8::from(cargo.shown);
    if i == first {
        let caption = editor_string(string_ids::IDS_CARGO);
        return Some(format!("  c{i} UITextLabel id=0x3f3 ix={i} g={group} r=260,613,484,628 m={mode} bg=0.4,0,0,0 b=0 h=0 fg=0.996078,0.968627,0.12549 tr=1 fh=16 '' lines=1 '{caption}'"));
    }
    if i == first + 14 {
        let n = cargo.labels.len();
        let selected = selection_text(cargo.selected.map(|index| index as u32));
        let mut line=format!("  c{i} EEUIFSELBCargoList id=0x3f2 ix={i} g={group} r=260,633,484,731 m={mode} bg=0.4,0,0,0 b=3 h=0 fg=0.996078,0.968627,0.12549 tr=1 fh=16 '' n={n} sel={selected}");
        for (k, label) in cargo.labels.iter().take(6).enumerate() {
            line += &format!("{}'{label}'", if k == 0 { " " } else { "|" });
        }
        return Some(line);
    }
    if i == first + 15 {
        let caption = editor_string(ee_base::string_ids::IDS_SE_REMOVE);
        return Some(format!("  c{i} EEUIFSEBRemoveCargo id=0x3f4 ix={i} g={group} r=486,707,585,731 m={mode} bg=1,0,0,0 b=2 h=0 fg=1,1,1 tr=1 fh=16 '{caption}'"));
    }
    if i == first + 10 {
        let classes = &model.unit_classes;
        let n = classes.labels.len();
        let selected = selection_text(classes.selected.map(|i| i as u32));
        let mut line=format!("  c{i} EEUIFSELBUnitList id=0x3f1 ix={i} g={group} r=0,125,211,605 m=1 bg=0.4,0,0,0 b=3 h=0 fg=0.996078,0.968627,0.12549 tr=1 fh=11 '' n={n} sel={selected}");
        for (k, label) in classes.labels.iter().take(6).enumerate() {
            line += &format!("{}'{label}'", if k == 0 { " " } else { "|" });
        }
        return Some(line);
    }
    if let Some(filter) = UnitFilter::at(first, i) {
        let (left, top, right) = match filter {
            UnitFilter::World => (0, 30, 139),
            UnitFilter::Players => (0, 51, 139),
            UnitFilter::Sort(sort) => (145, 47 + 21 * sort as i32, 211),
        };
        let id = filter.id();
        let text = editor_string(filter.string());
        let checked = u8::from(filter.checked(model.unit_filters));
        return Some(format!(
            "  c{i} UIRadioButton id=0x{id:x} ix={i} g={group} r={left},{top},{right},{} m=1 bg=0.4,0,0,0 b=0 h=0 k={checked} fg=0.996078,0.968627,0.12549 tr=1 fh=16 '' lines=1 '{text}' btn fg=none e1=EESEERust",
            top + 19
        ));
    }
    if i.checked_sub(first)? == 3 {
        let text = editor_string(string_ids::IDS_SORT);
        return Some(format!("  c{i} UITextLabel id=0x3ed ix={i} g={group} r=145,30,211,45 m=1 bg=0.4,0,0,0 b=0 h=0 fg=0.996078,0.968627,0.12549 tr=1 fh=16 '' lines=1 '{text}'"));
    }
    if i.checked_sub(first)? == 16 {
        return Some(format!(
            "  c{i} EEUIFSEBRotation id=0x3f5 ix={i} g={group} r=500,633,549,682 m=1 bg=0,0,0,0 b=0 h=8516 fg=none"
        ));
    }
    let palette = UnitPalette::at(first, i)?;
    let x = 35 * palette as u32;
    let id = 0x406 + palette as u32;
    let checked = u8::from(model.unit_palette == palette);
    Some(format!(
        "  c{i} EEUIFSEBUnitType id=0x{id:x} ix={i} g={group} r={x},0,{},24 m=1 bg=0,0,0,0 b=0 h={} k={checked} label=none btn fg=none e8=EESEERust",
        x + 34, palette.help()
    ))
}

/// The form's controls: every control with an index in [first, last] or in the entity group `group` (-1: any): its
/// class, id, groups, rectangle, display mode, background, border, help string, text colour and font height, texts,
/// check state, selection and lines, slider value and range, and the trigger events by id.
pub fn form_digest(first: u32, last: u32, group: i32, out: &mut Vec<String>) {
    use crate::editor::editor_brush::BrushRow;
    let snapshot = x::editor_snapshot();
    use crate::editor::editor_elevation::ElevationRow;
    use crate::editor::editor_map::MapRow;
    use crate::editor::editor_terrain::TerrainRow;
    let label = |group: u32| format!("{group}{}", if snapshot.group_enabled(group) { "" } else { "d" });
    let player_groups = [4, 5, 8].map(label);
    let toolbar_group = label(0);
    let effect_group = label(13);
    let unit_group = label(crate::editor::editor_unit::GROUP);
    let terrain_group = label(TerrainRow::GROUP as u32);
    let map_group = label(MapRow::GROUP as u32);
    let elevation_group = label(ElevationRow::GROUP as u32);
    let brush_groups = BrushRow::GROUPS.map(|group| label(group as u32)).join(",");
    use crate::editor::editor_form::{FirstRow, ToolbarRow};
    // The toolbar is reserved last. Its end is the logical form length, including
    // model-owned entries that never have native control objects.
    let count = snapshot.toolbar_start.map_or(0, |i| i + ToolbarRow::COUNT);
    let mut i = first;
    while i <= last && i < count {
        i += 1;
        let i = i - 1;
        if snapshot.unit_command.slot == Some(i) {
            if group <= 0 {
                let r = snapshot.unit_command.rect;
                let bounds = rect_text([r.left, r.top, r.right, r.bottom]);
                let active = u8::from(snapshot.unit_command.active);
                out.push(format!("  c{i} EEUICCommandUnits id=0x3f7 ix={i} g={toolbar_group} r={bounds} m={active} bg=0,0,0,0 b=0 h=0"));
            }
            continue;
        }
        let selection =
            [(snapshot.object_selection, crate::editor::editor_object::SELECT_UNITS), (snapshot.unit_selection, 0x3f6)]
                .into_iter()
                .find(|(selection, _)| selection.slot == Some(i));
        if let Some((selection, id)) = selection {
            if group <= 0 {
                let r = selection.rect;
                let bounds = rect_text([r.left, r.top, r.right, r.bottom]);
                out.push(format!(
                    "  c{i} EEUICSelectUnits id=0x{id:x} ix={i} g={toolbar_group} r={bounds} m={} bg=0,0,0,0 b=0 h=0",
                    u8::from(selection.active())
                ));
            }
            continue;
        }
        if let Some(index) = snapshot
            .trigger_draft
            .effect_slider_start
            .and_then(|start| i.checked_sub(start))
            .filter(|&offset| (offset as usize) < crate::editor::editor_tscreen::sliders::COUNT)
        {
            if group < 0 || group == 13 {
                let id = crate::editor::editor_tscreen::sliders::FIRST + index;
                let slider = snapshot.trigger_draft.effect_sliders[index as usize];
                let [l, t, r, b] = slider.track.rect;
                let help = snapshot.trigger_draft.effect_help.string_id(id).unwrap_or(0);
                out.push(format!("  c{i} UISlider id={id:#x} ix={i} g={effect_group} r={l},{t},{r},{b} m={} bg=0.4,0,0,0 b=2 h={help} v={} max={}{}",u8::from(slider.visible),slider.track.value,slider.track.max,slider.event_name()));
            }
            continue;
        }
        if FirstRow::at(i) == Some(FirstRow::Player) {
            if group <= 0 {
                let selector = snapshot.player_selector;
                let [left, top] = selector.origin;
                let (right, bottom) = (left + 139, top + 19);
                let mode = u8::from(selector.visible);
                let labels = selector.labels(editor_string);
                let selected = selection_text(selector.selected.map(|line| line as u32));
                let text = labels.get(selector.index()).map(String::as_str).unwrap_or_default();
                let entries = labels.iter().take(6).map(|label| format!("'{label}'")).collect::<Vec<_>>().join("|");
                out.push(format!(
                    "  c{i} UIComboBox id=0x149 ix={i} g={toolbar_group} r={left},{top},{right},{bottom} m={mode} bg=0,0,0,0 b=0 h=0 tb=1 fg=0.996078,0.968627,0.12549 tr=1 fh=16 '' lines=1 '{text}' n={} sel={selected} {entries} e3=EEScreenEvent",
                    labels.len()
                ));
            }
            continue;
        }
        if FirstRow::at(i) == Some(FirstRow::MiniMap) {
            if group <= 0 {
                use crate::editor::editor_form::{MINIMAP_BORDER, MINIMAP_RECT};
                let rect = rect_text(MINIMAP_RECT);
                let mode = u8::from(snapshot.minimap_visible);
                out.push(format!("  c{i} EEUIMiniMap id=0x8 ix={i} g={toolbar_group} r={rect} m={mode} bg=0,0,0,0 b={MINIMAP_BORDER} h=0"));
            }
            continue;
        }
        if let Some(side) = snapshot.player_headings.tech_side_at(i) {
            if group < 0 || group == 5 {
                let list = &snapshot.tech_lists[side as usize];
                let id = side.id();
                let left = 245 + 300 * side as usize;
                let n = list.ids.len();
                let selected = selection_text(list.selected.map(|index| index as u32));
                let mut line=format!("  c{i} EESEUITechListBox id=0x{id:x} ix={i} g={} r={left},74,{},523 m=1 bg=0.4,0,0,0 b=3 h=0 fg=0.996078,0.968627,0.12549 tr=1 fh=16 '' n={n} sel={selected}",player_groups[1],left+249);
                for (k, label) in list.labels.iter().take(6).enumerate() {
                    line += &format!("{}'{label}'", if k == 0 { " " } else { "|" });
                }
                out.push(line);
            }
            continue;
        }
        if let Some(id) = snapshot.player_headings.player_row_id(i) {
            if let Some(player) = crate::editor::editor_players::civs::Civilization::row(id) {
                if group < 0 || group == 4 {
                    let row = &snapshot.player_civs[player];
                    let y = if player == 0 { 74 } else { 130 + 26 * (player - 1) };
                    let sel = selection_text(row.highlight);
                    let mut line = format!("  c{i} UIComboBox id=0x{id:x} ix={i} g={} r=325,{y},499,{} m={} bg=0,0,0,0 b=0 h=0 tb=1 fg=0.996078,0.968627,0.12549 tr=1 fh=16 '' lines=1 '{}' n={} sel={sel}",player_groups[0],y+19,u8::from(row.shown),row.label(),row.names().len());
                    for (k, name) in row.names().take(6).enumerate() {
                        line += &format!("{}'{name}'", if k == 0 { " " } else { "|" });
                    }
                    out.push(line);
                }
                continue;
            }
            if let Some(player) = crate::editor::editor_players::engine::EngineChoice::row(id) {
                if group < 0 || group == 4 {
                    let row = snapshot.player_engines[player];
                    let y = 130 + 26 * (player - 1);
                    let sel = selection_text(row.highlight.map(|engine| engine.number()));
                    // The toolkit stored empty strings in these slots. The live UI resolves
                    // localized and manifest labels separately from the raw selection.
                    let mut line = format!("  c{i} UIComboBox id=0x{id:x} ix={i} g={} r=605,{y},779,{} m={} bg=0,0,0,0 b=0 h=0 tb=1 fg=0.996078,0.968627,0.12549 tr=1 fh=16 '' lines=1 '' n={} sel={sel}",player_groups[0],y+19,u8::from(row.shown),row.count);
                    for k in 0..row.count.min(6) {
                        line += if k == 0 { " ''" } else { "|''" };
                    }
                    out.push(line);
                }
                continue;
            }
            if let Some(field) = crate::editor::editor_players::epochs::EpochField::by_id(id) {
                if group < 0 || group == 4 {
                    let row = snapshot.player_epochs[field.row];
                    let (x, y) = field.origin();
                    let lines = field.lines(row, &snapshot.epoch_titles, editor_string);
                    let label = lines.get(field.index(row) as usize).map_or("", String::as_str);
                    let sel = selection_text(field.highlight(row));
                    let mut line = format!("  c{i} UIComboBox id=0x{id:x} ix={i} g={} r={x},{y},{},{} m={} bg=0,0,0,0 b=0 h=0 tb=1 fg=0.996078,0.968627,0.12549 tr=1 fh=16 '' lines=1 '{label}' n={} sel={sel}",player_groups[0],x+174,y+19,u8::from(row.shown),lines.len());
                    for (k, name) in lines.iter().take(6).enumerate() {
                        line += &format!("{}'{name}'", if k == 0 { " " } else { "|" });
                    }
                    if field.start {
                        line += " e3=EESEERust";
                    }
                    out.push(line);
                }
                continue;
            }
            if let Some(row) = crate::editor::editor_players::citizens_row(id & !1) {
                if group < 0 || group == 4 {
                    let settings = snapshot.player_checks[row];
                    let mode = u8::from(settings.show_ai);
                    let [left, y, right, bottom] = settings.citizens.rect;
                    let value = settings.citizens.value;
                    let group_name = &player_groups[0];
                    if id.is_multiple_of(2) {
                        out.push(format!("  c{i} UISlider id=0x{id:x} ix={i} g={group_name} r={left},{y},{right},{bottom} m={mode} bg=0,0,0,0 b=2 h=0 v={value} max=100 e0=UIESliderChange"));
                    } else {
                        out.push(format!("  c{i} UITextLabel id=0x{id:x} ix={i} g={group_name} r=690,{y},739,{bottom} m={mode} bg=0.501961,0,0,0 b=0 h=0 fg=0.996078,0.968627,0.12549 tr=1 fh=16 '' lines=1 '{value}'"));
                    }
                }
                continue;
            }
            use crate::editor::editor_players::PlayerIdentity;
            if let Some(player) = PlayerIdentity::color_row(id) {
                if group < 0 || group == 4 {
                    let identity = &snapshot.player_identities[player];
                    let y = 130 + 26 * (player - 1);
                    out.push(format!(
                        "  c{i} EEUIBColor id=0x{id:x} ix={i} g={} r=110,{y},134,{} m={} bg=1,{} b=3 h=0 fg=none",
                        player_groups[0],
                        y + 24,
                        u8::from(identity.title_shown),
                        colour(identity.rgb())
                    ));
                }
                continue;
            }
            if let Some(player) = PlayerIdentity::title_row(id) {
                if group < 0 || group == 4 {
                    let y = 130 + (player - 1) * 26;
                    let title = PlayerIdentity::title(player, editor_string);
                    let mode = u8::from(snapshot.player_identities[player].title_shown);
                    out.push(format!(
                        "  c{i} UITextLabel id=0x13d ix={i} g={} r=5,{y},104,{} m={mode} bg=0.4,0,0,0 b=0 h=0 fg=0.996078,0.968627,0.12549 tr=1 fh=16 '' lines=1 '{title}'",
                        player_groups[0], y+23
                    ));
                }
                continue;
            }
            if let Some(player) = PlayerIdentity::name_row(id) {
                if group < 0 || group == 4 {
                    let y = 130 + (player - 1) * 26;
                    let identity = &snapshot.player_identities[player];
                    out.push(format!(
                        "  c{i} UIEditBox id=0x{id:x} ix={i} g={} r=145,{y},319,{} m={} bg=0.501961,0,0,0 b=2 h=0 fg=0.996078,0.968627,0.12549 tr=1 fh=16 '' lines=1 '{}'",
                        player_groups[0], y+19, u8::from(identity.name_shown), identity.text()
                    ));
                }
                continue;
            }
            if let Some(field) = crate::editor::editor_players::PlayerResource::by_id(id) {
                if group < 0 || group == 4 {
                    let (x, y) = field.origin();
                    let (shown, text) = field.read(&snapshot.player_resources);
                    out.push(format!(
                        "  c{i} UIEditBox id=0x{id:x} ix={i} g={} r={x},{y},{},{} m={} bg=0.4,0,0,0 b=2 h=0 fg=0.996078,0.968627,0.12549 tr=1 fh=16 '' lines=1 '{text}'",
                        player_groups[0], x+54,y+23,u8::from(shown)
                    ));
                }
                continue;
            }
            if let Some(check) = crate::editor::editor_players::PlayerCheck::by_id(id) {
                if group < 0 || group == 4 {
                    let (x, y) = check.origin();
                    let (shown, on) = check.state(&snapshot.player_checks);
                    out.push(format!(
                        "  c{i} UICheckBox id=0x{id:x} ix={i} g={} r={x},{y},{},{} m={} bg=0,0,0,0 b=0 h=0 k={} label=none",
                        player_groups[0], x + 19, y + 19, u8::from(shown), u8::from(on)
                    ));
                }
                continue;
            }
        }
        if let Some(arrow) = snapshot.player_headings.tech_arrow_at(i) {
            if group < 0 || group == 5 {
                let y = 240 + arrow as u32 * 31;
                out.push(format!(
                    "  c{i} EESEBSelect id=0x{:x} ix={i} g={} r=500,{y},539,{} m=1 bg=1,0,0,0 b=3 h=0 fg=1,1,1 tr=1 fh=16 '{}'",
                    0x156 + arrow as u32, player_groups[1], y+24, arrow.caption()
                ));
            }
            continue;
        }
        if let Some(id) = snapshot.game_options.control_at(i) {
            if group < 0 || group == 8 {
                let options = snapshot.game_options;
                let group_name = &player_groups[2];
                let field = SliderField::by_id(id);
                let slider = match field {
                    Some(SliderField::UnitLimit) => Some(options.population),
                    Some(SliderField::Wonders) => Some(options.wonders),
                    _ => None,
                };
                if let Some(slider) = slider {
                    let [left, y, right, bottom] = slider.rect;
                    let event = if field == Some(SliderField::UnitLimit) { "EESEERust" } else { "UIESliderChange" };
                    out.push(format!("  c{i} UISlider id=0x{id:x} ix={i} g={group_name} r={left},{y},{right},{bottom} m=1 bg=0.4,0,0,0 b=2 h=0 v={} max={} e0={event}",slider.value,slider.max));
                } else if let Some(label) = options.label(id, snapshot.player_counts.count(), editor_string) {
                    let (kind, [left, top, right, bottom], checked) = match id {
                        0x15f => ("UITextLabel", [600, 100, 774, 113], String::new()),
                        0x16a => ("UITextLabel", [725, 114, 774, 127], String::new()),
                        0x161 => ("UITextLabel", [600, 134, 724, 147], String::new()),
                        0x162 => ("UITextLabel", [725, 134, 774, 147], String::new()),
                        0x163 => ("UITextLabel", [600, 152, 774, 165], String::new()),
                        0x165 => ("UITextLabel", [725, 166, 774, 179], String::new()),
                        _ => {
                            let index = GameOptions::rule_by_id(id).unwrap() as usize;
                            let y = 190 + 24 * index;
                            ("UICheckBox", [600, y, 774, y + 19], format!(" k={}", u8::from(options.checks[index])))
                        }
                    };
                    out.push(format!("  c{i} {kind} id=0x{id:x} ix={i} g={group_name} r={left},{top},{right},{bottom} m=1 bg=0.4,0,0,0 b=0 h=0{checked} fg=0.996078,0.968627,0.12549 tr=1 fh=14 '' lines=1 '{label}'"));
                }
            }
            continue;
        }
        if let Some(id) = snapshot.diplomacy.label_at(i) {
            if group < 0 || group == 8 {
                if let Some((label, shown, [left, top, right, bottom])) =
                    snapshot.diplomacy.label(id, snapshot.player_counts.count())
                {
                    out.push(format!(
                        "  c{i} UITextLabel id=0x{id:x} ix={i} g={} r={left},{top},{right},{bottom} m={} bg=0.4,0,0,0 b=0 h=0 fg=0.996078,0.968627,0.12549 tr=1 fh=16 '' lines=1 '{label}'",
                        player_groups[2], u8::from(shown)
                    ));
                }
            }
            continue;
        }
        if let Some(pair) = snapshot.diplomacy.pair_at(i) {
            if group < 0 || group == 8 {
                let [x, y] = pair.origin();
                let last = crate::editor::editor_players::DiplomacyGrid::SIDE - 1;
                out.push(format!(
                    "  c{i} EESEUIBDiplomacy id=0x{:x} ix={i} g={} r={x},{y},{},{} m={} bg=0,0,0,0 b=0 h={} fg=none",
                    pair.id(),
                    player_groups[2],
                    x + last,
                    y + last,
                    u8::from(pair.col() <= snapshot.player_counts.count()),
                    snapshot.diplomacy.stance(pair).help()
                ));
            }
            continue;
        }
        if snapshot.player_headings.is_display_epochs(i) {
            if group < 0 || group == 5 {
                out.push(format!(
                    "  c{i} UICheckBox id=0x15e ix={i} g={} r=5,370,154,389 m=1 bg=0.4,0,0,0 b=0 h=0 k={} fg=0.996078,0.968627,0.12549 tr=1 fh=16 '' lines=1 '{}' e1=EEScreenEvent e2=EEScreenEvent",
                    player_groups[1], u8::from(snapshot.display_epochs),
                    editor_string(string_ids::IDS_DISPLAY_EPOCHS)
                ));
            }
            continue;
        }
        if snapshot.player_headings.is_max_players(i) {
            if group < 0 || group == 4 {
                let counts = snapshot.player_counts;
                let labels = counts.labels(&editor_string(string_ids::IDS_SE_PLAYERS));
                let selected = counts.selection().map_or_else(|| "none".to_owned(), |i| i.to_string());
                let visible = labels.iter().take(6).cloned().collect::<Vec<_>>().join("'|'");
                out.push(format!(
                    "  c{i} EESECBMaxPlayer id=0x15c ix={i} g={} r=5,47,129,66 m=1 bg=0,0,0,0 b=0 h=0 tb=1 fg=0.996078,0.968627,0.12549 tr=1 fh=16 '' lines=1 '{}' n={} sel={selected} '{visible}'",
                    player_groups[0], labels[counts.selection().unwrap_or(0)], labels.len()
                ));
            }
            continue;
        }
        if snapshot.player_headings.is_set_all(i) {
            if group < 0 || group == 4 {
                out.push(format!(
                    "  c{i} EESEPSSetPlayers id=0x144 ix={i} g={} r=5,91,104,115 m=1 bg=1,0,0,0 b=3 h=0 fg=1,1,1 tr=1 fh=16 '{}'",
                    player_groups[0], editor_string(20522)
                ));
            }
            continue;
        }
        if let Some(filter) = snapshot.player_headings.tech_filter_at(i) {
            if group < 0 || group == 5 {
                let y = 220 + filter as u32 * 25;
                out.push(format!(
                    "  c{i} EESERBUnitTypes id=0x{:x} ix={i} g={} r=5,{y},144,{} m=1 bg=0,0,0,0 b=0 h=0 k={} fg=0.996078,0.968627,0.12549 tr=1 fh=16 '' lines=1 '{}' btn fg=none",
                    0x14a + filter as u32, player_groups[1], y+23, u8::from(filter == snapshot.tech_filter), editor_string(filter.string())
                ));
            }
            continue;
        }
        if let Some(page) = snapshot.player_headings.tab_at(i) {
            if group < 0 || matches!(group, 4 | 5 | 8) {
                let x = page as u32 * 150;
                out.push(format!(
                    "  c{i} EESETab id=0x{:x} ix={i} g={} r={x},0,{},24 m=1 bg=1,0,0,0 b=3 h=0 k={} label=none btn fg=1,1,1 tr=1 fh=16 '{}'",
                    page.id(), player_groups.join(","), x+149, u8::from(page == snapshot.player_page), editor_string(page.string())
                ));
            }
            continue;
        }
        if let Some(heading) = snapshot.player_headings.at(i) {
            if group < 0 || group == heading.group {
                let [left, top, right, bottom] = heading.rect;
                let groups = &player_groups[if heading.group == 8 { 2 } else { heading.group as usize - 4 }];
                out.push(format!(
                    "  c{i} UITextLabel id=0x{:x} ix={i} g={groups} r={left},{top},{right},{bottom} m={} bg=0.4,0,0,0 b=0 h=0 fg=0.996078,0.968627,0.12549 tr=1 fh={} '' lines=1 '{}'",
                    heading.id, u8::from(heading.shown), heading.font_height, editor_string(heading.string)
                ));
            }
            continue;
        }
        if FirstRow::at(i) == Some(FirstRow::Help) {
            if group <= 0 {
                let help = &snapshot.help;
                let rect = rect_text(help.rect.map(|v| v as f32));
                let mode = u8::from(help.visible);
                let lines = help.lines.len();
                let mut label = format!("  c{i} UITextLabel id=0x10 ix={i} g={toolbar_group} r={rect} m={mode} bg=1,1,1,1 b=0 h=0 fg=0,0,0 tr=1 fh=14 '' lines={lines}");
                for (k, text) in help.lines.iter().take(4).enumerate() {
                    label += &format!("{}'{text}'", if k == 0 { " " } else { "|" });
                }
                out.push(label);
            }
            continue;
        }
        // The status content and fitted bounds are load-thread timing dependent in a full form dump.
        if FirstRow::at(i) == Some(FirstRow::Status) {
            if group <= 0 {
                out.push(format!("  c{i} the load text g={toolbar_group}"));
            }
            continue;
        }
        if let Some(row) = snapshot.toolbar_start.and_then(|start| ToolbarRow::at(start, i)) {
            if group <= 0 {
                out.push(toolbar_control(i, row, &toolbar_group, &snapshot));
            }
            continue;
        }
        if let Some(row) = unit_control(i, &unit_group, &snapshot) {
            if group < 0 || group as u32 == crate::editor::editor_unit::GROUP {
                out.push(row);
            }
            continue;
        }
        let canvas = if snapshot.elevation_start == Some(i + 1) {
            Some((ElevationRow::GROUP, &elevation_group, "EEUIFSEPaintElevation", 0xa1))
        } else if snapshot.terrain_start.map(|first| first + 6) == Some(i) {
            Some((TerrainRow::GROUP, &terrain_group, "EEUIFSETerrainPaint", 0xcd))
        } else {
            None
        };
        if let Some((page, groups, name, id)) = canvas {
            if group < 0 || group == page {
                let [l, t, r, b] = crate::editor::editor_paint::bounds();
                out.push(format!(
                    "  c{i} {name} id=0x{id:x} ix={i} g={groups} r={l},{t},{r},{b} m=1 bg=0,0,0,0 b=0 h=0"
                ));
            }
            continue;
        }
        if let Some(row) = snapshot.terrain_start.and_then(|first| TerrainRow::at(first, i)) {
            if group < 0 || group == TerrainRow::GROUP {
                out.push(terrain_control(i, row, &terrain_group, snapshot.terrain.mode));
            }
            continue;
        }
        if let Some(row) = snapshot.map_start.and_then(|first| MapRow::at(first, i)) {
            if group < 0 || group == MapRow::GROUP {
                out.push(map_control(i, row, &map_group, &snapshot));
            }
            continue;
        }
        if let Some(row) = snapshot.elevation_start.and_then(|first| ElevationRow::at(first, i)) {
            if group < 0 || group == ElevationRow::GROUP {
                let text = row.text(snapshot.elevation, editor_string);
                out.push(elevation_control(i, row, &elevation_group, snapshot.elevation, &text));
            }
            continue;
        }
        if let Some(row) = snapshot.brush_start.and_then(|first| BrushRow::at(first, i)) {
            if group < 0 || BrushRow::GROUPS.contains(&group) {
                out.push(brush_control(i, row, &brush_groups, snapshot.brush.size, brush_label(row)));
            }
        }
    }
}

/// The players as the player tab writes them: names, colours, civilizations, epochs, resource caps, shared line of
/// sight, game options, the computer players' settings, stances; the world's game options.
pub fn players_digest(out: &mut Vec<String>, sim_world: &mut ee_sim::World) {
    let n = sim_world.rts_record.num_players;
    for p in 0..n {
        let Some(player) = crate::tech_tree::objects::published_player(p as i64, sim_world) else {
            out.push(format!("  player {p} none"));
            continue;
        };
        let saved = gc::records::player_saved(player, sim_world);
        let (cur_epoch, start_epoch, end_epoch) = crate::tech_tree::objects::with_tree(
            crate::tech_tree::objects::player_tree(player, sim_world),
            |t| (t.current_epoch, t.start_epoch, t.end_epoch),
            sim_world,
        );
        let caps: Vec<String> = saved.resource_caps[2..7].iter().map(|&cap| cap.to_string()).collect();
        let enemies: String =
            (0..n as usize).map(|j| (saved.enemies.get(j).map_or(0, |&enemy| enemy as i32)).to_string()).collect();
        let (upgrades, points, shared_los) = ({
            let world = &*sim_world;
            ee_sim::units::player::with_player_in(world, player, |player| {
                let civ = &player.civilization;
                (civ.purchased_upgrades.count, civ.available_points, player.saved.shared_los)
            })
        })
        .unwrap_or_default();
        let mut line = format!(
            "  player {p} '{}' colour={} civ='{}' epochs={},{},{} caps={} los={} upgrades={} points={} enemies={enemies}",
            player_text(Text::Name, player, sim_world),
            colour(gc::pcolor(player, sim_world)),
            player_text(Text::File, player, sim_world),
            cur_epoch,
            start_epoch,
            end_epoch,
            caps.join(","),
            i64::from(shared_los),
            upgrades,
            format_g(points as f64)
        );
        if p > 0 {
            let options = sim_world.game_options.players.get(p as usize - 1);
            let (colour, b36) = options.map_or((0, false), |seat| (seat.fields.color, seat.fields.b36));
            line += &format!(" options={colour},{}", u8::from(b36));
        }
        let c = crate::gamecpp::records::with_player(player, |p| p.objects.computer_player, sim_world);
        if c.is_some() {
            let f = gc::records::with_player(c, |p| p.computer().expect("computer player").fields.clone(), sim_world);
            let flags: String = [
                f.active,
                f.is_cheating,
                f.can_attack,
                f.can_defend,
                f.can_build,
                f.can_explore,
                f.ignore_others,
                f.can_gather,
            ]
            .iter()
            .map(|&k| (k as i64).to_string())
            .collect();
            line += &format!(" ai={flags} citizens={}", format_g(f.citizen_percentage as f64));
        }
        out.push(line);
    }
    let w = sim_world.world_record;
    let rts = sim_world.rts_record;
    let o = &sim_world.game_options.fields;
    out.push(format!(
        "  world max={} population={} wonders={} victory={} teams={} cheats={} improvements={} carbon={} \
             options={},{},{},{},{}",
        w.max_players,
        rts.population_limit,
        w.number_of_wonders_to_win as i32,
        w.victory_enabled as i64,
        w.teams_locked as i64,
        w.cheats_enabled as i64,
        w.unit_improvements_allowed as i64,
        w.using_carbon as i64,
        o.unit_limit as i32,
        o.wonders_for_victory as i32,
        o.victory as i64,
        o.lock_teams as i64,
        o.cheat_codes as i64
    ));
}

/// The editor's load thread drained: every message posted to it so far handled, as
/// EEDataPreLoading::WaitForMessageQueue (its 0x40a sets message_queue_done); the digests that read what it loads
/// (epochs, tech trees, the load text) run after it, so they do not depend on its timing.
pub fn sync_load_thread() {
    x::sync_load_thread();
}

/// The terrain tab: its terrains' and colour types' table ids in order, the selected terrain, the type list (each
/// line's name, preview and colour set), the colour list (each set's size and first colour), their selections, the
/// preview bitmap's texture and corner colours, the paint radios, the controls' display modes, the paint area's
/// centring, the brush group's size, highlight and rectangle.
pub fn terrain_digest(out: &mut Vec<String>) {
    use crate::editor::editor_terrain::*;
    let Some(tab) = x::terrain_tab() else {
        out.push("  terrain selected=0 terrains colors".into());
        return;
    };
    let m = x::editor_snapshot();
    let mut s = format!("  terrain selected={} terrains", m.terrain.kind.map_or(-1, |row| row as i32));
    for id in tab.terrain_ids() {
        s += &format!(" {id}");
    }
    s += " colors";
    for id in tab.colour_ids() {
        s += &format!(" {id}");
    }
    out.push(s);
    let state = m.terrain;
    let mut s = format!("  types n={} sel={}:", tab.entries.len(), selection_text(state.kind));
    for (k, (name, _)) in tab.entries.iter().enumerate() {
        let texture = m.terrain_active && tab.previews.get(k).is_some_and(Option::is_some);
        s += &format!(" '{name}'{}{}", if texture { "t" } else { "-" }, tab.sets[k]);
    }
    out.push(s);
    let mut s = format!("  colorsets n={} sel={}:", tab.ramps.len(), selection_text(state.colour));
    for ramp in &tab.ramps {
        s += &format!(" {}", ramp.len());
        if let Some(first) = ramp.first() {
            s += &format!("/{}", colour(*first));
        }
    }
    out.push(s);
    let corners = m.terrain_preview.as_ref().map_or([[1.; 3]; 4], |p| p.corners);
    let mut s = format!(
        "  preview texture={} corners {} {} {} {} modes",
        u8::from(m.terrain_preview.is_some()),
        colour(corners[0]),
        colour(corners[1]),
        colour(corners[2]),
        colour(corners[3])
    );
    for row in
        [TerrainRow::TypeLabel, TerrainRow::Types, TerrainRow::ColourLabel, TerrainRow::Colours, TerrainRow::Preview]
    {
        s += &format!(" {}", u8::from(row.visible(state.mode)));
    }
    s += &format!(
        " radios {}{}",
        u8::from(state.mode == TerrainPaintMode::Terrain),
        u8::from(state.mode == TerrainPaintMode::Bulldozer)
    );
    s += &format!(" centered={}", u8::from(m.terrain_centered));
    let brush = m.brush;
    out.push(format!("{s} {}", brush_text(brush)));
}

pub(crate) fn brush_text(brush: crate::editor::editor_form::EditorBrush) -> String {
    format!(
        "brush size={} shown={} centered={} rect={}",
        brush.size,
        u8::from(brush.shown),
        u8::from(brush.centered),
        rect_text(brush.rect)
    )
}

/// The player tab's two tech lists: each one's techs (ids, in order), lines, selection and the lines CopyData marks.
pub fn tech_digest(out: &mut Vec<String>, sim_world: &ee_sim::World) {
    use crate::editor::editor_players::tech::Side;
    let model = x::editor_snapshot();
    for side in Side::ALL {
        let id = side.id();
        let list = &model.tech_lists[side as usize];
        let mut s = format!(
            "  techs {id} n={} lines={} sel={} marked",
            list.ids.len(),
            list.labels.len(),
            selection_text(list.selected.map(|i| i as u32))
        );
        #[cfg(not(test))]
        for row in
            crate::editor::editor_players::tech::live::marks(list, side, model.player_selector.player(), sim_world)
        {
            s += &format!(" {row}");
        }
        s += " ids";
        for t in list.ids.iter() {
            s += &format!(" {}", t.raw());
        }
        out.push(s);
        let mut s = "  lines".to_string();
        for (k, label) in list.labels.iter().enumerate() {
            s += &format!("{}'{label}'", if k == 0 { " " } else { "|" });
        }
        out.push(s);
    }
}

/// Stable prefix shared with the model replay of the editor script.
pub(crate) fn form_header(state: &crate::editor::editor_form::EditorModel, units: &str) -> String {
    format!(
        "  form tab={} eg={} on={} cargo={} sel=[{units}] b={}{} sw={} sus={} hid={} exit={}",
        state.current_tab as i32,
        state.entity_group as i32,
        u8::from(state.entity_group_enabled),
        state.cargo_units as i32,
        u8::from(state.b2b1),
        u8::from(state.b2b2),
        u8::from(state.switching),
        u8::from(state.suspended),
        u8::from(state.ui_hidden),
        u8::from(state.exit_after_save),
    )
}

/// The editor form's own state: its tab and control group, the selection and its cargo count, its flags, the mini
/// map's, help label's and load text's display modes (the load text's text after the load thread is idle), the
/// brush highlight, the saved view and panel rectangles, the edge scroll's edges.
pub fn form_state(out: &mut Vec<String>, sim_world: &ee_sim::World) {
    // The driver drained the loader before queuing this read. Waiting here
    // would block the worker on the world held by this UI command.
    let mut units = String::new();
    for (i, u) in x::selected_units(sim_world).enumerate() {
        units += if i == 0 { "" } else { "," };
        if u.is_none() {
            units += "null";
        } else {
            units += &(gc::unit_id(u, sim_world) as u32).to_string();
            units += if crate::gamecpp::records::with_unit(u, |rec| rec.rts.is_editor_selected, sim_world) {
                ""
            } else {
                "!"
            };
        }
    }
    let state = x::editor_snapshot();
    let mut line = format!(
        "{} mini={} help={} load={} hl={} view={} panel={} edges={}",
        form_header(&state, &units),
        u8::from(state.minimap_visible),
        u8::from(state.help.visible),
        u8::from(state.status.visible),
        u8::from(state.brush.shown),
        rect_text(state.saved_view),
        rect_text(state.panel),
        rect_text(x::scroll_edges())
    );
    if state.status.visible {
        let text = &state.status.text;
        line += &format!(" fg=0.996078,0.968627,0.12549 tr=1 fh=11 '{text}' lines=1 '{text}'");
    }
    out.push(line);
    let mut groups = "  groups".to_string();
    for group in 0..crate::editor::editor_form::EDITOR_GROUP_COUNT {
        groups += if state.group_enabled(group) { " 1" } else { " 0" };
    }
    out.push(groups);
}

/// The trigger-only save's report: a fixed set of changes first with `setup` (a trigger off, looping, timed and
/// described; a NOT and an OR; a wrapper past the conditions and one past the effects; a looping trigger's effect
/// naming the class; an effect of no type; an object in an effect's list, one a parent, an area an object's and one
/// an effect's), then the save's result and ScenarioTriggers.txt's lines.
pub fn trigger_report(setup: bool, out: &mut Vec<String>, sim_world: &mut ee_sim::World) {
    if setup {
        Setup::Report.run(sim_world);
    }
    // (0 when saved, as the script's expected output has it)
    out.push(format!("  result {}", i32::from(!x::save_triggers(sim_world))));
    let startup =
        [ee_base::ustring::startup_path(false).bytes(), ee_base::ustring::startup_path(true).bytes()].concat();
    let game_path = String::from_utf8_lossy(&startup).into_owned() + "ScenarioTriggers.txt";
    let native_path = ee_base::plat_core::path::native_path(game_path.as_bytes())
        .unwrap_or_else(|_| std::path::PathBuf::from(&game_path));
    let Ok(bytes) = std::fs::read(&native_path) else {
        out.push("  no report".into());
        return;
    };
    let mut line: Vec<u8> = Vec::new();
    for &c in &bytes {
        if c == b'\n' {
            out.push(format!("  | {}", String::from_utf8_lossy(&line)));
            line.clear();
        } else if c == b'\r' {
            line.extend_from_slice(b"<CR>");
        } else {
            line.push(c);
        }
    }
    if !line.is_empty() {
        out.push(format!("  | {}<no LF>", String::from_utf8_lossy(&line)));
    }
}

/// The trigger tab's open trigger: the sub-screen's selection, then the trigger's flags, timer, conditions (not,
/// condition, operator) and effects (delay, effect, operator).
pub fn trigger_digest(_owner: &'static crate::sim_world::WorldCell, out: &mut Vec<String>, sim_world: &ee_sim::World) {
    let (selection, has) = x::sub_selection(TriggerSubScreen::Triggers);
    out.push(format!("  trigger selection={selection} has={}", has as i32));
    (|world: &ee_sim::World| {
        let lists = ee_sim::scenario::store::ScenarioLists::current(world);
        let index = selection as u32 as usize;
        let Some(trigger) = lists.trigger(index) else {
            out.push("  trigger none".into());
            return;
        };
        let mut conditions = String::new();
        for i in 0..trigger.conditions.items.len() {
            let c = lists.trigger_condition(index, i).expect("live condition entry");
            conditions += &format!(
                "{}{}{}/{}",
                if i == 0 { "" } else { "," },
                if c.is_not { "!" } else { "" },
                c.value,
                c.operator.code()
            );
        }
        let mut effects = String::new();
        for i in 0..trigger.effects.items.len() {
            let e = lists.trigger_effect(index, i).expect("live effect entry");
            effects +=
                &format!("{}{}:{}/{}", if i == 0 { "" } else { "," }, e.delay, e.effect_index, e.operator.code());
        }
        let name = String::from_utf8_lossy(&trigger.name.bytes_vec()).into_owned();
        let text = String::from_utf8_lossy(&trigger.text.bytes_vec()).into_owned();
        let f = &trigger.fields;
        out.push(format!(
            "  trigger '{}' text='{}' on={} duration={} looping={} cinematic={} conditions={conditions} effects={effects}",
            name,
            text,
            f.is_on as i32,
            f.condition_duration,
            f.is_looping as i32,
            f.is_in_cinematic as i32
        ));
    })(sim_world);
}

/// The trigger tab's open object: the sub-screen's selection, then the scenario object's fields.
pub fn object_digest(
    owner: &'static crate::sim_world::WorldCell,
    out: &mut Vec<String>,
    sim_world: &mut ee_sim::World,
) {
    let (selection, has) = x::sub_selection(TriggerSubScreen::Objects);
    let object = sm_list(ScenarioElementKind::Objects, sim_world).get(selection.wrapping_add(1) as u32 as usize);
    out.push(format!("  object selection={selection} has={}", has as i32));
    let Some(&o) = object else {
        out.push("  object none".into());
        return;
    };
    let row = sim_world.scenario().element(o).and_then(|row| row.as_object());
    let units: Vec<String> = row.iter().flat_map(|object| &object.units.items).map(|&unit| unit.to_string()).collect();
    let name = x::text(owner, RecordText::ObjectName, o, sim_world);
    {
        let f = fields(owner, o, sim_world).object().unwrap();
        out.push(format!(
            "  object '{}' map={} units={} count={},{} dynamic={} owner={} family={} class={} parent={} \
             checks={},{},{},{},{},{} area={} near={},{} attribute={},{},{},{} visible={} state={} selected={}",
            name,
            f.is_select_on_map as i32,
            units.join(","),
            f.min_count,
            f.max_count,
            f.is_dynamic as i32,
            f.owner,
            f.family,
            f.class,
            f.parent,
            f.in_area_check,
            f.near_check,
            f.has_attribute_check,
            f.visible_by_check,
            f.has_state_check,
            f.selected_by_check,
            f.area,
            f.near_mode,
            f.near_object,
            f.attribute,
            f.attribute_min,
            f.attribute_max,
            f.is_attribute_percent as i32,
            f.visible_by_player,
            f.state,
            f.selected_by_player
        ));
    }
}

/// The condition has trailing alignment padding. Emit only the sixteen numeric fields and six flags.
fn condition_numbers(f: &EeScenarioConditionFields) -> String {
    let words = [
        f.kind,
        f.operator,
        f.difficulty,
        f.diplomacy,
        f.attribute,
        f.other_attribute,
        f.technology as u32,
        f.amount,
        f.object_index,
        f.player,
        f.other_player,
        f.min_time,
        f.max_time,
        f.hour,
        f.trigger,
        f.id,
    ];
    let flags = [
        f.is_trigger_on,
        f.has_trigger_fired,
        f.uses_difficulty,
        f.uses_elapsed_time,
        f.uses_hour,
        f.uses_player_attribute,
    ];
    let mut text = word_list(&words);
    text.push_str(" b");
    for flag in flags {
        text.push(if flag { '1' } else { '0' });
    }
    text
}

/// The effect digest includes twelve flags, packed four per little-endian word.
fn effect_numbers(f: &EeScenarioEffectFields) -> String {
    let [flags0, flags1, flags2] = [
        [f.is_on, f.uses_target_area, f.is_attack, f.uses_favorites],
        [f.is_add_target, f.b18d, f.is_clear_text, f.uses_location_area],
        [f.uses_percent, f.is_add_technology, f.uses_place_area, f.b193],
    ]
    .map(|group| u32::from_le_bytes(group.map(u8::from)));
    word_list(&[
        f.player_attribute,
        f.diplomacy,
        f.uld0,
        f.message_player,
        f.new_owner,
        f.player,
        f.diplomacy_player,
        f.ai_action,
        f.ai_attribute,
        f.ai_toggle,
        f.media_action,
        f.ulf4,
        f.player_action,
        f.trigger_state,
        f.kind,
        f.object_action,
        f.attribute_mode,
        f.technology as u32,
        f.float_value.to_bits(),
        f.int_value1 as u32,
        f.int_value2 as u32,
        f.attribute_player as u32,
        f.target_area,
        f.target_object,
        f.placed_effect,
        f.place_area,
        f.place_object,
        f.daylight_hour,
        f.cycle_time,
        f.game_action,
        f.duration,
        f.text_object,
        f.attribute,
        f.attribute_amount,
        f.attribute_unit_type,
        f.attribute_unit,
        f.object,
        f.stance,
        f.task_action,
        f.task_area,
        f.task_object,
        f.civ_points,
        f.player_attribute_mode,
        f.player_attribute_amount,
        f.location_area,
        f.location_object,
        f.trigger,
        f.id,
        flags0,
        flags1,
        flags2,
    ])
}

/// Every condition: its numbers (EeScenarioConditionFields' words, then its six flags) and texts.
pub fn condition_state(owner: &'static crate::sim_world::WorldCell, out: &mut Vec<String>, sim_world: &ee_sim::World) {
    for (i, &c) in sm_list(ScenarioElementKind::Conditions, sim_world).iter().enumerate() {
        let f = fields(owner, c, sim_world).condition().unwrap();
        let mut s =
            format!("  condition {} '{}' n", num(i as u32), x::text(owner, RecordText::ConditionName, c, sim_world));
        s += &condition_numbers(&f);
        s += &format!(
            " text '{}' chat '{}'",
            x::text(owner, RecordText::ConditionText, c, sim_world),
            x::text(owner, RecordText::ConditionChat, c, sim_world)
        );
        out.push(s);
    }
}

/// Every effect: its numbers (EeScenarioEffectFields' words), texts and objects.
pub fn effect_state(owner: &'static crate::sim_world::WorldCell, out: &mut Vec<String>, sim_world: &mut ee_sim::World) {
    for (i, &e) in sm_list(ScenarioElementKind::Effects, sim_world).iter().enumerate() {
        let f = fields(owner, e, sim_world).effect().unwrap();
        let mut s = format!("  effect {} '{}' n", num(i as u32), x::text(owner, RecordText::EffectName, e, sim_world));
        s += &effect_numbers(&f);
        s += &format!(
            " new '{}' msg '{}' file '{}' desc '{}' text '{}' objects",
            x::text(owner, RecordText::EffectNewName, e, sim_world),
            x::text(owner, RecordText::EffectMessage, e, sim_world),
            x::text(owner, RecordText::EffectFile, e, sim_world),
            x::text(owner, RecordText::EffectDescription, e, sim_world),
            x::text(owner, RecordText::EffectText, e, sim_world)
        );
        let row = sim_world.scenario().element(e).and_then(|row| row.as_effect());
        for &object in row.iter().flat_map(|effect| &effect.objects.items) {
            s += &format!(" {}", num(object));
        }
        out.push(s);
    }
}

/// " %lx" per 32-bit word.
fn word_list(words: &[u32]) -> String {
    words.iter().map(|word| format!(" {word:x}")).collect()
}

/// The first `limit` bytes of `text`, cut back to a whole UTF-8 character.
pub fn head_of(text: &[u8], limit: usize) -> &[u8] {
    let mut n = text.len().min(limit);
    while n > 0 && n < text.len() && (text[n] & 0xC0) == 0x80 {
        n -= 1;
    }
    &text[..n]
}

/// Preserve the original 1024-byte fgets buffer. A newline counts toward
/// the 1023-byte payload, even when it occupies a separate read.
fn append_export_lines(out: &mut Vec<String>, text: &[u8]) {
    for line in text.split_inclusive(|&b| b == b'\n') {
        for chunk in line.chunks(1023) {
            let chunk = ee_base::ustring::until_nul(chunk);
            let end = chunk.iter().rposition(|&b| !matches!(b, b'\n' | b'\r')).map_or(0, |i| i + 1);
            out.push(format!("  | {}", String::from_utf8_lossy(&chunk[..end])));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn script_setup_keeps_pending_effects_separate_and_the_timed_queue_sorted() {
        use ScenarioElementKind::*;
        let mut store = ScenarioStore::new();
        let manager = store.new_manager();
        for kind in [Triggers, Effects, Conditions, Objects, Areas] {
            for _ in 0..4 {
                let id = store.new_element(kind);
                store.manager_mut(manager).unwrap().lists.list_mut(kind).push(id);
            }
        }
        Setup::Fill.apply(&mut store, manager);
        Setup::Text.apply(&mut store, manager);
        Setup::Report.apply(&mut store, manager);
        let m = store.manager(manager).unwrap();
        let first = m.lists.list(Triggers)[0];
        let trigger = store.element(first).unwrap().as_trigger().unwrap();
        assert_eq!(trigger.name.bytes(), b"Report One");
        assert_eq!(store.cond_entry(trigger.conditions.items[1]).unwrap().value, 7);
        let source = store.element(m.lists.list(Effects)[1]).unwrap().as_effect().unwrap();
        assert_eq!(source.description.bytes(), "Briefing ü\nsecond line".as_bytes());
        assert_eq!(source.objects.items, [1, 3, 1]);
        let pending = store.element(m.lists.list(Pending)[0]).unwrap().as_effect().unwrap();
        assert_eq!(pending.objects.items, [1, 3]);
        let mut out = Vec::new();
        write_lists(&store, m, &mut out);
        assert!(out.iter().any(|line| line.starts_with("  pending 4 ") && line.ends_with(" list 1 3")));
        assert!(out.iter().any(|line| line == "  timed 3@1000 2@2000 1@3000 0@4000"));
    }

    #[test]
    fn scenario_numbers_preserve_signed_words_float_bits_and_flag_packing() {
        let c = EeScenarioConditionFields {
            technology: -1,
            id: 42,
            is_trigger_on: true,
            uses_player_attribute: true,
            ..Default::default()
        };
        assert_eq!(condition_numbers(&c), " 0 0 0 0 0 0 ffffffff 0 0 0 0 0 0 0 0 2a b100001");
        let e = EeScenarioEffectFields {
            float_value: -0.0,
            int_value1: -2,
            id: 42,
            is_on: true,
            uses_favorites: true,
            b18d: true,
            b193: true,
            ..Default::default()
        };
        let text = effect_numbers(&e);
        let words: Vec<_> = text.split_whitespace().collect();
        assert_eq!(words.len(), 51);
        assert_eq!(&words[18..20], ["80000000", "fffffffe"]);
        assert_eq!(&words[47..], ["2a", "1000001", "100", "1000000"]);
    }

    #[test]
    fn export_lines_preserve_fgets_boundaries_and_c_string_termination() {
        let mut out = Vec::new();
        append_export_lines(&mut out, b"");
        assert!(out.is_empty());
        append_export_lines(&mut out, b"one\r\n\nfoo\0ignored\nlast");
        assert_eq!(out, ["  | one", "  | ", "  | foo", "  | last"]);
        for n in [1022, 1023] {
            out.clear();
            let text = "x".repeat(n);
            append_export_lines(&mut out, format!("{text}\n").as_bytes());
            assert_eq!(out[0], format!("  | {text}"));
            if n == 1023 {
                assert_eq!(out[1..], ["  | "]);
            } else {
                assert_eq!(out.len(), 1);
            }
        }
    }

    #[test]
    fn effect_list_dump_tracks_visible_transfers_and_preserves_unresolved_targets() {
        let mut model = crate::editor::editor_form::EditorModel::default();
        let group = &mut model.trigger_draft.military;
        group.load(vec![vec![], b"Base".to_vec(), b"Tower".to_vec(), b"Camp".to_vec()], vec![2, 99]);
        let dump = |model: &crate::editor::editor_form::EditorModel| {
            let mut out = Vec::new();
            trigger_controls(model, false, &mut out);
            out.into_iter().filter(|line| line.starts_with("  list")).collect::<Vec<_>>()
        };
        assert_eq!(dump(&model), ["  list0 mode=0 lines=2 'Base', 'Camp'", "  list1 mode=0 lines=1 'Tower'"]);
        model.trigger_draft.military.visible = true;
        model.trigger_draft.military.move_line(0, 1);
        assert_eq!(dump(&model), ["  list0 mode=1 lines=1 'Base'", "  list1 mode=1 lines=2 'Tower', 'Camp'"]);
        assert_eq!(model.trigger_draft.military.added, [2, 3, 99]);
        model.trigger_draft.military.move_line(1, 0);
        assert_eq!(dump(&model), ["  list0 mode=1 lines=2 'Base', 'Tower'", "  list1 mode=1 lines=1 'Camp'"]);
    }

    #[test]
    fn unit_controls_reflect_the_active_editor_filters() {
        use crate::editor::editor_unit::{UnitFilter, UnitPalette};
        let mut m = crate::editor::editor_form::EditorModel { unit_start: Some(55), ..Default::default() };
        assert!(unit_control(56, "6d", &m).unwrap().contains("g=6d r=0,30,139,49 m=1 bg=0.4,0,0,0 b=0 h=0 k=0"));
        UnitFilter::World.select(&mut m.unit_filters);
        UnitFilter::SORTS[1].select(&mut m.unit_filters);
        m.unit_palette = UnitPalette::Naval;
        for (slot, checked) in [(56, 1), (57, 0), (59, 0), (61, 1), (66, 0), (67, 1), (68, 0)] {
            assert!(unit_control(slot, "6", &m).unwrap().contains(&format!(" k={checked} ")));
        }
        assert!(unit_control(65, "6", &m).unwrap().contains("EEUIFSELBUnitList id=0x3f1"));
        assert!(unit_control(71, "6", &m).unwrap().contains("EEUIFSEBRotation id=0x3f5"));
        assert!(unit_control(74, "6d", &m).unwrap().contains("EEUICPortrait id=0x41a ix=74 g=6d r=6,619,36,649 m=0"));
        assert!(unit_control(95, "6", &m).unwrap().contains("r=175,714,222,730 m=0"));
        assert!(unit_control(96, "6", &m).unwrap().contains("id=0x430"));
        assert_eq!(unit_control(97, "6", &m), None);
    }

    #[test]
    fn chunk_lines() {
        assert_eq!(chunk_text(5, 0, b"x"), "5 result=0 (differs by run)");
        assert_eq!(chunk_text(2, 0, b""), "2 result=0 bytes=0 14650fb0739d0383");
        assert!(chunk_by_run(12) && !chunk_by_run(2));
    }

    #[test]
    fn formats() {
        assert_eq!(g(0.5), "0.5");
        assert_eq!(rect_text([0.0, 1.5, 100.0, 2.0]), "0,1.5,100,2");
        assert_eq!(colour([1.0, 0.25, 0.0]), "1,0.25,0");
        assert_eq!(f6(1.5), "1.500000");
        assert_eq!(strip_class("class UIButton".into()), "UIButton");
        assert_eq!(strip_class("UIButton".into()), "UIButton");
        assert_eq!(word_list(&[1, u32::MAX]), " 1 ffffffff");
    }

    #[test]
    fn heads_and_files() {
        assert_eq!(head_of("ab\u{fc}".as_bytes(), 3), b"ab");
        assert_eq!(head_of(b"abc", 60), b"abc");
        let long = text_file_content(4);
        assert!(long.starts_with(b"{2_History}\n") && long.ends_with(b"\n\n"));
        assert_eq!(long.len(), 12 + 601 + 511 + 27 + 509 + 5 + 10 + 513);
        assert!(text_file_content(3).is_empty());
        assert!(text_file_content(0).ends_with(b"Bob \xc3\xbc}\n"));
    }
}
