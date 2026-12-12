//! The terrain palette owns its sorted table rows and thumbnails. The model holds the selected
//! type, colour, paint mode and current preview. The game form hosts the world canvas.

mod preview;
pub(crate) use preview::Preview;
mod rows;
use crate::screens::editor_form::SharedEditorModel;
pub(crate) use rows::TerrainRow;

use crate::screens::editor_elevation::{EE_SCREENS_SEEL_OP_HIGHLIGHT, EE_SCREENS_SEEL_OP_MOUSE};
use crate::screens::editor_players::{SeplHost, EE_SCREENS_SEPL_OP_DELETE};

/// The in-editor tables into the buffer p0 (up to i1 entries; p0 0: none written) -> their count: i0 0 the colour
/// types (`EETerrainTypeTable`), 1 the terrains (`EETerrainTable`, sorted by their localized names without case).
pub const EE_SCREENS_SETN_OP_TABLES: u32 = 1000;
/// The terrain p0 -> its first unit class (-1: none); i0 its id, i1 its colour type, i2 ambients only, i3 its unit
/// class count; its preview texture into p1.
pub const EE_SCREENS_SETN_OP_TERRAIN: u32 = 1001;
/// The colour type p0 -> its id.
pub const EE_SCREENS_SETN_OP_COLOR_TYPE: u32 = 1002;
/// The colour type table of the id i0 (`EETerrainTypeTable::Get`) into p0.
pub const EE_SCREENS_SETN_OP_TYPE_TABLE: u32 = 1003;
/// A paint type radio (`EEUIFSETRBPaintType`, id i0, the string i1, the index i2, checked i3) at (f0, f1) on the
/// form p1, its label's background at 0.4, its text yellow -> into p0 (not added).
pub const EE_SCREENS_SETN_OP_RADIO: u32 = 1004;
/// The type list (`EESEUITerrainTypeLB`, id 0xcc) on the form p1 at (f0, f1), f2 x 85, the index i1: the i0 terrains
/// of p2[1] named, each with the colour set p2[2][k]; its event over the tab p2[0], its text yellow, the selection's
/// background clear, its own at 0.4, added to group 3 -> into p0.
pub const EE_SCREENS_SETN_OP_TYPE_LIST: u32 = 1005;
/// The colour list (`EESEUITerrainColorLB`, id 0xcf) on the form p1 at (f0, f1), f2 x 85, the index i1: the i0 colour
/// types of p2[1], each its colours; its event over the tab p2[0], its line i2 selected, the selection's background
/// clear, its own at 0.4, added to group 3 -> into p0.
pub const EE_SCREENS_SETN_OP_COLOR_LIST: u32 = 1006;
/// The paint area (`EEUIFSETerrainPaint`, id 205, 1024 x 606 at the top left) over the scroll p2[0]
/// and the tab p2[1] on the form p1, the index i0, added to group 3 -> into p0.
pub const EE_SCREENS_SETN_OP_PAINT: u32 = 1007;
/// The preview bitmap (`UIBitmap`, id 0xc9, 64 x 64, a new `GEBitmap`) on the form p1 at (f0, f1), the index i0,
/// added to group 3 -> into p0.
pub const EE_SCREENS_SETN_OP_BITMAP: u32 = 1008;
/// The terrain previews loaded (i0 1) or released (0).
pub const EE_SCREENS_SETN_OP_PREVIEWS: u32 = 1009;
/// The control p0 added to the form p1's group i0.
pub const EE_SCREENS_SETN_OP_ADD: u32 = 1010;
/// -> the selected line of the type list (i0 0) or colour list (1) p0, -1: none.
pub const EE_SCREENS_SETN_OP_SELECTION: u32 = 1011;
/// The type list p0's line i0 given the texture p1 (the old one dereferenced, the new one referenced).
pub const EE_SCREENS_SETN_OP_SET_TEXTURE: u32 = 1012;
/// The unit class i0's button texture into p0 -> whether the class exists.
pub const EE_SCREENS_SETN_OP_CLASS_BUTTON: u32 = 1013;
/// -> whether the type list p0's line i0 has a texture.
pub const EE_SCREENS_SETN_OP_LINE_TEXTURE: u32 = 1014;
/// The bitmap p1 shows the type list p0's line i0's texture, stretched over the bitmap's rectangle.
pub const EE_SCREENS_SETN_OP_SHOW_PREVIEW: u32 = 1015;
/// The colour list p0's line i0 selected (no event).
pub const EE_SCREENS_SETN_OP_COLOR_SELECT: u32 = 1016;
/// The control p0's selection-changed event fired.
pub const EE_SCREENS_SETN_OP_FIRE: u32 = 1017;
/// The bitmap p0 marked dirty.
pub const EE_SCREENS_SETN_OP_DIRTY: u32 = 1018;
/// -> the colour count of the colour list p0's line i0.
pub const EE_SCREENS_SETN_OP_COLOR_COUNT: u32 = 1019;
/// The bitmap p1's corners: the colour list p0's line i0's colours 0, i1, i2 and i3.
pub const EE_SCREENS_SETN_OP_TINT: u32 = 1020;
/// The load thread of the form p0 asked to load (i0 0x408) or unload (0x409) the terrain id i1.
pub const EE_SCREENS_SETN_OP_POST: u32 = 1021;
/// The paint area p0's centring set to i3 (-1: kept); a new paint action of i0 (0 terrain with the terrain i1 and the
/// colour type i2, 1 the bulldozer, -1 none) into p1.
pub const EE_SCREENS_SETN_OP_PAINT_ACTION: u32 = 1022;

