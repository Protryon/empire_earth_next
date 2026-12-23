//! TEST ONLY: the scripted scenario editor's steps (EE-SIM.exe --editor-script; was EESimEditor.cpp's
//! `EESimEditorStep`): one script line's command built and run as a step on the UI thread (the host's
//! `ee_simcpp_sed_run`: an action of its own in the UI thread's action queue, so under the UI copy lock and the
//! world's write lock, as every editor action runs, then a marker; the clock pinned by step). The language is
//! [`super::editor`]'s; the C++ objects are reached through [`super::sed_host`].
#![allow(clippy::unnecessary_cast)] // c_long and c_ulong are 32 bits on Windows, 64 on LP64

#[cfg(not(test))]
use crate::editor::editor_groups::EditorPage;
use crate::editor::editor_instructions::{MediaFile, TextField};
use crate::editor::editor_map::{MapChoice, MapEdit, MapLevel, MapRow};
use crate::editor::editor_players::options::GameOptions;
#[cfg(not(test))]
use crate::editor::editor_players::SliderField;
use crate::gamecpp as gc;
use crate::gamecpp::game_actions_cpp_host::GameAction;
use std::sync::Mutex;

use ee_base::math::transform::RotationOrder;
use ee_base::math::types::GeTransformation;
use ee_render::cformat::{atof, strtoul_0};
use ee_sim::ids::SavedUnitId;
#[cfg(not(test))]
use ee_sim::ids::{ClassId, PlayerId};

use super::editor::Step;
use super::options::c_atol;
use super::sed_digest::{self as d, g, head_of, rect_text};
use super::sed_host::{self as x, h, hf, hs, ht, EeSimDriverSed as O};
use crate::editor::editor_form::FormCommand;
use crate::editor::editor_tscreen::TriggerCommand;
use crate::editor::editor_tsubs::TriggerSubScreen;
use crate::editor::editor_whole::SewKind;
#[cfg(not(test))]
use crate::editor::editor_whole::{SewGate, SewWall};
use crate::gamecpp::editor_actions_host::sea_new;
#[cfg(not(test))]
use crate::hud::hud_ctl::EeScreensPoint;
#[cfg(not(test))]
use crate::input::placement_ffi;

// the editor's long-lived actions (the tabs keep one of each and post it again)
static ROTATE: Mutex<Option<GameAction>> = Mutex::new(None);
static MOVE: Mutex<Option<GameAction>> = Mutex::new(None);
static PLACE: Mutex<Option<GameAction>> = Mutex::new(None);

/// The action in `slot`, made of `kind` the first time.
fn kept(slot: &Mutex<Option<GameAction>>, kind: SewKind, sim_world: &mut ee_sim::World) -> GameAction {
    if let Some(action) = made(slot) {
        return action;
    }
    let action = sea_new(kind, sim_world);
    *slot.lock().unwrap() = Some(action.share());
    action
}

/// The action in `slot`, when there is one yet.
fn made(slot: &Mutex<Option<GameAction>>) -> Option<GameAction> {
    slot.lock().unwrap().as_ref().map(GameAction::share)
}

// the paints (kSEAPaint*)
use crate::editor::editor_actions::SePaintKind;
// the messages (ee/EEMessageID.h)
const MESSAGE_SELECT_UNIT: i64 = 0x48;
const MESSAGE_ADD_UNIT_TO_SELECTED_GROUP: i64 = 0x49;
const MESSAGE_UNSELECT_ALL_UNITS: i64 = 0x4b;
const MESSAGE_SELECT_UNITS: i64 = 0x4e;
const MESSAGE_ADD_UNITS_TO_SELECTED_GROUP: i64 = 0x4f;
const MESSAGE_ADD_AND_REMOVE_UNITS: i64 = 0x50;
const MESSAGE_ALWAYS_ADD_UNIT_TO_SELECTED_GROUP: i64 = 0x76;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TriggerSlider {
    Hour,
    Effect(usize),
}

/// Scripts address controls by either their resource IDs or their original form indices.
fn trigger_slider(word: &str, effect_start: Option<u32>) -> Option<TriggerSlider> {
    use crate::editor::editor_tscreen::sliders::{COUNT, FIRST};
    let index = match word.strip_prefix('%').map(strtoul_0) {
        Some(x::CONDITION_HOUR_INDEX) => return Some(TriggerSlider::Hour),
        Some(index) => index.checked_sub(effect_start?)?,
        None => match strtoul_0(word) {
            0x942 => return Some(TriggerSlider::Hour),
            id => id.checked_sub(FIRST)?,
        },
    };
    (index < COUNT as u32).then_some(TriggerSlider::Effect(index as usize))
}

/// The former trigger tab radios occupied logical indices 98..=102.
fn trigger_radio(word: &str) -> Option<TriggerSubScreen> {
    match word.strip_prefix('%') {
        Some(index) => TriggerSubScreen::ALL.get(strtoul_0(index).checked_sub(98)? as usize).copied(),
        None => TriggerSubScreen::from_tab_control(strtoul_0(word)),
    }
}

/// Scripts use the index of the old radio control or its control id.
fn object_radio(word: &str) -> Option<crate::editor::editor_object::ObjectMode> {
    use crate::editor::editor_object::ObjectMode;
    match word.strip_prefix('%') {
        Some(index) => match strtoul_0(index) {
            228 => Some(ObjectMode::Map),
            229 => Some(ObjectMode::Specification),
            _ => None,
        },
        None => match strtoul_0(word) {
            0x834 => Some(ObjectMode::Map),
            0x835 => Some(ObjectMode::Specification),
            _ => None,
        },
    }
}

/// What a script word addresses on the Instructions tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum InstructionControl {
    Text(TextField),
    Media(MediaFile),
    Import,
    Export,
}

/// The Instructions controls retain their original script indices. Hints and History share the retail id 0x457.
fn instruction_control(word: &str, first: u32) -> Option<InstructionControl> {
    use ee_render::cformat::strtoul_0;
    use InstructionControl::{Export, Import, Media, Text};
    if let Some(index) = word.strip_prefix('%') {
        return Some(match strtoul_0(index).checked_sub(first)? {
            7 => Text(TextField::Instructions),
            8 => Text(TextField::Aftermath),
            9 => Text(TextField::Hints),
            10 => Text(TextField::History),
            11 => Media(MediaFile::Map),
            12 => Media(MediaFile::Movie),
            13 => Media(MediaFile::Sound),
            14 => Import,
            15 => Export,
            17 => Text(TextField::Localization),
            _ => return None,
        });
    }
    match strtoul_0(word) {
        0x458 => Some(Import),
        0x459 => Some(Export),
        id => TextField::by_id(id).map(Text).or_else(|| MediaFile::by_id(id).map(Media)),
    }
}

#[test]
fn instructions_script_addresses_are_relative_to_the_tab() {
    use InstructionControl::{Export, Media, Text};
    assert_eq!(instruction_control("0x453", 896), Some(Text(TextField::Instructions)));
    assert_eq!(instruction_control("0x455", 896), Some(Text(TextField::Aftermath)));
    assert_eq!(instruction_control("0x44f", 896), Some(Media(MediaFile::Movie)));
    assert_eq!(instruction_control("0x459", 896), Some(Export));
    assert_eq!(instruction_control("%889", 896), None);
    assert_eq!(instruction_control("%889", 880), Some(Text(TextField::Hints)));
    assert_eq!(instruction_control("%906", 896), Some(Text(TextField::History)));
}

#[cfg(not(test))]
fn instruction_word(word: &str) -> Option<InstructionControl> {
    instruction_control(word, super::sed_host::editor_snapshot().instructions.first_index)
}

fn object_number(word: &str) -> Option<crate::editor::editor_object::ObjectNumber> {
    use crate::editor::editor_object::ObjectNumber;
    match (word, strtoul_0(word)) {
        ("%231", _) | (_, 0x837) => Some(ObjectNumber::Minimum),
        ("%233", _) | (_, 0x838) => Some(ObjectNumber::Maximum),
        ("%253", _) | (_, 0x84a) => Some(ObjectNumber::AttributeMin),
        ("%255", _) | (_, 0x84c) => Some(ObjectNumber::AttributeMax),
        _ => None,
    }
}

fn object_category(word: &str) -> Option<crate::editor::editor_object::ObjectCategory> {
    use crate::editor::editor_object::ObjectCategory;
    match word.strip_prefix('%').map(strtoul_0) {
        Some(238) => Some(ObjectCategory::Family),
        Some(240) => Some(ObjectCategory::Class),
        None if strtoul_0(word) == 0x841 => Some(ObjectCategory::Class),
        _ => None,
    }
}

fn object_reference(word: &str) -> Option<crate::editor::editor_object::ObjectReference> {
    use crate::editor::editor_object::ObjectReference;
    match word.strip_prefix('%').map(strtoul_0) {
        Some(242) => Some(ObjectReference::Parent),
        Some(246) => Some(ObjectReference::Area),
        Some(249) => Some(ObjectReference::Near),
        Some(_) => None,
        None if strtoul_0(word) == 0x849 => Some(ObjectReference::Near),
        None => ObjectReference::from_id(strtoul_0(word)),
    }
}

fn object_player(word: &str) -> Option<crate::editor::editor_object::ObjectPlayer> {
    use crate::editor::editor_object::ObjectPlayer;
    match word.strip_prefix('%').map(strtoul_0) {
        Some(236) => Some(ObjectPlayer::Owner),
        Some(259) => Some(ObjectPlayer::VisibleBy),
        Some(263) => Some(ObjectPlayer::SelectedBy),
        Some(_) => None,
        // Owner, family and class shared an ID. A lookup by ID still selects class.
        None if strtoul_0(word) == 0x841 => None,
        None => ObjectPlayer::from_id(strtoul_0(word)),
    }
}

fn object_choice(word: &str) -> Option<crate::editor::editor_object::ObjectChoice> {
    use crate::editor::editor_object::ObjectChoice;
    match word.strip_prefix('%').map(strtoul_0) {
        Some(248) => Some(ObjectChoice::Proximity),
        Some(251) => Some(ObjectChoice::Attribute),
        Some(261) => Some(ObjectChoice::State),
        Some(_) => None,
        // Form::control_by_id searches backwards. ID 0x849 selected the later
        // near-object list, so only the indexed slot selects proximity.
        None if strtoul_0(word) == 0x849 => None,
        None => ObjectChoice::from_id(strtoul_0(word)),
    }
}

fn object_filter(word: &str) -> Option<crate::editor::editor_object::ObjectFilter> {
    use crate::editor::editor_object::ObjectFilter;
    match word.strip_prefix('%').map(strtoul_0) {
        Some(245) => Some(ObjectFilter::Area),
        Some(247) => Some(ObjectFilter::Near),
        Some(250) => Some(ObjectFilter::Attribute),
        Some(258) => Some(ObjectFilter::VisibleBy),
        Some(260) => Some(ObjectFilter::HasState),
        Some(262) => Some(ObjectFilter::SelectedBy),
        Some(_) => None,
        None => ObjectFilter::from_id(strtoul_0(word)),
    }
}

fn object_flag(word: &str) -> Option<crate::editor::editor_object::ObjectFlag> {
    use crate::editor::editor_object::ObjectFlag;
    match (word, strtoul_0(word)) {
        ("%234", _) | (_, 0x844) => Some(ObjectFlag::Dynamic),
        ("%257", _) | (_, 0x857) => Some(ObjectFlag::Percent),
        _ => None,
    }
}

/// Scripted list selection clamps the requested index before calling SelectEntry, even
/// when that leaves the selection unchanged. A stale iced click is handled separately.
fn scripted_trigger_row(requested: u32, count: usize) -> Option<u32> {
    Some(requested.min(count.checked_sub(1)? as u32))
}

// the sub-screens' (EE_SCREENS_SESC_*)

/// An identity transformation turned by `yaw` (SetOrientationYPR) and put at (x, y, z) (SetPosition).
fn placed(yaw: f32, x: f32, y: f32, z: f32) -> GeTransformation {
    let mut t = GeTransformation::IDENTITY;
    t.set_orientation(RotationOrder::Ypr, yaw, 0.0, 0.0);
    t.m[0][3] = x;
    t.m[1][3] = y;
    t.m[2][3] = z;
    t
}