/// `EE_SCREENS_SEEL_OP_HIGHLIGHT`'s i0: the terrain tab's (the map point under the mouse, centred by i1).
pub const EE_SCREENS_SEEL_HIGHLIGHT_POINT: i32 = 1;

/// The tab's members (`ee_screens_setn_call`).
pub const EE_SCREENS_SETN_UPDATE: u32 = 1;
pub const EE_SCREENS_SETN_MOUSE_MOVE: u32 = 2;
pub const EE_SCREENS_SETN_ENTER: u32 = 3;
pub const EE_SCREENS_SETN_LEAVE: u32 = 4;
/// The type list's and the colour list's selection-changed events (the list at p).
pub const EE_SCREENS_SETN_TYPE_CHANGE: u32 = 5;
pub const EE_SCREENS_SETN_COLOR_CHANGE: u32 = 6;

/// The gate's reads (`ee_screens_setn_get`): the selected terrain, the terrains' count and ids, the colour types'.
pub const EE_SCREENS_SETN_GET_SELECTED: u32 = 1;
pub const EE_SCREENS_SETN_GET_TERRAIN_COUNT: u32 = 2;
pub const EE_SCREENS_SETN_GET_TERRAIN_ID: u32 = 3;
pub const EE_SCREENS_SETN_GET_COLOR_COUNT: u32 = 4;
pub const EE_SCREENS_SETN_GET_COLOR_ID: u32 = 5;

const IDS_SE_TERRAIN: i32 = 20508;
const IDS_BULLDOZER: i32 = 20510;
const IDS_TERRAIN_TYPE: u32 = 20511;
const IDS_TERRAIN_COLOR: u32 = 20542;

const ID_TERRAIN_BUTTON: u32 = 0xc8;
const ID_BITMAP: u32 = 0xc9;
const ID_MOUNTAINS_BUTTON: u32 = 0xca;
const ID_TYPE_LABEL: u32 = 0xcb;
const ID_TYPE_LIST: u32 = 0xcc;
const ID_COLOR_LABEL: u32 = 0xce;
const ID_COLOR_LIST: u32 = 0xcf;

const LOAD: i32 = 0x408;
const UNLOAD: i32 = 0x409;
/// Painting mode shared by the editor, its paint area and the legacy radio callbacks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TerrainPaintMode {
    #[default]
    Terrain,
    Bulldozer,
}