/// A tile's height, 0 off the map.
fn tile_height(tx: i32, ty: i32, sim_world: &ee_sim::World) -> f32 {
    let tile = crate::gamecpp::map::map_tile(crate::gamecpp::map::map_in(sim_world), tx as i64, ty as i64, sim_world);
    if tile != 0 {
        crate::gamecpp::map::tile_height(tile, sim_world)
    } else {
        0.0
    }
}

/// `sscanf(text, "%ld,%ld")`: both numbers.
pub fn two_longs(text: &str) -> Option<(i32, i32)> {
    fn number(b: &[u8], mut i: usize) -> Option<(i32, usize)> {
        while i < b.len() && (b[i] == b' ' || (9..=13).contains(&b[i])) {
            i += 1;
        }
        let start = i;
        if i < b.len() && (b[i] == b'-' || b[i] == b'+') {
            i += 1;
        }
        let digits = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        if i == digits {
            return None;
        }
        Some((std::str::from_utf8(&b[start..i]).ok()?.parse::<i64>().ok()? as i32, i))
    }
    let b = text.as_bytes();
    let (x, i) = number(b, 0)?;
    if b.get(i) != Some(&b',') {
        return None;
    }
    let (y, _) = number(b, i + 1)?;
    Some((x, y))
}

/// A unit by its id, or "@X,Y": the last unit (a player's, not the world's) on that tile.
pub fn unit_ref(owner: &'static crate::sim_world::WorldCell, word: &str, sim_world: &mut ee_sim::World) -> u32 {
    let Some(rest) = word.strip_prefix('@') else { return strtoul_0(word) as u32 };
    let Some((tx, ty)) = two_longs(rest) else { return 0xffff_ffff };
    if sim_world.rts_record.mMap == 0 {
        return 0xffff_ffff;
    }
    let tile = crate::gamecpp::map::map_tile(crate::gamecpp::map::map_in(sim_world), tx as i64, ty as i64, sim_world);
    let mut id: u32 = 0xffff_ffff;
    for u in gc::map::tile_units(tile, sim_world) {
        if u != 0 {
            let p = h(owner, O::NodeUnitPlayer, u, &[], sim_world) as usize;
            if p != 0 && gc::player_id(p, sim_world) != 0 {
                id = gc::unit_id(u, sim_world) as u32;
            }
        }
    }
    id
}

/// The ghosts put on the tile (X, Y) as EEPreviewPlacement puts them under the mouse over the map: each on the tile
/// (a farm ghost on its slot), at the tile's centre (an even size: its corner) at the mesh's height, FillSquare
/// deciding whether it can be placed, its tile from its class.
fn put_ghosts(
    owner: &'static crate::sim_world::WorldCell,
    session: &ee_sim::world::game_hooks::SharedWorld,
    tx: i32,
    ty: i32,
    sim_world: &mut ee_sim::World,
) {
    let guard = owner.ghost_section.lock();
    session.ghost_units.set_visible(true);
    use ee_sim::{app::ghosts, units::obj_fields::GhostKey};
    let n = ghosts::count_in(sim_world);
    for i in 0..n {
        let Some((id, class, multiple)) = (|world: &mut ee_sim::World| {
            let id = ghosts::at_in(world, i)?;
            let fields = &mut world.ghost_mut(id)?.fields;
            (fields.mTileX, fields.mTileY) = (tx, ty);
            let class = GhostKey::Handle(id.to_raw()).snapshot_in(world)?.class;
            Some((id, class, ghosts::count_in(world) != 1))
        })(sim_world) else {
            continue;
        };
        // Keep the recorded farm-slot calculation outside the arena borrow.
        let [gx, gy] = if [ee_data::known::unit::B_FARM, ee_data::known::unit::B_ROBOTIC_FARM]
            .contains(&(class.kind as i32))
            && multiple
        {
            let slot = ee_sim::units::uu_ffi::slot_tile(sim_world, [tx, ty], i as i32);
            ({
                let world = &mut *sim_world;
                if let Some(ghost) = world.ghost_mut(id) {
                    (ghost.fields.mTileX, ghost.fields.mTileY) = (slot[0], slot[1]);
                }
            });
            slot
        } else {
            [tx, ty]
        };
        let half = if class.size & 1 == 0 { 0.0f32 } else { 0.5f32 };
        let px = gx as f32 + half;
        let py = gy as f32 + half;
        let mut pz = 0.0f32;
        if h(owner, O::MapGetTile, 0, &[gx as i64, gy as i64], sim_world) != 0 {
            let map = h(owner, O::WorldMap, 0, &[], sim_world) as usize;
            // the tile under the point exists
            pz = crate::rts::map::read_terrain(map, |t| t.mesh_z(px, py), sim_world);
            if pz < 0.0 {
                pz = 0.0;
            }
        }
        ({
            let world = &mut *sim_world;
            if let Some(ghost) = world.ghost_mut(id) {
                let m = &mut ghost.transformation.m;
                (m[0][3], m[1][3], m[2][3]) = (px, py, pz);
            }
        });
        gc::ghost_preview::fill_ghost_square(owner, session, id.to_raw(), sim_world);
        let Some([gx, gy]) = ({
            let world = &mut *sim_world;
            ghosts::locate(world, id, [px, py, pz])
        }) else {
            continue;
        };
        if h(owner, O::MapGetTile, 0, &[gx as i64, gy as i64], sim_world) == 0 {
            ({
                let world = &mut *sim_world;
                if let Some(ghost) = world.ghost_mut(id) {
                    ghost.fields.mCanPlace = false;
                }
            });
        }
    }
    drop(guard);
}

/// Copy each tile and its placement result from the same world, in list order.
fn ghost_text(owner: &'static crate::sim_world::WorldCell, sim_world: &ee_sim::World) -> String {
    let _guard = owner.ghost_section.lock();
    {
        let world = sim_world;
        use ee_sim::units::obj_fields::GhostKey;
        let mut s = "  ghosts".to_string();
        for i in 0..ee_sim::app::ghosts::count_in(world) {
            let Some(g) = GhostKey::Index(i).snapshot_in(world) else {
                s.push_str(" 0@0,0-");
                continue;
            };
            s += &format!(
                " {}@{},{}{}",
                g.class.kind as i32,
                g.fields.mTileX,
                g.fields.mTileY,
                if g.fields.mCanPlace { "+" } else { "-" }
            );
        }
        s
    }
}

fn clear_ghosts(owner: &'static crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) {
    #[cfg(test)]
    let _ = owner;
    let guard = owner.ghost_section.lock();
    #[cfg(not(test))]
    crate::gamecpp::world::clear_ghosts(owner, sim_world);
    drop(guard);
}

/// An elevation file's heights: a ridge of land rising to 300 across the middle, water down to -200 at the two
/// ends (row by row, as shorts).
pub fn elevation_heights(width: i32, height: i32) -> Vec<i16> {
    let mut data = Vec::with_capacity((width * height).max(0) as usize);
    for yy in 0..height {
        for xx in 0..width {
            data.push((300 - ((2 * yy - height).abs() * 500) / height + (xx * 37) % 41 - 20) as i16);
        }
    }
    data
}

/// An elevation file pair: NAME.txt holds "W H", NAME.dat W x H shorts.
fn write_elevation_file(name: &str, width: i32, height: i32) {
    const DIRECTORY: &str = "data\\Scenarios\\Elevation Maps\\";
    let dir = x::spec_in(DIRECTORY);
    let _ = dir.with(|f| f.spec_mut().create_directory());
    gc::file_spec_delete(dir);
    let data: Vec<u8> = elevation_heights(width, height).iter().flat_map(|v| v.to_le_bytes()).collect();
    let info = format!("{width} {height}\n");
    for (extension, bytes) in [(".dat", data.as_slice()), (".txt", info.as_bytes())] {
        let file = x::spec_in(DIRECTORY);
        gc::server_direct::file_set_file(file, format!("{name}{extension}").as_bytes());
        gc::spec_create(file);
        if file.open(2).is_ok() {
            file.with(|f| {
                let _ = f.as_file_mut().write(bytes);
            });
            let _ = file.close();
        }
        gc::file_spec_delete(file);
    }
}

/// A paint action over an area, posted when it paints anything.
fn paint(
    owner: &'static crate::sim_world::WorldCell,
    kind: SePaintKind,
    area: [i32; 4],
    sim_world: &mut ee_sim::World,
) {
    #[cfg(not(test))]
    {
        let action = crate::ui_host::ui14a_direct::editor_paint(kind);
        let [l, t, r, b] = area;
        if action.paint.queue_area([l, t, r, b], sim_world) {
            x::post_action(owner, action.owner.handle(), sim_world);
        }
    }
    #[cfg(test)]
    let _ = (owner, kind, area);
}

/// The text of a word ('_' a space).
fn spaced(word: Option<&String>) -> String {
    word.map_or_else(String::new, |w| w.replace('_', " "))
}

#[cfg(not(test))]
fn player_slot(slot: i32) -> PlayerId {
    PlayerId::from_index(slot as usize).expect("a player slot")
}

/// Keep the historic bit order at the text boundary. Placement code reads booleans directly.
fn unit_summary(
    state: crate::editor::editor_unit::UnitState,
    under: Option<SavedUnitId>,
    angle: f32,
    ghosts: u32,
) -> String {
    let flags = u8::from(state.placing)
        | (u8::from(state.placing_wall) << 1)
        | (u8::from(state.placing_gate) << 2)
        | (u8::from(state.gate_held) << 3);
    let under = under.map_or(-1, |unit| unit.raw() as i32);
    // a list never filled had a palette, sort and owner past the last ones
    let (palette, sort, owner) = state
        .listed
        .map_or((6, 3, 2), |(palette, filters)| (palette as i32, filters.sort as i32, i32::from(!filters.world)));
    format!("  unit tab flags={flags} under={under} list={palette}/{sort}/{owner} angle={angle:.4} ghosts={ghosts}")
}

type Code<'a> = Box<dyn FnOnce(&mut Vec<String>, &mut ee_sim::World) + 'a>;

/// One script line's command (its words) -> its output lines (`Step::Done`), `Unknown`, or `Unfinished` (the step
/// did not finish within a minute).
/// The waiting driver must not own the world. The UI thread acquires it
/// when it executes this command, including any actions posted by the command.
pub fn step(w: &[String]) -> Step {
    let Some(c) = w.first().map(String::as_str) else { return Step::Unknown };
    // Reject unknown commands before waiting on the UI. The closure only borrows
    // these words, so rebuild it on the UI thread from its owned copy.
    with_command(w, None, |_| {
        // Drain load text actions before queuing a form read. Synchronizing from
        // inside the step would leave those actions behind the read.
        if matches!(c, "form" | "players" | "unittab" | "formstate") {
            d::sync_load_thread();
        }
        super::sed_run::run(w)
    })
}

pub(super) fn execute(
    w: &[String],
    owner: &'static crate::sim_world::WorldCell,
    session: &ee_sim::world::game_hooks::SharedWorld,
    sim_world: &mut ee_sim::World,
) -> Step {
    with_command(w, Some((owner, session)), |code| {
        let mut out = Vec::new();
        code(&mut out, sim_world);
        Step::Done(out)
    })
}

// The test driver parses commands but omits the calls into the running editor.
#[cfg_attr(test, allow(unused_variables, unused_mut))]
fn with_command(
    w: &[String],
    session: Option<(&'static crate::sim_world::WorldCell, &ee_sim::world::game_hooks::SharedWorld)>,
    run: impl FnOnce(Code<'_>) -> Step,
) -> Step {
    let l = |i: usize| if i < w.len() { c_atol(&w[i]) } else { 0 };
    let f = |i: usize| if i < w.len() { atof(&w[i]) as f32 } else { 0.0 };
    let c = w[0].as_str();
    let w1 = w.get(1).map_or("", |s| s.as_str());
    // Command probing constructs a closure but never executes it. Only the
    // thread that actually runs the command supplies a placement session.
    let target = || session.expect("editor commands execute on their UI session");
    let owner = || target().1;
    let placement = || crate::gamecpp::ghost_preview::PlacementOwner::new(target().0, owner());
    let code: Code = match c {
        "tab" => Box::new(|_, sim_world| {
            #[cfg(not(test))]
            if let Some(page) = EditorPage::from_index(l(1) as usize) {
                crate::editor::editor_form_ffi::select_page(page, sim_world);
            }
        }),
        "blank" => Box::new(|_, sim_world| {
            #[cfg(not(test))]
            crate::editor::editor_map_ffi::capture_blank_map_inputs();
            let kind = SewKind::BlankMap { width: l(1) as u32, height: l(2) as u32, terrain: l(3) };
            sea_new(kind, sim_world).release(sim_world);
        }),
        "random" => Box::new(|_, sim_world| {
            sea_new(SewKind::RandomMap { size: l(1) as u32, style: l(2) as u32 }, sim_world).release(sim_world)
        }),
        "terrain" => Box::new(|_, sim_world| {
            let color = h(target().0, O::TerrainColorType, 0, &[l(1) as i64], sim_world);
            let a = SePaintKind::Terrain { terrain: l(1), texture: color as i32 };
            paint(target().0, a, [l(2), l(3), l(4), l(5)], sim_world);
        }),
        "bulldoze" => Box::new(|_, sim_world| {
            let a = SePaintKind::Bulldozer;
            paint(target().0, a, [l(1), l(2), l(3), l(4)], sim_world);
        }),
        "elevation" => Box::new(|_, sim_world| {
            use crate::editor::editor_elevation::ElevationTool;
            let tool = match w1 {
                "raise" => ElevationTool::Hills,
                "hills" => ElevationTool::Cliffs,
                _ => ElevationTool::CliffPaths,
            };
            x::select_elevation_tool(tool);
            let a = SePaintKind::Elevation { level: l(2) as i8 };
            paint(target().0, a, [l(3), l(4), l(5), l(6)], sim_world);
        }),
        "area" => Box::new(|_, sim_world| {
            let a = sea_new(SewKind::paint_area(l(1), l(2)), sim_world);
            #[cfg(not(test))]
            if let Some(action) = x::action_ref(&a) {
                action.area_corner([l(3), l(4)]);
            }
            a.release(sim_world);
        }),
        "place" => Box::new(|_, sim_world| {
            // place PLAYER TYPE X Y YAW [ANIMATION]
            let a = sea_new(SewKind::PlaceUnit(Default::default()), sim_world);
            let t = placed(f(5), f(3), f(4), tile_height(f(3) as i32, f(4) as i32, sim_world));
            let animation = if w.len() > 6 { l(6) } else { 7 };
            #[cfg(not(test))]
            if let Some(action) = x::action_ref(&a) {
                action.place_push(crate::editor::editor_place::SepPlaced {
                    container: None,
                    t,
                    player: player_slot(l(1)),
                    class: ClassId::new(l(2) as u16),
                    animation,
                });
            }
            x::post(a);
        }),
        "select" | "toggle" | "add" | "clear" => Box::new(|_, sim_world| {
            let a = h(target().0, O::ClickNew, 0, &[], sim_world) as usize;
            let id = if c == "clear" { 0 } else { unit_ref(target().0, w1, sim_world) };
            let m = match c {
                "select" => x::record(MESSAGE_SELECT_UNIT, Some(id)),
                "toggle" => x::record(MESSAGE_ADD_UNIT_TO_SELECTED_GROUP, Some(id)),
                "add" => x::record(MESSAGE_ALWAYS_ADD_UNIT_TO_SELECTED_GROUP, Some(id)),
                _ => x::record(MESSAGE_UNSELECT_ALL_UNITS, None),
            };
            h(target().0, O::ClickSetMessage, a, &[m as i64], sim_world);
            x::post_action(target().0, a, sim_world);
            x::deref(a, sim_world);
        }),
        "mouseclick" => Box::new(|_, sim_world| {
            // mouseclick X Y [ROTATING]: EESEAMouseClick::Execute with the mouse at (X, Y)
            hf(target().0, O::MouseSetPosition, 0, &[], &[f(1), f(2)], sim_world);
            let a = h(target().0, O::ClickNew, 0, &[], sim_world) as usize;
            hf(target().0, O::ClickExecute, a, &[(l(3) != 0) as i64], &[f(1), f(2)], sim_world);
            x::deref(a, sim_world);
        }),
        "lasso" => Box::new(|_, sim_world| {
            // lasso select|add|addremove L T R B [TYPE]: EESEALasso with that EEMSelectUnits
            let kind = match w1 {
                "select" => MESSAGE_SELECT_UNITS,
                "add" => MESSAGE_ADD_UNITS_TO_SELECTED_GROUP,
                _ => MESSAGE_ADD_AND_REMOVE_UNITS,
            };
            let a = h(target().0, O::LassoNew, 0, &[], sim_world) as usize;
            hf(target().0, O::LassoSetSelect, a, &[l(6) as i64, kind], &[f(2), f(3), f(4), f(5)], sim_world);
            x::post_action(target().0, a, sim_world);
            x::deref(a, sim_world);
        }),
        "lassorect" => Box::new(|_, sim_world| {
            // lassorect L T R B: EESEALasso::SelectInRectangle (deselects, posts)
            let a = h(target().0, O::LassoNew, 0, &[], sim_world) as usize;
            hf(target().0, O::LassoSelectInRectangle, a, &[], &[f(1), f(2), f(3), f(4)], sim_world);
            x::deref(a, sim_world);
        }),
        "units" => Box::new(|out, sim_world| {
            // every unit's id, type, player and tile (no hit points: they follow the epochs)
            ee_sim::app::active::flush_world(target().0, sim_world);
            for i in 0..gc::map::num_players(sim_world) {
                let p = crate::gamecpp::records::player_at(sim_world, i as usize);
                if p == 0 {
                    continue;
                }
                let mut u = crate::gamecpp::records::with_player(
                    p,
                    |p| ee_sim::ids::UnitHandle::opt_raw(p.objects.mFirstUnit),
                    sim_world,
                );
                while u != 0 {
                    out.push(format!(
                        "  unit {} type={} player={i} tile={},{}",
                        gc::unit_id(u, sim_world) as u32,
                        super::dump::unit_type_raw(u, sim_world) as i32,
                        (crate::gamecpp::records::with_unit(u, |rec| rec.rts.mTileX, sim_world) as i64) as i32,
                        (crate::gamecpp::records::with_unit(u, |rec| rec.rts.mTileY, sim_world) as i64) as i32
                    ));
                    u = crate::gamecpp::records::unit_next(u, sim_world);
                }
            }
        }),
        "selection" => Box::new(|out, sim_world| out.push(d::selection_line(sim_world))),
        "rotate" => Box::new(|_, sim_world| {
            let a = kept(&ROTATE, SewKind::Rotate { yaw: 0. }, sim_world);
            #[cfg(not(test))]
            if let Some(action) = x::action_ref(&a) {
                action.rotate(f(1));
            }
        }),
        "delete" => Box::new(|_, sim_world| {
            let kind = if w.len() > 2 {
                SewKind::DeleteSelection { group: w[2] == "group" }
            } else {
                SewKind::delete_unit(unit_ref(target().0, w1, sim_world))
            };
            sea_new(kind, sim_world).release(sim_world);
        }),
        "pickup" => Box::new(|_, sim_world| {
            // pickup UNIT: the move's first half (lifted off the map, a ghost at the mouse)
            let a = kept(&MOVE, SewKind::MoveUnit(Default::default()), sim_world);
            #[cfg(not(test))]
            if let Some(action) = x::action_ref(&a) {
                action.pick_up(SavedUnitId::new(unit_ref(target().0, w1, sim_world)), placement(), sim_world);
            }
        }),
        "putdown" => Box::new(|_, sim_world| {
            // putdown X Y YAW: the picked-up unit's ghosts on the tile, turned, then PutDown
            let Some(a) = made(&MOVE) else { return };
            let guard = target().0.ghost_section.lock();
            let _world = target().0;
            let count = ee_sim::app::ghosts::count_in(sim_world);
            for k in 0..count {
                let id = {
                    let w = &*sim_world;
                    ee_sim::app::ghosts::at_in(w, k)
                };
                let t = placed(f(3), l(1) as f32 + 0.5, l(2) as f32 + 0.5, tile_height(l(1), l(2), sim_world));
                ({
                    let w = &mut *sim_world;
                    if let Some(ghost) = id.and_then(|id| w.ghost_mut(id)) {
                        ghost.transformation = t;
                        (ghost.fields.mTileX, ghost.fields.mTileY) = (l(1) as i32, l(2) as i32);
                        ghost.fields.mCanPlace = true;
                    }
                });
            }
            drop(guard);
            sim_world.editor.unit_under_mouse = None;
            #[cfg(not(test))]
            if let Some(action) = x::action_ref(&a) {
                action.put_down(placement(), sim_world);
            }
        }),
        "wall" => Box::new(|_, sim_world| {
            // wall PLAYER TECHNOLOGY X0 Y0 X1 Y1
            let a = sea_new(SewKind::PlaceWall { walls: Vec::new() }, sim_world);
            #[cfg(not(test))]
            if let Some(action) = x::action_ref(&a) {
                action.place_wall(SewWall {
                    start: (f(3), f(4)),
                    end: (f(5), f(6)),
                    player: player_slot(l(1)),
                    technology: l(2),
                });
            }
            a.release(sim_world);
        }),
        "gate" => Box::new(|_, sim_world| {
            // gate PLAYER TECHNOLOGY X Y DIRECTION
            let a = sea_new(SewKind::PlaceGate { gates: Vec::new() }, sim_world);
            #[cfg(not(test))]
            if let Some(action) = x::action_ref(&a) {
                action.place_gate(
                    SewGate { x: l(3), y: l(4), player: player_slot(l(1)), technology: l(2), direction: l(5) },
                    placement(),
                    sim_world,
                );
            }
            a.release(sim_world);
        }),
        "quicksave" => Box::new(|_, sim_world| {
            // quicksave NAME: the toolbar's quick save (written to data\Scenarios)
            let save = hs(target().0, O::QuickSaveNew, 0, w1, sim_world) as usize;
            let kind = SewKind::QuickSave { save: gc::game_actions_cpp_host::GameAction::held(save) };
            let a = sea_new(kind, sim_world);
            x::post(a);
            x::deref(save, sim_world);
        }),
        "savefile" => Box::new(|out, sim_world| {
            // savefile NAME: the body of the quick save NAME
            let name = x::hts(target().0, O::SaveTextName, 0, 1, &format!("EEQuickSave{w1}"), sim_world);
            out.push(format!("savefile {w1}"));
            d::file_digest(target().0, &name, out, sim_world);
        }),
        "elevfile" => Box::new(|out, _| {
            // elevfile NAME W H WCUT WDEPTH LHEIGHT LCUT | elevfile -
            if w1 == "-" {
                return x::pick_map(MapChoice::ElevationFile, 0);
            }
            write_elevation_file(w1, l(2), l(3));
            let found = x::select_elevation_file(w1);
            let levels = [MapLevel::WaterCutoff, MapLevel::WaterDepth, MapLevel::LandHeight, MapLevel::LandCutoff];
            for (i, level) in levels.into_iter().enumerate() {
                x::edit_map(MapEdit::Level(level), l(4 + i).to_string());
            }
            out.push(format!("  elevation file {w1} {}", if found { "listed" } else { "missing" }));
        }),
        "ghost" => Box::new(|out, sim_world| {
            // ghost PLAYER TYPE X Y YAW
            let slot = l(1);
            if (0..17).contains(&slot) {
                let player = gc::records::player_at(sim_world, slot as usize);
                ee_sim::units::ghost_make::create(
                    &mut gc::ghost_preview::footprint(target().0, &owner().ghost_units),
                    i64::from(l(2) as i32),
                    ee_sim::ids::PlayerHandle::from_raw(player),
                    f(5),
                    false,
                    sim_world,
                );
            }
            put_ghosts(target().0, owner(), l(3), l(4), sim_world);
            out.push(ghost_text(target().0, sim_world));
        }),
        "ghostat" => Box::new(|out, sim_world| {
            put_ghosts(target().0, owner(), l(1), l(2), sim_world);
            out.push(ghost_text(target().0, sim_world));
        }),
        "placeghost" | "drop" => Box::new(|out, sim_world| {
            // placeghost PLAYER [UNIT] | drop [UNIT]
            ee_sim::app::active::flush_world(target().0, sim_world); // the units placed before are in the world, as a person finds them
            let word = if c == "drop" { 1 } else { 2 };
            let under = (w.len() > word).then(|| unit_ref(target().0, &w[word], sim_world));
            sim_world.editor.unit_under_mouse = under.filter(|&unit| unit != u32::MAX).map(SavedUnitId::new);
            let mut placed = true;
            if c == "drop" {
                #[cfg(not(test))]
                if let Some(action) = made(&MOVE).and_then(|a| x::action_ref(&a)) {
                    action.put_down(placement(), sim_world);
                }
            } else {
                let a = kept(&PLACE, SewKind::PlaceUnit(Default::default()), sim_world);
                #[cfg(not(test))]
                {
                    let player = player_slot(l(1));
                    placed = x::action_ref(&a).is_some_and(|action| action.place_unit(player, placement(), sim_world));
                }
            }
            sim_world.editor.unit_under_mouse = None;
            clear_ghosts(target().0, sim_world);
            out.push(format!("  placed {}", if placed { "1" } else { "0" }));
        }),
        "cancelmove" => Box::new(|_, sim_world| {
            #[cfg(not(test))]
            if let Some(action) = made(&MOVE).and_then(|a| x::action_ref(&a)) {
                action.cancel(sim_world);
            }
            clear_ghosts(target().0, sim_world);
        }),
        // check ID 0|1: SetChecked, which fires the box's checked or unchecked event. The hide-UI box (0x12) shows
        // the UI while checked: EESEEHideUI posts the check state as EESEEChangeViewport's flag, which calls
        // SetGameView(view, flag == false), so checked -> GetIsUIHidden() false (the original's 0x5af4c1, 0x5af55a)
        "check" => Box::new(|_, sim_world| {
            #[cfg(not(test))]
            {
                use crate::editor::editor_trigger::{ClauseEdit, TriggerFlag};
                if let Some(check) = x::player_check(w1) {
                    return crate::editor::editor_form_ffi::update_model(x::editor(), |m| {
                        *check.value(&mut m.player_checks) = l(2) != 0;
                    });
                }
                if let Some(id) = x::game_option(w1) {
                    return crate::editor::editor_form_ffi::update_model(x::editor(), |model| {
                        if let Some(rule) = GameOptions::rule_by_id(id) {
                            *model.game_options.check(rule) = l(2) != 0;
                        }
                    });
                }
                if x::display_epochs(w1) {
                    return crate::editor::editor_form_ffi::set_display_epochs(x::editor(), l(2) != 0, sim_world);
                }
                if x::toolbar_row(w1) == Some(crate::editor::editor_form::ToolbarRow::HideUi) {
                    crate::editor::editor_form_ffi::show_panels(l(2) != 0);
                    return;
                }
                if let Some(index) = match (w1, strtoul_0(w1)) {
                    ("%166", _) | (_, 0x924) => Some(0),
                    ("%167", _) | (_, 0x925) => Some(1),
                    ("%168", _) | (_, 0x926) => Some(2),
                    _ => None,
                } {
                    return crate::editor::editor_tabsx::set_condition_check(x::editor(), index, l(2) != 0);
                }
                if let Some(flag) = object_flag(w1) {
                    crate::editor::editor_form_ffi::update_model(x::editor(), |m| {
                        flag.set(&mut m.object_fields, l(2) != 0)
                    });
                    return;
                }
                if let Some(slot) = match (w1, strtoul_0(w1)) {
                    ("%126", _) | (_, 0x9cc) => Some(0),
                    ("%127", _) | (_, 0x9cd) => Some(1),
                    _ => None,
                } {
                    crate::editor::editor_form_ffi::edit_clause(ClauseEdit::Negate(slot, l(2) != 0), sim_world);
                    return;
                }
                // Legacy scripts use either the logical form index or the scenario control ID.
                let flag = match (w1, strtoul_0(w1)) {
                    ("%146", _) | (_, 0x9e0) => Some(TriggerFlag::On),
                    ("%147", _) | (_, 0x9e1) => Some(TriggerFlag::Timer),
                    ("%149", _) | (_, 0x9e3) => Some(TriggerFlag::Looping),
                    ("%150", _) | (_, 0x9e8) => Some(TriggerFlag::Cinematic),
                    _ => None,
                };
                if let Some(flag) = flag {
                    let checked = l(2) != 0;
                    crate::editor::editor_form_ffi::change_trigger_options(|options| *options.flag(flag) = checked);
                }
            }
        }),
        "view" => Box::new(|out, _| {
            out.push(format!(
                "  view {} hidden={}",
                rect_text(x::view_rect()),
                u8::from(x::editor_snapshot().ui_hidden)
            ));
        }),
        "click" => Box::new(|_, sim_world| {
            #[cfg(not(test))]
            crate::editor::editor_form_ffi::quick_file(crate::editor::editor_events::QuickFile::Save, sim_world);
        }),
        "editorsave" => Box::new(|out, sim_world| {
            // the editor's own quick save file (EEQuickSave + the scenario extension)
            out.push("editorsave".into());
            d::file_digest(target().0, &ht(target().0, O::EditorSaveName, 0, 0, sim_world), out, sim_world);
        }),
        "trigger" => Box::new(|_, sim_world| {
            if let Some(&page) = TriggerSubScreen::ALL.get(l(1) as usize) {
                x::trigger_call(TriggerCommand::ShowTab(page), sim_world);
            }
        }),
        "newentry" => Box::new(|_, sim_world| x::trigger_call(TriggerCommand::NewEntry, sim_world)),
        "ctype" => Box::new(|_, sim_world| {
            #[cfg(not(test))]
            crate::editor::editor_tabsx::select_trigger_type(
                x::editor(),
                crate::editor::editor_subscreens::TypeChoice::Condition(
                    ee_sim::scenario::kinds::ConditionKind::from_code(l(1) as u32).unwrap_or_default(),
                ),
                sim_world,
            );
        }),
        "etype" => Box::new(|_, sim_world| {
            #[cfg(not(test))]
            crate::editor::editor_tabsx::select_trigger_type(
                x::editor(),
                crate::editor::editor_subscreens::TypeChoice::Effect(
                    ee_sim::scenario::kinds::EffectKind::from_code(l(1) as u32).unwrap_or_default(),
                ),
                sim_world,
            );
            #[cfg(not(test))]
            crate::editor::editor_tabsx::select_effect_choice(x::editor(), (0, l(2) as usize), sim_world);
        }),
        "ctl" if w.len() > 2 && (w[2] == "list" || w[2] == "combo") => Box::new(|_, sim_world| {
            #[cfg(not(test))]
            if w[2] == "list" {
                crate::editor::editor_form_ffi::update_model(x::editor(), |model| {
                    model.trigger_draft.military.move_line(l(3) as usize, l(4) as usize)
                });
            } else {
                crate::editor::editor_tabsx::select_effect_choice(
                    x::editor(),
                    (l(3) as usize, l(4) as usize),
                    sim_world,
                );
            }
        }),
        "ctl" => Box::new(|_, sim_world| {
            // ctl c|e check|slide|radio INDEX [VALUE]: a condition (c) or effect (e) control
            #[cfg(not(test))]
            let i = l(3) as usize;
            let w2 = w.get(2).map_or("", |s| s.as_str());
            if w1 == "c" {
                match w2 {
                    "check" => {
                        #[cfg(not(test))]
                        crate::editor::editor_tabsx::set_condition_check(x::editor(), i, l(4) != 0);
                    }
                    "slide" => {
                        #[cfg(not(test))]
                        crate::editor::editor_tabsx::update_condition_hour(x::editor(), |hour| hour.set(l(4) as i32));
                    }
                    _ =>
                    {
                        #[cfg(not(test))]
                        if i < 2 {
                            crate::editor::editor_tabsx::compare_condition_player(x::editor(), i == 1);
                        }
                    }
                }
            } else {
                match w2 {
                    "check" => {
                        #[cfg(not(test))]
                        crate::editor::editor_form_ffi::update_model(x::editor(), |m| {
                            if let Some(field) = m.trigger_draft.effect_checks.get_mut(i) {
                                field.checked = l(4) != 0;
                            }
                        });
                    }
                    "slide" => {
                        #[cfg(not(test))]
                        crate::editor::editor_form_ffi::update_effect_slider(x::editor(), i, |s| s.set(l(4) as i32));
                    }
                    _ => {
                        #[cfg(not(test))]
                        crate::editor::editor_tabsx::choose_effect_radio(x::editor(), i, sim_world);
                    }
                }
            }
        }),
        "ectl" => Box::new(|_, _| {
            // ectl edit|edit2|text INDEX TEXT | player|scen|ecombo INDEX LINE: an effect control's text typed
            // ('_' a space) or its line set (the player picker's player, a scenario or effect combo box's line;
            // no event: the next Store reads them)
            #[cfg(not(test))]
            let i = l(2) as usize;
            #[cfg(not(test))]
            let text = spaced(w.get(3));
            match w1 {
                "edit" =>
                {
                    #[cfg(not(test))]
                    if i == 0 {
                        crate::editor::editor_form_ffi::update_model(x::editor(), |m| {
                            m.trigger_draft.effect_amount.text =
                                crate::editor::editor_tscreen::TriggerDraft::number_text(&text).into();
                        });
                    }
                }
                "edit2" | "text" => {
                    #[cfg(not(test))]
                    {
                        use crate::editor::editor_tscreen::EffectText;
                        let field = match (w1, i) {
                            ("edit2", 0) => EffectText::Message,
                            ("edit2", 1) => EffectText::Dialogue,
                            ("text", _) => EffectText::Line,
                            _ => return,
                        };
                        crate::editor::editor_form_ffi::update_model(x::editor(), |m| {
                            m.trigger_draft.effect_text[field as usize].text = field.edit(&text).as_bytes().into();
                        });
                    }
                }
                "edit48" => {} // The unused fourth editor had no store operation.
                "player" => {
                    #[cfg(not(test))]
                    crate::editor::editor_form_ffi::update_model(x::editor(), |m| {
                        if let Some(picker) = m.trigger_draft.effect_players.get_mut(i) {
                            picker.set_player(l(3) as u32);
                        }
                    });
                }
                "scen" => {
                    #[cfg(not(test))]
                    crate::editor::editor_form_ffi::update_model(x::editor(), |m| {
                        if let Some(choice) = m.trigger_draft.effect_targets.choices.get_mut(i) {
                            choice.select(l(3) as u32);
                        }
                    });
                }
                _ => {
                    #[cfg(not(test))]
                    crate::editor::editor_form_ffi::update_model(x::editor(), |m| {
                        if let Some(choice) = m.trigger_draft.effect_choices.get_mut(i.saturating_add(4)) {
                            choice.select(l(3) as u32);
                        }
                    });
                }
            }
        }),
        "cctl" => Box::new(|_, _| {
            // cctl edit|text INDEX TEXT | player|combo|scen INDEX LINE: a condition control's text typed ('_' a
            // space) or its line set (no event: the next Store reads them)
            #[cfg(not(test))]
            let i = l(2) as usize;
            #[cfg(not(test))]
            #[cfg(not(test))]
            let text = spaced(w.get(3));
            match w1 {
                "edit" => {
                    #[cfg(not(test))]
                    crate::editor::editor_form_ffi::update_model(x::editor(), |m| m.trigger_draft.set_number(i, &text));
                }
                "text" => {
                    #[cfg(not(test))]
                    crate::editor::editor_form_ffi::update_model(x::editor(), |m| {
                        m.trigger_draft.set_chat(text.as_bytes())
                    });
                }
                "player" => {
                    #[cfg(not(test))]
                    crate::editor::editor_form_ffi::update_model(x::editor(), |m| {
                        m.trigger_draft.condition_players.set_player(i, l(3) as u32)
                    });
                }
                "scen" =>
                {
                    #[cfg(not(test))]
                    if i == 0 {
                        crate::editor::editor_form_ffi::update_model(x::editor(), |m| {
                            m.trigger_draft.condition_trigger.select(l(3) as usize)
                        });
                    }
                }
                _ => {
                    #[cfg(not(test))]
                    crate::editor::editor_form_ffi::update_model(x::editor(), |m| {
                        if let Some(choice) = m.trigger_draft.choices.get_mut(i) {
                            choice.select(l(3) as usize);
                        }
                    });
                }
            }
        }),
        "crefresh" => Box::new(|_, sim_world| x::refresh_trigger_page(TriggerSubScreen::Conditions, sim_world)),
        "conditionstate" => Box::new(|out, sim_world| d::condition_state(target().0, out, sim_world)),
        "areaset" | "areapoint" => Box::new(|_, sim_world| {
            // areaset AREA L T R B | areapoint AREA X Y: a scenario area's rectangle or anchor set (EESMArea::
            // SetRectangle, SetAnchor), as the area screen's Store sets them
            let a = h(target().0, O::SmGetArea, x::sm(sim_world), &[l(1) as u32 as i64], sim_world) as usize;
            if c == "areaset" {
                hf(target().0, O::AreaSetRectangle, a, &[], &[f(2), f(3), f(4), f(5)], sim_world);
            } else {
                h(target().0, O::AreaSetAnchor, a, &[l(2) as i64, l(3) as i64], sim_world);
            }
        }),
        "areastate" => Box::new(|out, sim_world| d::area_digest(target().0, out, sim_world)),
        "align" => Box::new(|out, _| {
            // align c|e: the condition's or effect's labels' text alignments
            let mut s = "  align".to_string();
            if w1 == "c" {
                for caption in x::editor_snapshot().trigger_draft.condition_captions.items {
                    if let Some(value) = caption.alignment {
                        s += &format!(" {}", value as i32);
                    } else {
                        s += " -";
                    }
                }
                s += " -"; // The fifth slot was never assigned a label.
                out.push(s);
                return;
            }
            for caption in &x::editor_snapshot().trigger_draft.effect_captions {
                if let Some(value) = caption.alignment {
                    s += &format!(" {}", value as i32);
                } else {
                    s += " -";
                }
            }
            out.push(s);
        }),
        "media" => Box::new(|out, sim_world| {
            // the scenario's media texts (hints, aftermath, history, instructions) and export file
            let m = x::sm(sim_world);
            for (k, name) in ["hints", "aftermath", "history", "instructions"].into_iter().enumerate() {
                let text = x::htb(target().0, O::SmMediaSection, m, k as i64, sim_world);
                let head: Vec<u8> = head_of(&text, 60).iter().map(|&b| if b == b'\n' { b'|' } else { b }).collect();
                out.push(format!("  {name} {} '{}'", text.len(), String::from_utf8_lossy(&head)));
            }
            out.push(format!("  export '{}'", ht(target().0, O::SmExportFileName, m, 0, sim_world)));
        }),
        "seed" => Box::new(|out, _| out.push(format!("  seed {}", gc::records::user_interface().seed() as i64 as i32))),
        "erefresh" => Box::new(|_, sim_world| x::refresh_trigger_page(TriggerSubScreen::Effects, sim_world)),
        "effectstate" => Box::new(|out, sim_world| d::effect_state(target().0, out, sim_world)),
        "ui" => Box::new(|out, _| d::controls_digest(w1 == "c", out)),
        "combo" | "slider" | "radio" => Box::new(|_, sim_world| {
            if c == "combo" {
                if let Some(row) = x::player_row_id(w1).and_then(crate::editor::editor_players::civs::Civilization::row)
                {
                    return x::pick_civ(row, l(2) as u32);
                }
                if let Some(row) =
                    x::player_row_id(w1).and_then(crate::editor::editor_players::engine::EngineChoice::row)
                {
                    return x::pick_engine(row, l(2) as u32);
                }
                if let Some(field) =
                    x::player_row_id(w1).and_then(crate::editor::editor_players::epochs::EpochField::by_id)
                {
                    return x::pick_epoch(field, l(2) as u32);
                }
            }
            #[cfg(not(test))]
            if c == "slider" {
                match trigger_slider(w1, x::editor_snapshot().trigger_draft.effect_slider_start) {
                    Some(TriggerSlider::Hour) => {
                        return crate::editor::editor_tabsx::update_condition_hour(x::editor(), |hour| {
                            hour.set(l(2) as i32)
                        })
                    }
                    Some(TriggerSlider::Effect(index)) => {
                        return crate::editor::editor_form_ffi::update_effect_slider(x::editor(), index, |s| {
                            s.set(l(2) as i32)
                        })
                    }
                    None => {}
                }
                if let Some(id) = x::game_option(w1).or_else(|| {
                    x::player_row_id(w1).filter(|&id| crate::editor::editor_players::citizens_row(id).is_some())
                }) {
                    return crate::editor::editor_form_ffi::update_model(x::editor(), |model| {
                        if let Some(field) = SliderField::by_id(id) {
                            model.player_slider(field).set(l(2) as i32);
                        }
                    });
                }
            }
            if c == "combo" && x::player_selector(w1) {
                return x::choose_player(l(2) as usize, sim_world);
            }
            #[cfg(not(test))]
            if c == "radio" {
                match (w1, strtoul_0(w1)) {
                    ("%169", _) | (_, 0x91a) => {
                        return crate::editor::editor_tabsx::compare_condition_player(x::editor(), false)
                    }
                    ("%170", _) | (_, 0x91b) => {
                        return crate::editor::editor_tabsx::compare_condition_player(x::editor(), true)
                    }
                    _ => {}
                }
            }
            if c == "radio" {
                #[cfg(not(test))]
                if let Some(crate::editor::editor_form::ToolbarRow::Tab(tab)) = x::toolbar_row(w1) {
                    if x::editor_snapshot().current_tab != tab {
                        crate::editor::editor_form_ffi::select_page(tab, sim_world);
                    }
                    return;
                }
                if let Some(mode) = object_radio(w1) {
                    x::select_object_mode(mode, sim_world);
                    return;
                }
                if let Some(page) = trigger_radio(w1) {
                    if x::editor_snapshot().trigger_screen != Some(page) {
                        x::trigger_call(TriggerCommand::ShowTab(page), sim_world);
                    }
                    return;
                }
            }
            #[cfg(not(test))]
            if c == "combo" {
                use crate::editor::editor_tscreen::TriggerPlayer;
                if let Some(role) = match (w1, strtoul_0(w1)) {
                    ("%171", _) | (_, 0x92e) => Some(TriggerPlayer::Primary),
                    ("%172", _) | (_, 0x92f) => Some(TriggerPlayer::Other),
                    _ => None,
                } {
                    return crate::editor::editor_tabsx::select_condition_player(
                        x::editor(),
                        role,
                        l(2) as u32,
                        sim_world,
                    );
                }
                let slot = match (w1, strtoul_0(w1)) {
                    ("%156", _) | (_, 0x933) => Some(0),
                    ("%157", _) | (_, 0x934) => Some(1),
                    ("%158", _) | (_, 0x935) => Some(2),
                    _ => None,
                };
                if let Some(slot) = slot {
                    return crate::editor::editor_form_ffi::update_model(x::editor(), |m| {
                        m.trigger_draft.choices[slot].select(l(2) as usize)
                    });
                }
                if w1 == "%159" || strtoul_0(w1) == 0x936 {
                    return crate::editor::editor_tabsx::select_condition_trigger(
                        x::editor(),
                        l(2) as usize,
                        sim_world,
                    );
                }
                if let Some(category) = object_category(w1) {
                    return crate::editor::editor_tabsx::select_object_category(
                        x::editor(),
                        category,
                        l(2) as usize,
                        sim_world,
                    );
                }
                if let Some(reference) = object_reference(w1) {
                    return crate::editor::editor_tabsx::select_object_reference(
                        x::editor(),
                        reference,
                        l(2) as u32,
                        sim_world,
                    );
                }
                if let Some(role) = object_player(w1) {
                    return crate::editor::editor_tabsx::select_object_player(
                        x::editor(),
                        role,
                        l(2) as u32,
                        sim_world,
                    );
                }
                if let Some(choice) = object_choice(w1) {
                    return crate::editor::editor_form_ffi::update_model(x::editor(), |m| {
                        choice.select(&mut m.object_fields, l(2) as u32)
                    });
                }
            }
            // The retired area combo now selects the model mode directly, just as the iced dropdown does.
            if c == "combo" && strtoul_0(w1) == 0x898 {
                if let Some(&mode) = crate::editor::editor_area::AreaMode::ALL.get(l(2) as u32 as usize) {
                    x::set_area_mode(mode);
                }
                return;
            }
            // combo|slider ID VALUE | radio ID: an editor control by id: a combo box's line picked and its
            // selection-changed event processed, a slider moved and its range-changed event processed, a radio
            // checked (it fires unless it was checked)
            use crate::editor::editor_elevation::ElevationRow;
            if let ("radio", Some(filter)) = (c, x::tech_filter(w1)) {
                return x::select_tech_filter(filter, sim_world);
            }
            if let ("radio", Some(page)) = (c, x::player_page(w1)) {
                return x::select_player_page(page, sim_world);
            }
            if let ("radio", Some(filter)) = (c, x::unit_filter(w1)) {
                return x::select_unit_filter(filter, sim_world);
            }
            if let ("radio", Some(palette)) = (c, x::unit_palette(w1)) {
                return x::check_palette(palette);
            }
            if let ("radio", Some(crate::editor::editor_terrain::TerrainRow::Radio(mode))) = (c, x::terrain_row(w1)) {
                return x::terrain_mode(mode);
            }
            match (c, x::map_row(w1)) {
                ("combo", Some(MapRow::Choice(choice))) => return x::pick_map(choice, l(2) as usize),
                ("combo", Some(_)) => return,
                ("radio", Some(MapRow::Mode(mode))) => return x::select_map_mode(mode),
                _ => {}
            }
            match (c, x::elevation_row(w1)) {
                ("radio", Some(ElevationRow::Radio(tool))) => return x::select_elevation_tool(tool),
                ("slider", Some(ElevationRow::Slider(tool))) => return x::set_elevation(tool, l(2)),
                _ => {}
            }
            if c == "radio" {
                if let Some(crate::editor::editor_brush::BrushRow::Preset(size)) = x::brush_row(w1) {
                    x::select_brush(size);
                }
            }
        }),
        "controls" => Box::new(|out, _| {
            // controls ID...: editor controls' display modes (and a label's first line)
            let editor = x::editor_snapshot();
            let headings = editor.player_headings;
            for word in &w[1..] {
                use crate::editor::editor_players::PlayerIdentity;
                if let Some(slot) = editor.object_selection.slot {
                    if word.strip_prefix('%').map_or_else(
                        || strtoul_0(word) == crate::editor::editor_object::SELECT_UNITS,
                        |i| strtoul_0(i) == slot,
                    ) {
                        out.push(format!("  {word} mode={}", u8::from(editor.object_selection.active())));
                        continue;
                    }
                }
                let row_id = x::player_row_id(word);
                if let Some(row) = row_id.and_then(crate::editor::editor_players::civs::Civilization::row) {
                    out.push(format!("  {word} mode={}", u8::from(editor.player_civs[row].shown)));
                    continue;
                }
                if let Some(row) = row_id.and_then(crate::editor::editor_players::engine::EngineChoice::row) {
                    out.push(format!("  {word} mode={}", u8::from(editor.player_engines[row].shown)));
                    continue;
                }
                if let Some(field) = row_id.and_then(crate::editor::editor_players::epochs::EpochField::by_id) {
                    out.push(format!("  {word} mode={}", u8::from(editor.player_epochs[field.row].shown)));
                    continue;
                }
                if let Some((id, row)) =
                    row_id.and_then(|id| crate::editor::editor_players::citizens_row(id & !1).map(|row| (id, row)))
                {
                    let settings = editor.player_checks[row];
                    let mut line = format!("  {word} mode={}", u8::from(settings.show_ai));
                    if !id.is_multiple_of(2) {
                        line += &format!(" '{}'", settings.citizens.value);
                    }
                    out.push(line);
                    continue;
                }
                let title = if word.starts_with('%') {
                    row_id.and_then(PlayerIdentity::title_row)
                } else {
                    (row_id == Some(0x13d)).then_some(16)
                };
                if let Some(player) = title {
                    let identity = &editor.player_identities[player];
                    let title = PlayerIdentity::title(player, d::editor_string);
                    out.push(format!("  {word} mode={} '{title}'", u8::from(identity.title_shown)));
                    continue;
                }
                if let Some(player) = row_id.and_then(PlayerIdentity::color_row) {
                    out.push(format!("  {word} mode={}", u8::from(editor.player_identities[player].title_shown)));
                    continue;
                }
                if let Some(player) = row_id.and_then(PlayerIdentity::name_row) {
                    out.push(format!("  {word} mode={}", u8::from(editor.player_identities[player].name_shown)));
                    continue;
                }
                use crate::editor::editor_form::{
                    HELP_ID, HELP_INDEX, MINIMAP_ID, MINIMAP_INDEX, STATUS_ID, STATUS_INDEX,
                };
                if word
                    .strip_prefix('%')
                    .map_or_else(|| strtoul_0(word) == MINIMAP_ID, |i| strtoul_0(i) == MINIMAP_INDEX)
                {
                    out.push(format!("  {word} mode={}", u8::from(x::editor_snapshot().minimap_visible)));
                    continue;
                }
                if let Some(field) =
                    x::player_row_id(word).and_then(crate::editor::editor_players::PlayerResource::by_id)
                {
                    let (shown, _) = field.read(&editor.player_resources);
                    out.push(format!("  {word} mode={}", u8::from(shown)));
                    continue;
                }
                if let Some(check) = x::player_check(word) {
                    let (shown, _) = check.state(&x::editor_snapshot().player_checks);
                    out.push(format!("  {word} mode={}", u8::from(shown)));
                    continue;
                }
                if x::player_selector(word) {
                    out.push(format!("  {word} mode={}", u8::from(x::editor_snapshot().player_selector.visible)));
                    continue;
                }
                if let Some(id) = x::unit_list_control(word) {
                    let shown = id == 0x3f1 || editor.cargo.shown;
                    let mut line = format!("  {word} mode={}", u8::from(shown));
                    if id == 0x3f3 {
                        line += &format!(" '{}'", d::editor_string(ee_base::string_ids::IDS_CARGO));
                    }
                    out.push(line);
                    continue;
                }
                if let Some(id) = x::game_option(word) {
                    let mut line = format!("  {word} mode=1");
                    if GameOptions::rule_by_id(id).is_none() {
                        if let Some(label) =
                            editor.game_options.label(id, editor.player_counts.count(), d::editor_string)
                        {
                            line += &format!(" '{label}'");
                        }
                    }
                    out.push(line);
                    continue;
                }
                let label_id = match word.strip_prefix('%') {
                    Some(slot) => editor.diplomacy.label_at(strtoul_0(slot)),
                    None => Some(strtoul_0(word)),
                };
                if let Some((label, shown, _)) =
                    label_id.and_then(|id| editor.diplomacy.label(id, editor.player_counts.count()))
                {
                    out.push(format!("  {word} mode={} '{label}'", u8::from(shown)));
                    continue;
                }
                if let Some(pair) = x::diplomacy_pair(word) {
                    let shown = pair.col() <= x::editor_snapshot().player_counts.count();
                    out.push(format!("  {word} mode={}", u8::from(shown)));
                    continue;
                }
                if x::tech_side(word).is_some()
                    || x::tech_arrow(word).is_some()
                    || x::display_epochs(word)
                    || x::max_players(word)
                    || x::set_all_players(word)
                    || x::player_page(word).is_some()
                    || x::tech_filter(word).is_some()
                {
                    out.push(format!("  {word} mode=1"));
                    continue;
                }
                let heading = match word.strip_prefix('%') {
                    Some(slot) => headings.at(strtoul_0(slot)),
                    None => headings.by_id(strtoul_0(word)),
                };
                if let Some(heading) = heading {
                    out.push(format!(
                        "  {word} mode={} '{}'",
                        u8::from(heading.shown),
                        d::editor_string(heading.string)
                    ));
                    continue;
                }
                if word.strip_prefix('%').map_or_else(|| strtoul_0(word) == HELP_ID, |i| strtoul_0(i) == HELP_INDEX) {
                    let help = x::editor_snapshot().help;
                    out.push(format!("  {word} mode={} '{}'", u8::from(help.visible), help.text));
                    continue;
                }
                if word.strip_prefix('%').map_or_else(|| strtoul_0(word) == STATUS_ID, |i| strtoul_0(i) == STATUS_INDEX)
                {
                    let status = x::editor_snapshot().status;
                    out.push(format!("  {word} mode={} '{}'", u8::from(status.visible), status.text));
                    continue;
                }
                if let Some(row) = x::toolbar_row(word) {
                    out.push(format!("  {word} mode={}", u8::from(row.visible(&x::editor_snapshot()))));
                    continue;
                }
                if let Some(filter) = object_filter(word) {
                    let state = x::editor_snapshot().object_fields.filters[filter as usize];
                    out.push(format!("  {word} mode=1 state={}", state as u32));
                    continue;
                }
                if word.strip_prefix('%').map_or_else(
                    || matches!(strtoul_0(word), 0xa1 | 0xcd),
                    |index| {
                        let i = strtoul_0(index);
                        editor.elevation_start.is_some_and(|first| first - 1 == i)
                            || editor.terrain_start.is_some_and(|first| first + 6 == i)
                    },
                ) {
                    out.push(format!("  {word} mode=1"));
                    continue;
                }
                if let Some(row) = x::terrain_row(word) {
                    use crate::editor::editor_terrain::TerrainRow;
                    let mut line =
                        format!("  {word} mode={}", u8::from(row.visible(x::editor_snapshot().terrain.mode)));
                    if matches!(row, TerrainRow::TypeLabel | TerrainRow::ColourLabel) {
                        line += &format!(" '{}'", row.text(d::editor_string));
                    }
                    out.push(line);
                    continue;
                }
                if let Some(row) = x::map_row(word) {
                    let m = x::editor_snapshot();
                    let mut line = format!("  {word} mode={}", u8::from(row.visible(&m.map, m.map_mode)));
                    if matches!(row, MapRow::ChoiceLabel(_) | MapRow::LevelLabel(_) | MapRow::DrawnSeed) {
                        line += &format!(" '{}'", m.map.text(row, &mut d::editor_string));
                    }
                    out.push(line);
                    continue;
                }
                if let Some(row) = x::elevation_row(word) {
                    use crate::editor::editor_elevation::ElevationRow;
                    let state = x::editor_snapshot().elevation;
                    let mut line = format!("  {word} mode={}", u8::from(row.visible(state.tool)));
                    if matches!(row, ElevationRow::Terrain | ElevationRow::Elevation | ElevationRow::Value) {
                        line += &format!(" '{}'", row.text(state, d::editor_string));
                    }
                    out.push(line);
                    continue;
                }
                if let Some(row) = x::brush_row(word) {
                    let mut line = format!("  {word} mode=1");
                    if row == crate::editor::editor_brush::BrushRow::Header {
                        line += &format!(" '{}'", d::brush_label(row));
                    }
                    out.push(line);
                    continue;
                }
                // An unknown script id has the default hidden display mode.
                out.push(format!("  {word} mode=0"));
            }
        }),
        "unitlist" => Box::new(|out, _| {
            let classes = x::editor_snapshot().unit_classes;
            let mut s = format!("  units {}:", classes.labels.len());
            for label in classes.labels.iter().take(6) {
                s += &format!(" '{label}'");
            }
            out.push(s);
        }),
        "unittab" => Box::new(|out, sim_world| {
            // the unit tab's placement state, its list state, rotation, cargo and ghosts
            let (state, angle) = x::unit_tab().map(|tab| (tab.state(), x::unit_angle(&tab))).unwrap_or_default();
            let under = sim_world.editor.unit_under_mouse;
            let mut line = unit_summary(state, under, angle, ee_sim::app::ghosts::count_in(sim_world) as u32);
            let cargo = x::editor_snapshot().cargo;
            line += &format!(" cargo {}:", cargo.ids.len());
            for label in cargo.labels.iter() {
                line += &format!(" '{label}'");
            }
            if let Some(selected) = cargo.selected {
                line += &format!(" selected {selected}");
            }
            out.push(line);
        }),
        "unitpick" => Box::new(|out, sim_world| {
            // unitpick NAME: the unit list's first line starting with NAME ('_' a space) picked
            let name = spaced(w.get(1));
            let classes = x::editor_snapshot().unit_classes;
            if let Some((k, line)) = classes.labels.iter().enumerate().find(|(_, line)| line.starts_with(&name)) {
                #[cfg(not(test))]
                crate::editor::editor_form_ffi::select_unit_class(x::editor(), k, sim_world);
                out.push(format!("  picked {k} '{line}'"));
                return;
            }
            out.push(format!("  no line {name}"));
        }),
        "unitbuild" => Box::new(|_, sim_world| {
            // unitbuild wall X0 Y0 X1 Y1 | gate X Y DIRECTION | cancel: the tab's build tools
            #[cfg(not(test))]
            {
                let Some(tab) = x::unit_tab() else { return };
                let tools = &tab.tools;
                match w1 {
                    "wall" => {
                        let start = EeScreensPoint { x: f(2), y: f(3) };
                        let end = EeScreensPoint { x: f(4), y: f(5) };
                        tools.wall.set(|w| {
                            w.start = start;
                            w.end = end;
                        });
                        placement_ffi::ee_screens_wall_build(target().0, &tools.wall, sim_world);
                    }
                    "gate" => {
                        let (x, y, direction) = (l(2) as i32, l(3) as i32, l(4) as i32);
                        tools.gate.set(|g| {
                            g.tile_x = x;
                            g.tile_y = y;
                            g.direction = direction;
                        });
                        placement_ffi::ee_screens_gate_build(target().0, &tools.gate, f(2), f(3), direction, sim_world);
                    }
                    _ => {
                        if tab.state().placing_wall {
                            placement_ffi::ee_screens_wall_cancel(&tools.wall, sim_world);
                        }
                        if tab.state().placing_gate {
                            placement_ffi::ee_screens_gate_cancel(&tools.gate, sim_world);
                        }
                    }
                }
            }
        }),
        "epoch" => Box::new(|out, _| {
            // epoch ROW START END: a player row's end epoch set, then its start epoch picked
            use crate::editor::editor_players::epochs::EpochField;
            let row = l(1) as usize;
            if row > 16 {
                out.push("  end epochs 0 selection none".into());
                return;
            }
            x::pick_epoch(EpochField { row, start: false }, l(3) as u32);
            x::pick_epoch(EpochField { row, start: true }, l(2) as u32);
            let range = x::editor_snapshot().player_epochs[row];
            out.push(format!("  end epochs {} selection {}", range.end_count(), range.end_index()));
        }),
        "form" => Box::new(|out, _| {
            // form FIRST LAST [GROUP]: the editor form's controls by index
            d::form_digest(l(1) as u32, l(2) as u32, if w.len() > 3 { l(3) } else { -1 }, out);
        }),
        "players" => Box::new(|out, sim_world| d::players_digest(target().0, out, sim_world)),
        "edit" => Box::new(|_, sim_world| {
            // edit ID TEXT: an editor edit box's text set ("-" for none)
            let w2 = w.get(2).map_or("", |s| s.as_str());
            let text = if w2 == "-" { "" } else { w2 };
            #[cfg(not(test))]
            if let Some(control) = instruction_word(w1) {
                if let InstructionControl::Text(field) = control {
                    crate::editor::editor_form_ffi::update_model(x::editor(), |m| {
                        m.instructions_mut().edit(field, text.as_bytes().to_vec());
                    });
                }
                return;
            }
            #[cfg(not(test))]
            if let Some(player) = x::player_row_id(w1).and_then(crate::editor::editor_players::PlayerIdentity::name_row)
            {
                crate::editor::editor_form_ffi::update_model(x::editor(), |m| {
                    m.player_identities[player].edit(text.as_bytes())
                });
                return;
            }
            #[cfg(not(test))]
            if let Some(field) = x::player_row_id(w1).and_then(crate::editor::editor_players::PlayerResource::by_id) {
                crate::editor::editor_form_ffi::update_model(x::editor(), |m| {
                    field.edit(&mut m.player_resources, text)
                });
                return;
            }
            #[cfg(not(test))]
            if let Some(field) = crate::editor::editor_tscreen::EffectText::from_id(match w1 {
                "%203" => 0x97e,
                "%204" => 0x97f,
                "%205" => 0x983,
                _ => strtoul_0(w1),
            }) {
                crate::editor::editor_form_ffi::update_model(x::editor(), |m| {
                    m.trigger_draft.effect_text[field as usize].text = field.edit(text).as_bytes().into();
                });
                return;
            }
            #[cfg(not(test))]
            if w1 == "%201" || strtoul_0(w1) == 0x979 {
                crate::editor::editor_form_ffi::update_model(x::editor(), |m| {
                    m.trigger_draft.effect_amount.text =
                        crate::editor::editor_tscreen::TriggerDraft::number_text(text).into();
                });
                return;
            }
            #[cfg(not(test))]
            if let Some(index) = match (w1, strtoul_0(w1)) {
                ("%163", _) | (_, 0x910) => Some(0),
                ("%164", _) | (_, 0x911) => Some(1),
                _ => None,
            } {
                crate::editor::editor_form_ffi::update_model(x::editor(), |m| m.trigger_draft.set_number(index, text));
                return;
            }
            #[cfg(not(test))]
            if w1 == "%165" || strtoul_0(w1) == 0x915 {
                crate::editor::editor_form_ffi::update_model(x::editor(), |m| {
                    m.trigger_draft.set_chat(text.as_bytes())
                });
                return;
            }
            #[cfg(not(test))]
            if let Some(field) = object_number(w1) {
                crate::editor::editor_form_ffi::update_model(x::editor(), |m| field.edit(&mut m.object_fields, text));
                return;
            }
            #[cfg(not(test))]
            if let Some(slot) = match (w1, strtoul_0(w1)) {
                ("%132", _) | (_, 0x9d2) => Some(0),
                ("%133", _) | (_, 0x9d3) => Some(1),
                _ => None,
            } {
                crate::editor::editor_form_ffi::edit_clause(
                    crate::editor::editor_trigger::ClauseEdit::Delay(slot, text.into()),
                    sim_world,
                );
                return;
            }
            #[cfg(not(test))]
            if w1 == "%148" || strtoul_0(w1) == 0x9e2 {
                crate::editor::editor_form_ffi::change_trigger_options(|options| options.duration = text.into());
                return;
            }
            #[cfg(not(test))]
            if matches!(strtoul_0(w1), 0x7db | 0x963) {
                crate::editor::editor_form_ffi::set_trigger_text(strtoul_0(w1) == 0x963, text.as_bytes());
                return;
            }
            if let Some(MapRow::Edit(edit)) = x::map_row(w1) {
                x::edit_map(edit, text.to_owned());
            }
        }),
        "buttonup" => Box::new(|_, sim_world| {
            #[cfg(not(test))]
            match instruction_word(w1) {
                Some(InstructionControl::Import) => {
                    return crate::editor::editor_instructions_ffi::import_localization(x::editor(), sim_world)
                }
                Some(InstructionControl::Export) => {
                    return crate::editor::editor_instructions_ffi::export_localization(x::editor(), sim_world)
                }
                _ => {}
            }
            #[cfg(not(test))]
            match x::unit_list_control(w1) {
                Some(0x3f4) => return crate::ui_host::ui15a_direct::remove_cargo(x::editor(), sim_world),
                Some(0x3f1) => {
                    return crate::editor::editor_unit_ffi::send_unit_event(
                        x::tab(EditorPage::Units),
                        crate::editor::editor_unit_ffi::UnitEvent::Select,
                        sim_world,
                    )
                }
                _ => {}
            }
            if let Some(filter) = x::tech_filter(w1) {
                return x::select_tech_filter(filter, sim_world);
            }
            #[cfg(not(test))]
            if let Some(id) = x::game_option(w1) {
                return crate::editor::editor_form_ffi::update_model(x::editor(), |model| {
                    if let Some(rule) = GameOptions::rule_by_id(id) {
                        let check = model.game_options.check(rule);
                        *check = !*check;
                    }
                });
            }
            if let Some(pair) = x::diplomacy_pair(w1) {
                return x::toggle_diplomacy(pair);
            }
            if let Some(arrow) = x::tech_arrow(w1) {
                // The script sends only ButtonUp. Single transfers start on ButtonDown.
                if !arrow.single() {
                    x::move_technology(arrow, sim_world);
                }
                return;
            }
            if x::set_all_players(w1) {
                return x::copy_first_player_to_all(sim_world);
            }
            if let Some(page) = x::player_page(w1) {
                return x::select_player_page(page, sim_world);
            }
            #[cfg(not(test))]
            if let Some(filter) = object_filter(w1) {
                return crate::editor::editor_tabsx::cycle_object_filter(x::editor(), filter);
            }
            if let Some(filter) = x::unit_filter(w1) {
                return x::select_unit_filter(filter, sim_world);
            }
            if let Some(palette) = x::unit_palette(w1) {
                return x::check_palette(palette);
            }
            if x::map_row(w1) == Some(MapRow::Create) {
                x::create_map(sim_world);
            }
        }),
        "changesel" => Box::new(|_, sim_world| {
            if let Some(row) = x::player_row_id(w1).and_then(crate::editor::editor_players::civs::Civilization::row) {
                return x::pick_civ(row, l(2) as u32);
            }
            if let Some(row) = x::player_row_id(w1).and_then(crate::editor::editor_players::engine::EngineChoice::row) {
                return x::pick_engine(row, l(2) as u32);
            }
            if let Some(field) = x::player_row_id(w1).and_then(crate::editor::editor_players::epochs::EpochField::by_id)
            {
                return x::pick_epoch(field, l(2) as u32);
            }
            #[cfg(not(test))]
            if let Some(InstructionControl::Media(file)) = instruction_word(w1) {
                return crate::editor::editor_form_ffi::update_model(x::editor(), |m| {
                    m.instructions_mut().files[file as usize].pick(l(2) as usize);
                });
            }
            if x::player_selector(w1) {
                return x::choose_player(l(2) as usize, sim_world);
            }
            if x::max_players(w1) {
                return x::choose_player_count(l(2) as usize, sim_world);
            }
            let map_row = x::map_row(w1);
            if let Some(MapRow::Choice(choice)) = map_row {
                x::pick_map(choice, l(2) as usize);
            }
            #[cfg(not(test))]
            if map_row.is_some() {
                return;
            }
            #[cfg(not(test))]
            if let Some(category) = object_category(w1) {
                return crate::editor::editor_tabsx::select_object_category(
                    x::editor(),
                    category,
                    l(2) as usize,
                    sim_world,
                );
            }
            #[cfg(not(test))]
            if let Some(reference) = object_reference(w1) {
                return crate::editor::editor_tabsx::select_object_reference(
                    x::editor(),
                    reference,
                    l(2) as u32,
                    sim_world,
                );
            }
            #[cfg(not(test))]
            if let Some(role) = object_player(w1) {
                return crate::editor::editor_tabsx::select_object_player(x::editor(), role, l(2) as u32, sim_world);
            }
            #[cfg(not(test))]
            if let Some(choice) = object_choice(w1) {
                return crate::editor::editor_form_ffi::update_model(x::editor(), |m| {
                    choice.select(&mut m.object_fields, l(2) as u32)
                });
            }
            // changesel ID LINE: the original script called SetCurrentSelection and then
            // ChangeSelection. Both fire the operator event, which may have advanced the rows.
            #[cfg(not(test))]
            {
                let id = match w1.strip_prefix('%').map(strtoul_0) {
                    Some(index @ 128..=137) => 0x9ce + index - 128,
                    _ => strtoul_0(w1),
                };
                use crate::editor::editor_trigger::ClauseEdit;
                if let Some(edit) = ClauseEdit::from_combo(id, l(2) as u32) {
                    crate::editor::editor_form_ffi::edit_clause(edit.clone(), sim_world);
                    if matches!(edit, ClauseEdit::Operator(..)) {
                        crate::editor::editor_form_ffi::edit_clause(edit, sim_world);
                    }
                }
            }
        }),
        "enter" => Box::new(|_, sim_world| {
            #[cfg(not(test))]
            if let Some(control) = instruction_word(w1) {
                // SetText and Load place the caret at the start, where a multiline Enter inserts a newline.
                if let InstructionControl::Text(field) = control {
                    crate::editor::editor_form_ffi::update_model(x::editor(), |m| {
                        if field != TextField::Localization {
                            let mut value = m.instructions.field(field).to_vec();
                            value.insert(0, b'\n');
                            m.instructions_mut().edit(field, value);
                        }
                    });
                }
                return;
            }
            #[cfg(not(test))]
            if matches!(
                object_number(w1),
                Some(
                    crate::editor::editor_object::ObjectNumber::Minimum
                        | crate::editor::editor_object::ObjectNumber::Maximum
                )
            ) {
                crate::editor::editor_tabsx::commit_object_counts(x::editor(), sim_world);
                return;
            }
            if w1 == "%165" || matches!(strtoul_0(w1), 0x7db | 0x915) {
                x::trigger_call(TriggerCommand::SelectName, sim_world);
            }
        }),
        "tscreen" => Box::new(|_, sim_world| {
            // tscreen select N|new|dup|delete|up|down|sort|name: the trigger tab's list buttons
            match w1 {
                "select" => {
                    let count = x::editor_snapshot().trigger_entries.names.len();
                    match scripted_trigger_row(l(2) as u32, count) {
                        Some(row) => x::trigger_call(TriggerCommand::ChooseEntry(row), sim_world),
                        None => x::trigger_call(TriggerCommand::SelectEntry, sim_world),
                    }
                }
                "new" => x::trigger_call(TriggerCommand::NewEntry, sim_world),
                "dup" => x::trigger_call(TriggerCommand::DuplicateEntry, sim_world),
                "delete" => x::trigger_call(TriggerCommand::DeleteEntry, sim_world),
                "up" => x::trigger_call(TriggerCommand::IncPriority, sim_world),
                "down" => x::trigger_call(TriggerCommand::DecPriority, sim_world),
                "sort" => x::trigger_call(TriggerCommand::AlphaSort, sim_world),
                _ => x::trigger_call(TriggerCommand::SelectName, sim_world),
            }
        }),
        "tsclick" => Box::new(|_, sim_world| {
            // tsclick select|add UNIT: the object screen's click (EESETSAMouseClick) posted
            let a = h(target().0, O::TsClickNew, 0, &[], sim_world) as usize;
            let id = unit_ref(target().0, w.get(2).map_or("", |s| s.as_str()), sim_world);
            let kind = if w1 == "select" { MESSAGE_SELECT_UNIT } else { MESSAGE_ALWAYS_ADD_UNIT_TO_SELECTED_GROUP };
            h(target().0, O::ClickSetMessage, a, &[x::record(kind, Some(id)) as i64], sim_world);
            x::post_action(target().0, a, sim_world);
            x::deref(a, sim_world);
        }),
        "fire" => Box::new(|_, sim_world| {
            if x::unit_palette(w1).is_some() {
                return x::fire_palette(sim_world);
            }
            let id = match w1.strip_prefix('%').map(strtoul_0) {
                Some(index @ 138..=145) => 0x9d8 + index - 138,
                _ => strtoul_0(w1),
            };
            if let Some(action) = crate::editor::editor_trigger::StatementAction::from_control(id) {
                x::statement_action(action, sim_world);
                return;
            }
            if strtoul_0(w1) == 0x89a {
                #[cfg(not(test))]
                {
                    crate::editor::scenario_editor_ffi::dispatch(
                        x::editor(),
                        crate::editor::scenario_editor::ScenarioEvent::CenterCameraOnArea,
                        sim_world,
                    );
                }
            }
        }),
        "tscreenstate" => Box::new(|out, sim_world| {
            // the trigger tab's list, open sub-screen and the sub-screens' selections
            let state = x::editor_snapshot();
            let screen = state.trigger_screen.unwrap_or_default() as u32;
            let entries = state.trigger_entries;
            let n = entries.names.len();
            let mut line = format!(
                "  tscreen screen={screen} storing={} list {n}:",
                h(target().0, O::TriggerStoring, 0, &[], sim_world)
            );
            for name in entries.names.iter().take(6) {
                line += &format!(" '{name}'");
            }
            match entries.selected {
                Some(v) => line += &format!(" selected {v}"),
                None => line += " none",
            }
            for page in TriggerSubScreen::ALL {
                let k = page as u32;
                let (selection, has) = x::sub_selection(page);
                line += &format!(" s{k}={selection}{}", if has { "+" } else { "-" });
            }
            out.push(line);
        }),
        "triggerstate" => Box::new(|out, sim_world| d::trigger_digest(target().0, out, sim_world)),
        "object" => Box::new(|out, sim_world| d::object_digest(target().0, out, sim_world)),
        "sm" => Box::new(|out, sim_world| d::scenario_list_step(target().0, w, out, sim_world)),
        "formstate" => Box::new(|out, sim_world| d::form_state(out, sim_world)),
        "loadtext" => Box::new(|_, _| {
            // loadtext TEXT|-: the form's SetLoadText ('_' a space)
            #[cfg(not(test))]
            let text = if w1 == "-" { String::new() } else { spaced(w.get(1)) };
            #[cfg(not(test))]
            crate::editor::editor_form_ffi::set_load_text(text.as_bytes());
        }),
        "fsel" => Box::new(|_, sim_world| {
            // fsel add|remove UNIT | fsel first | fsel clear: the form's selection members
            match w1 {
                "first" => {
                    x::form_call(FormCommand::DeselectFirst, sim_world);
                }
                "clear" => {
                    x::form_call(FormCommand::ClearSelection, sim_world);
                }
                _ => {
                    let id = unit_ref(target().0, w.get(2).map_or("", |s| s.as_str()), sim_world) as u32;
                    let u = {
                        let world = &*sim_world;
                        ee_sim::units::ffi::UnitLookup::Live.resolve_in(world, id)
                    };
                    match u {
                        Some(u) if w1 == "add" => x::form_call(FormCommand::Select(u), sim_world),
                        Some(_) => x::form_call(FormCommand::Deselect(u), sim_world),
                        None => {}
                    }
                }
            }
        }),
        "formcall" => Box::new(|_, sim_world| {
            // formcall store|resume: the form's RefreshCurrentGroup / ResumeCurrentGroup
            let what = if w1 == "store" { FormCommand::StoreGroup } else { FormCommand::ResumeGroup };
            x::form_call(what, sim_world);
        }),
        "gameview" => Box::new(|_, sim_world| {
            // gameview L T R B HIDDEN: the form's SetGameView
            x::form_call(FormCommand::SetView { rectangle: [f(1), f(2), f(3), f(4)], hidden: l(5) != 0 }, sim_world);
        }),
        "trigreport" => Box::new(|out, sim_world| d::trigger_report(target().0, w1 == "setup", out, sim_world)),
        "terrainstate" => Box::new(|out, _| d::terrain_digest(out)),
        "terrainpick" | "terraincolor" => Box::new(|_, sim_world| {
            // Scripted list clicks clamp to the last available row.
            if let Some(tab) = x::terrain_tab() {
                let colour = c == "terraincolor";
                let n = if colour { tab.ramps.len() } else { tab.entries.len() };
                if n > 0 {
                    x::pick_terrain((l(1) as u32).min(n as u32 - 1), colour, sim_world);
                }
            }
        }),
        "terrainpaint" => Box::new(|out, sim_world| {
            // terrainpaint L T R B: the paint area's CreatePaintAction over an area, posted
            use crate::editor::editor_terrain::PaintAction;
            let a = match x::terrain_paint() {
                PaintAction::None => None,
                PaintAction::Terrain(t, c) => Some(SePaintKind::Terrain { terrain: t, texture: c }),
                PaintAction::Bulldozer => Some(SePaintKind::Bulldozer),
            };
            let centered = x::editor_snapshot().terrain_centered;
            out.push(format!(
                "  paint {} centered={}",
                if a.is_some() { "action" } else { "none" },
                if centered { "1" } else { "0" }
            ));
            if let Some(a) = a {
                paint(target().0, a, [l(1), l(2), l(3), l(4)], sim_world);
            }
        }),
        "terrainmouse" => Box::new(|_, sim_world| {
            // terrainmouse X Y | terrainmouse update: the tab's MouseMove or Update
            #[cfg(not(test))]
            {
                use crate::editor::editor_form::GroupCall;
                let call = if w1 == "update" { GroupCall::Update } else { GroupCall::MouseMove([f(1), f(2)]) };
                if let Some(tab) = x::tab(EditorPage::Terrain) {
                    crate::editor::editor_groups_ffi::dispatch(tab, call, sim_world);
                }
            }
        }),
        "brushhl" => Box::new(|_, _| {
            x::brush_highlight([f(1), f(2)], l(3) != 0);
        }),
        "techfill" => Box::new(|_, sim_world| {
            #[cfg(not(test))]
            if let Some(side) = x::tech_side(w1) {
                crate::editor::editor_players::tech::live::transfer(
                    x::editor(),
                    side,
                    l(2) as usize..=l(3) as usize,
                    sim_world,
                );
            }
        }),
        "techstate" => Box::new(|out, sim_world| d::tech_digest(out, sim_world)),
        "digest" => Box::new(|out, sim_world| {
            // the world flushed first: the physics thread flushes it on its own clock otherwise
            ee_sim::app::active::flush_world(target().0, sim_world);
            d::digest(target().0, w1, out, sim_world);
        }),
        _ => return Step::Unknown,
    };
    run(code)
}

/// `%g` of a value the C++ printed as a float (kept for the unit tests' formats).
pub fn g_text(v: f32) -> String {
    g(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_commands_do_not_require_a_live_ui_queue() {
        assert_eq!(step(&[]), Step::Unknown);
        assert_eq!(step(&["unknown-command".into()]), Step::Unknown);
    }

    #[test]
    fn trigger_slider_ids_and_reserved_form_indices_address_the_same_model() {
        assert_eq!(trigger_slider("%173", None), Some(TriggerSlider::Hour));
        assert_eq!(trigger_slider("0x942", None), Some(TriggerSlider::Hour));
        for index in 0..4 {
            let slider = Some(TriggerSlider::Effect(index));
            assert_eq!(trigger_slider(&format!("%{}", 216 + index), Some(216)), slider);
            assert_eq!(trigger_slider(&format!("{:#x}", 0x9a6 + index), None), slider);
        }
        for other in ["%172", "%174", "%215", "%220", "0x9a5", "0x9aa", "173", "216", "0x160", "416"] {
            assert_eq!(trigger_slider(other, Some(216)), None);
        }
        assert_eq!(trigger_slider("%216", None), None);
    }

    #[test]
    fn object_mode_replay_recognizes_only_the_two_radio_ids_and_indices() {
        use crate::editor::editor_object::ObjectMode;
        assert_eq!(object_radio("%228"), Some(ObjectMode::Map));
        assert_eq!(object_radio("%229"), Some(ObjectMode::Specification));
        assert_eq!(object_radio("0x834"), Some(ObjectMode::Map));
        assert_eq!(object_radio("0x835"), Some(ObjectMode::Specification));
        assert_eq!(object_radio("228"), None);
        assert_eq!(object_radio("%230"), None);
        assert_eq!(object_choice("%248"), Some(crate::editor::editor_object::ObjectChoice::Proximity));
        assert_eq!(object_choice("0x849"), None);
        assert_eq!(object_choice("%251"), object_choice("0x84b"));
        assert_eq!(object_choice("%249"), None);
        assert_eq!(object_reference("%249"), object_reference("0x849"));
        assert_eq!(object_reference("%246"), object_reference("0x847"));
        assert_eq!(object_reference("%242"), object_reference("0x859"));
        assert_eq!(object_player("%236"), Some(crate::editor::editor_object::ObjectPlayer::Owner));
        assert_eq!(object_player("%259"), object_player("0x84f"));
        assert_eq!(object_player("%263"), object_player("0x853"));
        assert_eq!(object_player("0x841"), None);
        assert_eq!(object_category("%238"), Some(crate::editor::editor_object::ObjectCategory::Family));
        assert_eq!(object_category("%240"), object_category("0x841"));
        assert_eq!(object_choice("%261"), object_choice("0x851"));
        assert_eq!(object_filter("%250"), Some(crate::editor::editor_object::ObjectFilter::Attribute));
        assert_eq!(object_filter("0x84a"), object_filter("%250"));
        assert_eq!(object_number("%253"), object_number("0x84a"));
        assert_eq!(object_flag("%234"), Some(crate::editor::editor_object::ObjectFlag::Dynamic));
    }

    #[test]
    fn scripted_trigger_page_and_list_selection_match_the_retired_controls() {
        for page in TriggerSubScreen::ALL {
            assert_eq!(trigger_radio(&format!("%{}", 98 + page as u32)), Some(page));
            assert_eq!(trigger_radio(&format!("{:#x}", 0x7d0 + page as u32)), Some(page));
        }
        for word in ["%97", "%103", "0x7cf", "0x7d5"] {
            assert_eq!(trigger_radio(word), None);
        }
        assert_eq!(scripted_trigger_row(9, 1), Some(0));
        assert_eq!(scripted_trigger_row(9, 3), Some(2));
        assert_eq!(scripted_trigger_row(1, 3), Some(1));
        assert_eq!(scripted_trigger_row(0, 0), None);
    }

    #[test]
    fn sscanf_two_longs() {
        assert_eq!(two_longs("3,4"), Some((3, 4)));
        assert_eq!(two_longs(" -3, 4x"), Some((-3, 4)));
        assert_eq!(two_longs("3 ,4"), None);
        assert_eq!(two_longs("3"), None);
        assert_eq!(two_longs(",4"), None);
    }

    #[test]
    fn elevation_pattern() {
        let d = elevation_heights(3, 2);
        assert_eq!(d.len(), 6);
        // y 0: |0 - 2| * 500 / 2 = 500 -> 300 - 500 - 20 + (x * 37) % 41
        assert_eq!(d[0], -220);
        assert_eq!(d[1], -220 + 37);
        assert_eq!(d[3], 280);
    }

    #[test]
    fn unit_summary_keeps_replay_flag_order_and_precision() {
        use crate::editor::editor_unit::{UnitFilters, UnitPalette, UnitSort, UnitState};
        let listed = Some((UnitPalette::Naval, UnitFilters { world: true, sort: UnitSort::Epoch }));
        let state = UnitState { placing: true, placing_gate: true, listed, ..Default::default() };
        assert_eq!(unit_summary(state, None, 1.25, 2), "  unit tab flags=5 under=-1 list=2/1/0 angle=1.2500 ghosts=2");
        let state = UnitState { placing_wall: true, gate_held: true, ..Default::default() };
        assert_eq!(
            unit_summary(state, Some(SavedUnitId::new(8)), 0., 0),
            "  unit tab flags=10 under=8 list=6/3/2 angle=0.0000 ghosts=0"
        );
    }

    #[test]
    fn placement_matrix() {
        let t = placed(0.0, 1.5, 2.5, 3.0);
        assert_eq!((t.m[0][3], t.m[1][3], t.m[2][3]), (1.5, 2.5, 3.0));
        assert_eq!(t.m[0][0], 1.0);
        assert_eq!(g_text(0.25), "0.25");
    }
}