impl TerrainPaintMode {
    pub const fn control_id(self) -> u32 {
        match self {
            Self::Terrain => ID_TERRAIN_BUTTON,
            Self::Bulldozer => ID_MOUNTAINS_BUTTON,
        }
    }

    pub(crate) fn from_radio(id: u32) -> Option<Self> {
        match id {
            ID_TERRAIN_BUTTON => Some(Self::Terrain),
            ID_MOUNTAINS_BUTTON => Some(Self::Bulldozer),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct TerrainSelection {
    pub mode: TerrainPaintMode,
    pub kind: Option<u32>,
    pub colour: Option<u32>,
    pub kind_top: usize,
    pub colour_top: usize,
}

pub(crate) const PALETTE_ROWS: usize = 5;

fn call<H: SeplHost + ?Sized>(
    h: &mut H,
    op: u32,
    p: [usize; 3],
    i: [i32; 4],
    f: [f32; 4],
) -> (i32, [i32; 4], [f32; 4]) {
    let (mut i, mut f) = (i, f);
    let r = h.op(op, p, &mut i, &mut f);
    (r, i, f)
}

fn op<H: SeplHost + ?Sized>(h: &mut H, op: u32, p: [usize; 3], i: [i32; 4]) -> i32 {
    call(h, op, p, i, [0.0; 4]).0
}

/// A control the host makes into its p0.
fn make<H: SeplHost + ?Sized>(h: &mut H, op: u32, p: [usize; 2], i: [i32; 4], f: [f32; 4]) -> usize {
    let mut out = 0usize;
    call(h, op, [&mut out as *mut usize as usize, p[0], p[1]], i, f);
    out
}

/// One terrain as the tab reads it.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
struct Terrain {
    table: usize,
    id: i32,
    colour_type: i32,
}

/// The paint area's action (`CreatePaintAction`): none, a terrain (its id, the colour type's id), the bulldozer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PaintAction {
    None,
    Terrain(i32, i32),
    Bulldozer,
}

#[derive(Default)]
pub struct TerrainTab {
    form: usize,
    terrains: Vec<Terrain>,
    pub(crate) entries: Vec<(String, String)>,
    pub(crate) ramps: Vec<Vec<[f32; 3]>>,
    colours: Vec<(usize, i32)>,
    /// each terrain's colour set (the colour list's line)
    pub(crate) sets: Vec<i32>,
    pub(crate) previews: std::sync::Arc<[Option<iced_core::image::Handle>]>,
    paint: usize,
    model: SharedEditorModel,
}

fn tables<H: SeplHost + ?Sized>(h: &mut H, kind: i32) -> Vec<usize> {
    let n = op(h, EE_SCREENS_SETN_OP_TABLES, [0; 3], [kind, 0, 0, 0]).max(0) as usize;
    let mut v = vec![0usize; n];
    op(h, EE_SCREENS_SETN_OP_TABLES, [v.as_mut_ptr() as usize, 0, 0], [kind, n as i32, 0, 0]);
    v
}

impl TerrainTab {
    pub(crate) fn from_tables<H: SeplHost + ?Sized>(h: &mut H, form: usize, model: SharedEditorModel) -> Self {
        let mut t = TerrainTab { form, model, ..Default::default() };
        for c in tables(h, 0) {
            let id = op(h, EE_SCREENS_SETN_OP_COLOR_TYPE, [c, 0, 0], [0; 4]);
            t.colours.push((c, id));
        }
        for table in tables(h, 1) {
            let (_, i, _) = call(h, EE_SCREENS_SETN_OP_TERRAIN, [table, 0, 0], [0; 4], [0.0; 4]);
            t.terrains.push(Terrain { table, id: i[0], colour_type: i[1] });
        }

        // each terrain's colour set: the colour list's line of its colour type (0 without one)
        let mut sets = vec![0i32; t.terrains.len()];
        for (k, terrain) in t.terrains.iter().enumerate() {
            let mut ty = 0usize;
            op(
                h,
                EE_SCREENS_SETN_OP_TYPE_TABLE,
                [&mut ty as *mut usize as usize, 0, 0],
                [terrain.colour_type, 0, 0, 0],
            );
            if ty == 0 {
                continue;
            }
            if let Some(j) = t.colours.iter().position(|c| c.0 == ty) {
                sets[k] = j as i32;
            }
        }
        t.model.lock().terrain = TerrainSelection {
            mode: TerrainPaintMode::Terrain,
            kind: (!t.terrains.is_empty()).then_some(0),
            colour: sets.first().copied().map(|set| set as u32),
            colour_top: (sets.first().copied().unwrap_or_default() as usize).saturating_sub(PALETTE_ROWS - 1),
            kind_top: 0,
        };
        t.sets = sets;

        t
    }

    pub(crate) fn add_canvas<H: SeplHost + ?Sized>(&mut self, h: &mut H, p2: [usize; 2], index: &mut u32) {
        self.paint =
            make(h, EE_SCREENS_SETN_OP_PAINT, [self.form, p2.as_ptr() as usize], [*index as i32, 0, 0, 0], [0.0; 4]);
        *index += 1;
    }

    /// Keep stable form indices for the six palette rows, world canvas and preview.
    pub(crate) fn mount<H: SeplHost + ?Sized>(&mut self, h: &mut H, scroll: [usize; 2], index: &mut u32) {
        self.model.lock().terrain_start = Some(*index);
        *index += 6;
        self.add_canvas(h, scroll, index);
        *index += 1;
    }

    /// Use the same filtered, sorted table order for the palette, paint actions and preview.
    pub(crate) fn load_palette(
        &mut self,
        mut entry: impl FnMut(usize) -> (String, String),
        mut ramp: impl FnMut(usize) -> Vec<[f32; 3]>,
    ) {
        self.entries = self.terrains.iter().map(|terrain| entry(terrain.table)).collect();
        self.ramps = self.colours.iter().map(|&(table, _)| ramp(table)).collect();
    }

    pub fn destroy<H: SeplHost + ?Sized>(&self, h: &mut H) {
        if self.paint != 0 {
            op(h, EE_SCREENS_SEPL_OP_DELETE, [self.paint, 0, 0], [0; 4]);
        }
    }

    fn post<H: SeplHost + ?Sized>(&self, h: &mut H, message: i32, terrain: usize) {
        op(h, EE_SCREENS_SETN_OP_POST, [self.form, 0, 0], [message, self.terrains[terrain].id, 0, 0]);
    }

    pub fn enter<H: SeplHost + ?Sized>(&self, h: &mut H) {
        self.model.lock().terrain_active = true;
        let selected = self.model.lock().terrain.kind;
        self.refresh_preview();
        if let Some(s) = selected {
            self.post(h, LOAD, s as usize);
        }
    }

    /// The selected preview persists when the tab closes, but the list no longer shows thumbnails.
    pub fn leave<H: SeplHost + ?Sized>(&self, h: &mut H) {
        let selected = self.model.lock().terrain.kind;
        if let Some(s) = selected {
            if (s as usize) < self.terrains.len() {
                self.post(h, UNLOAD, s as usize);
            }
        }
        self.model.lock().terrain_active = false;
    }

    /// `SelectTerrain(line)`: the old terrain unloaded, the new one loaded (none out of range).
    pub fn select_terrain<H: SeplHost + ?Sized>(&self, h: &mut H, line: u32) {
        let old = self.model.lock().terrain.kind;
        if let Some(old) = old {
            self.post(h, UNLOAD, old as usize);
        }
        if (line as usize) < self.terrains.len() {
            self.model.lock().terrain.kind = Some(line);
            self.post(h, LOAD, line as usize);
        } else {
            self.model.lock().terrain.kind = None;
        }
    }

    /// The iced lists supply the chosen row directly. The type list also selects its default colour.
    pub(crate) fn pick_type<H: SeplHost + ?Sized>(&self, h: &mut H, row: u32) {
        if let Some(&set) = self.sets.get(row as usize) {
            {
                let mut model = self.model.lock();
                let terrain = &mut model.terrain;
                terrain.colour = Some(set as u32);
                // Selecting a type scrolls its default colour into view.
                let row = set as usize;
                terrain.colour_top = terrain.colour_top.clamp(row.saturating_sub(PALETTE_ROWS - 1), row);
            }
            self.select_terrain(h, row);
            self.refresh_preview();
        }
    }

    pub(crate) fn pick_colour(&self, row: u32) {
        if (row as usize) < self.colours.len() {
            self.model.lock().terrain.colour = Some(row);
            self.refresh_preview();
        }
    }

    /// `Update`: the highlight follows the mouse while the editor is the current form.
    pub fn update<H: SeplHost + ?Sized>(&self, h: &mut H) {
        let (current, _, f) = call(h, EE_SCREENS_SEEL_OP_MOUSE, [self.form, 0, 0], [0; 4], [0.0; 4]);
        if current != 0 {
            self.mouse_move(h, [f[0], f[1]]);
        }
    }

    /// `MouseMove(location)`: the brush highlight at the map point under it inside the game view (centred unless
    /// the bulldozer is checked), else hidden.
    pub fn mouse_move<H: SeplHost + ?Sized>(&self, h: &mut H, at: [f32; 2]) {
        let bulldozer = self.model.lock().terrain.mode == TerrainPaintMode::Bulldozer;
        call(
            h,
            EE_SCREENS_SEEL_OP_HIGHLIGHT,
            [self.form, 0, 0],
            [EE_SCREENS_SEEL_HIGHLIGHT_POINT, i32::from(!bulldozer), 0, 0],
            [at[0], at[1], 0.0, 0.0],
        );
    }

    /// `CreatePaintAction`'s choice: the terrain radio checked, a terrain with its colour type (the selected one, else
    /// the terrain's own type used as a line, an id 0 past the list's end; none without a selected terrain), else the
    /// bulldozer.
    pub fn paint_action(&self) -> (PaintAction, Option<bool>) {
        let selection = self.model.lock().terrain;
        if selection.mode == TerrainPaintMode::Bulldozer {
            return (PaintAction::Bulldozer, Some(false));
        }
        let Some(ty) = selection.kind else { return (PaintAction::None, None) };
        let Some(terrain) = self.terrains.get(ty as usize) else { return (PaintAction::None, None) };
        let colour = selection.colour.unwrap_or(terrain.colour_type as u32);
        let colour_id = self.colours.get(colour as usize).map_or(0, |c| c.1);
        (PaintAction::Terrain(terrain.id, colour_id), Some(true))
    }

    /// `CreatePaintAction` on the paint area `paint` -> the new action (0: none).
    pub fn create_paint_action<H: SeplHost + ?Sized>(&self, h: &mut H, paint: usize) -> usize {
        let (action, centred) = self.paint_action();
        let (kind, a, b) = match action {
            PaintAction::None => (-1, 0, 0),
            PaintAction::Terrain(t, c) => (0, t, c),
            PaintAction::Bulldozer => (1, 0, 0),
        };
        let mut out = 0usize;
        let centred = centred.map_or(-1, i32::from);
        op(h, EE_SCREENS_SETN_OP_PAINT_ACTION, [paint, &mut out as *mut usize as usize, 0], [kind, a, b, centred]);
        out
    }

    /// The gate's reads (`EE_SCREENS_SETN_GET_*`).
    pub fn get(&self, what: u32, k: u32) -> i32 {
        match what {
            EE_SCREENS_SETN_GET_SELECTED => self.model.lock().terrain.kind.map_or(-1, |s| s as i32),
            EE_SCREENS_SETN_GET_TERRAIN_COUNT => self.terrains.len() as i32,
            EE_SCREENS_SETN_GET_TERRAIN_ID => self.terrains.get(k as usize).map_or(-1, |t| t.id),
            EE_SCREENS_SETN_GET_COLOR_COUNT => self.colours.len() as i32,
            EE_SCREENS_SETN_GET_COLOR_ID => self.colours.get(k as usize).map_or(-1, |c| c.1),
            _ => 0,
        }
    }
}

#[cfg(test)]
mod tests;
