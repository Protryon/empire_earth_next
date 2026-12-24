//! The trigger tab's area editor. The shared model owns both geometry and selection mode.
//! Iced renders the controls. The host supplies scenario data, map picking and pointer capture.

use ee_sim::ids::ScenarioElementId;

use crate::editor::editor_effects::ListEdit;
use crate::editor::editor_form::SharedEditorModel;
use crate::editor::editor_tsubs::PageEvent;

/// An area as the scenario holds it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StoredArea {
    pub rectangle: [f32; 4],
    pub anchor: [i32; 2],
    pub has_rectangle: bool,
    pub has_anchor: bool,
    pub mode: AreaMode,
}

/// The left mouse button.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LeftButton {
    pub held: bool,
    pub just_pressed: bool,
    pub just_released: bool,
}

/// The scenario's areas, the map under a point of the screen and the mouse.
pub trait AreaHost {
    /// The trigger tab's text box hidden and its alphabetical sort shown.
    fn activate(&mut self, sim_world: &mut ee_sim::World);
    fn edit_list(&mut self, edit: ListEdit, sim_world: &mut ee_sim::World);
    /// The area at a place of the scenario's list. Nothing happens for one that is not there.
    fn area_at(&mut self, place: u32, sim_world: &ee_sim::World) -> Option<ScenarioElementId>;
    /// The area, its name and text shown on the trigger tab.
    fn load(&mut self, area: ScenarioElementId, sim_world: &mut ee_sim::World) -> StoredArea;
    /// The area's name and text from the trigger tab, and its mode.
    fn store(&mut self, area: ScenarioElementId, mode: AreaMode, sim_world: &mut ee_sim::World);
    fn set_rectangle(&mut self, area: ScenarioElementId, rectangle: [f32; 4], sim_world: &mut ee_sim::World);
    fn set_anchor(&mut self, area: ScenarioElementId, anchor: [i32; 2], sim_world: &mut ee_sim::World);

    fn mouse(&self) -> [f32; 2];
    fn left_button(&self) -> LeftButton;
    fn in_view(&self, point: [f32; 2]) -> bool;
    /// The tile the map picks under the point.
    fn pick(&self, point: [f32; 2], sim_world: &ee_sim::World) -> Option<[i32; 2]>;
    /// The ground under the point, at the height of the closest tile.
    fn ground(&self, point: [f32; 2], sim_world: &ee_sim::World) -> [i32; 2];
    /// The mouse and the edge scrolling confined to the game view for a drag / given the window again.
    fn begin_paint(&mut self);
    fn end_paint(&mut self);
}

/// The lines the edge scrolling starts at within `bounds`: its last column and row.
pub(crate) fn scroll_edges([left, top, right, bottom]: [f32; 4]) -> [f32; 4] {
    [left, top, right - 1.0, bottom - 1.0]
}

/// Persisted scenario selection modes. Both tile modes use an anchor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u32)]
pub enum AreaMode {
    #[default]
    Rectangle,
    ContinentTile,
    TownTile,
}

impl AreaMode {
    pub const ALL: [Self; 3] = [Self::Rectangle, Self::ContinentTile, Self::TownTile];
    pub(crate) fn from_index(index: u32) -> Self {
        Self::ALL.get(index as usize).copied().unwrap_or_default()
    }
}

/// Area selected in the trigger editor, shared with the presentation and fixture readers.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TriggerArea {
    pub rectangle: [f32; 4],
    pub point: [f32; 2],
    pub mode: AreaMode,
    pub no_selection_visible: bool,
    pub has_rectangle: bool,
    pub has_point: bool,
    pub(crate) drag: Option<AreaDrag>,
}

impl TriggerArea {
    fn point_rect(self) -> [f32; 4] {
        let [x, y] = self.point;
        [x, y, x, y]
    }

    /// The active geometry's center, using the original rectangle half-extent calculation.
    pub(crate) fn center(self) -> Option<[f32; 2]> {
        if self.mode == AreaMode::Rectangle {
            let [left, top, right, bottom] = self.rectangle;
            self.has_rectangle.then_some([(right - left) * 0.5 + left, (bottom - top) * 0.5 + top])
        } else {
            self.has_point.then_some(self.point)
        }
    }

    /// The original editor gate's mode, rectangle, anchor and painting bits.
    pub(crate) fn flags(self) -> u32 {
        (self.mode == AreaMode::Rectangle) as u32
            | (self.has_rectangle as u32) << 1
            | (self.has_point as u32) << 2
            | (self.drag.is_some() as u32) << 3
    }
}

/// A live preview is independent of the last rectangle committed to the scenario.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct AreaDrag {
    start: [i32; 2],
    end: [i32; 2],
}

impl AreaDrag {
    fn bounds(self) -> [f32; 4] {
        let [x, y] = self.start;
        let [u, v] = self.end;
        let (l, t, r, b) = crate::editor::editor_actions::area_rectangle(x, y, u, v);
        [l, t, r, b].map(|n| n as f32)
    }
}

#[derive(Debug, Default)]
pub struct AreaScreen {
    model: SharedEditorModel,
}

impl AreaScreen {
    pub(crate) fn state(&self) -> TriggerArea {
        self.model.edit().trigger_area
    }

    pub(crate) fn new(model: SharedEditorModel) -> AreaScreen {
        model.edit().trigger_area = TriggerArea::default();
        AreaScreen { model }
    }

    /// Publish the result and clear capture before going back to the host, which may re-enter the screen.
    fn end_paint<H: AreaHost + ?Sized>(&self, h: &mut H, commit: bool) {
        {
            let mut model = self.model.edit();
            let Some(drag) = model.trigger_area.drag.take() else { return };
            if commit {
                model.trigger_area.rectangle = drag.bounds();
                model.trigger_area.has_rectangle = true;
            }
        }
        h.end_paint();
    }

    fn show_area(&self, has: Option<[f32; 4]>, labels: bool) {
        let mut model = self.model.edit();
        model.brush.shown = has.is_some();
        if let Some(r) = has {
            model.brush.rect = r;
        }
        if labels {
            model.trigger_area.no_selection_visible = has.is_none();
        }
    }

    /// What the trigger tab asks of the page with its selection `sel`.
    pub fn event<H: AreaHost + ?Sized>(&self, h: &mut H, event: PageEvent, sel: u32, sim_world: &mut ee_sim::World) {
        // the list starts with two built-in areas
        let place = sel.wrapping_add(2);
        if matches!(event, PageEvent::Deactivate | PageEvent::Load | PageEvent::Delete | PageEvent::New) {
            self.end_paint(h, false);
        }
        if let Some(edit) = event.list_edit(place) {
            h.edit_list(edit, sim_world);
        }
        match event {
            PageEvent::Delete => self.model.edit().brush.shown = false,
            PageEvent::Deactivate => self.model.edit().brush.shown = false,
            PageEvent::Activate => h.activate(sim_world),
            PageEvent::Store => self.store(h, place, sim_world),
            PageEvent::Load => self.load(h, place, sim_world),
            PageEvent::Hide => self.model.edit().trigger_area.no_selection_visible = false,
            PageEvent::Show => {
                let mut model = self.model.edit();
                let area = &mut model.trigger_area;
                area.no_selection_visible = !area.has_rectangle && !area.has_point;
            }
            PageEvent::Update => self.update(h, sim_world),
            PageEvent::MouseMove(point) => self.mouse_move(h, point, sim_world),
            _ => {}
        }
    }

    /// `Store` (0x57d272): the area's name, text and select mode, then its rectangle and anchor if the screen
    /// has them.
    fn store<H: AreaHost + ?Sized>(&self, h: &mut H, place: u32, sim_world: &mut ee_sim::World) {
        let Some(area) = h.area_at(place, sim_world) else { return };
        let state = self.state();
        h.store(area, state.mode, sim_world);
        if state.has_rectangle {
            h.set_rectangle(area, state.rectangle, sim_world);
        }
        if state.has_point {
            h.set_anchor(area, state.point.map(|n| n as i32), sim_world);
        }
    }

    /// `Load` (0x57d41b): the area's texts and mode, its rectangle or anchor highlighted (or the label shown).
    fn load<H: AreaHost + ?Sized>(&self, h: &mut H, place: u32, sim_world: &mut ee_sim::World) {
        let Some(area) = h.area_at(place, sim_world) else { return };
        let stored = h.load(area, sim_world);
        let state = {
            let mut model = self.model.edit();
            let state = &mut model.trigger_area;
            state.mode = stored.mode;
            state.rectangle = stored.rectangle;
            state.point = stored.anchor.map(|n| n as f32);
            state.has_rectangle = stored.has_rectangle;
            state.has_point = stored.has_anchor;
            *state
        };
        let has =
            state.has_rectangle.then_some(state.rectangle).or_else(|| state.has_point.then(|| state.point_rect()));
        self.show_area(has, true);
        // Selecting the loaded mode used to fire the combo's selection callback after loading the geometry.
        // Keep the initial brush rectangle but highlight only a shape belonging to the active mode.
        self.set_area_mode(h, state.mode);
    }

    /// `SetAreaMode` (0x57d5c5): rectangle or point mode; the area drawn in that mode highlighted, the label or
    /// the button shown unless the editor's UI is hidden.
    pub fn set_area_mode<H: AreaHost + ?Sized>(&self, h: &mut H, mode: AreaMode) {
        if mode != AreaMode::Rectangle {
            self.end_paint(h, false);
        }
        self.model.edit().trigger_area.mode = mode;
        let state = self.state();
        let has = if mode == AreaMode::Rectangle {
            state.has_rectangle.then_some(state.rectangle)
        } else {
            state.has_point.then(|| state.point_rect())
        };
        let labels = !self.model.edit().ui_hidden;
        self.show_area(has, labels);
    }

    fn corner(&self, corner: [i32; 2]) {
        let mut model = self.model.edit();
        if let Some(drag) = &mut model.trigger_area.drag {
            if drag.end != corner {
                drag.end = corner;
                model.brush.rect = drag.bounds();
            }
        }
    }

    /// The tile under the point, else the ground.
    fn corner_at<H: AreaHost + ?Sized>(&self, h: &mut H, point: [f32; 2], sim_world: &ee_sim::World) {
        self.corner(h.pick(point, sim_world).unwrap_or_else(|| h.ground(point, sim_world)));
    }

    /// `Update` (0x57d0eb): the painted rectangle's corner dragged to the tile under the mouse (or the ground point).
    pub fn update<H: AreaHost + ?Sized>(&self, h: &mut H, sim_world: &ee_sim::World) {
        let area = self.state();
        if area.mode != AreaMode::Rectangle || area.drag.is_none() {
            return;
        }
        let mouse = h.mouse();
        if h.in_view(mouse) {
            self.corner_at(h, mouse, sim_world);
        }
    }

    /// `MouseMove` (0x57d6a9) at `point`: in rectangle mode the left button paints the rectangle (begun on a
    /// tile, its corner dragged while held, ended on release); in point mode its release on a tile sets the anchor.
    pub fn mouse_move<H: AreaHost + ?Sized>(&self, h: &mut H, point: [f32; 2], sim_world: &ee_sim::World) {
        let state = self.state();
        let button = h.left_button();
        if !h.in_view(point) {
            if state.drag.is_some() && !button.held {
                self.end_paint(h, false);
                self.set_area_mode(h, AreaMode::Rectangle);
            }
            return;
        }
        if state.mode == AreaMode::Rectangle {
            if state.drag.is_some() {
                if button.held {
                    self.corner_at(h, point, sim_world);
                } else if button.just_released {
                    self.end_paint(h, true);
                } else if !button.just_pressed {
                    self.end_paint(h, false);
                    self.set_area_mode(h, AreaMode::Rectangle);
                }
                return;
            }
            if !button.just_pressed {
                return;
            }
            let Some(tile) = h.pick(point, sim_world) else { return };
            let drag = AreaDrag { start: tile, end: tile };
            self.model.edit().trigger_area.drag = Some(drag);
            let labels = !self.model.edit().ui_hidden;
            self.show_area(Some(drag.bounds()), labels);
            h.begin_paint();
        } else {
            if !button.just_released {
                return;
            }
            let Some(tile) = h.pick(point, sim_world) else { return };
            let (rect, labels) = {
                let mut model = self.model.edit();
                model.trigger_area.has_point = true;
                model.trigger_area.point = tile.map(|n| n as f32);
                (model.trigger_area.point_rect(), !model.ui_hidden)
            };
            self.show_area(Some(rect), labels);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, PartialEq)]
    enum Did {
        NotThere(u32),
        Load(ScenarioElementId),
        Store(ScenarioElementId, AreaMode),
        Rectangle(ScenarioElementId, [f32; 4]),
        Anchor(ScenarioElementId, [i32; 2]),
        List(ListEdit),
        BeginPaint,
        EndPaint,
    }

    /// The area at a place of the test's list.
    fn area(place: u32) -> ScenarioElementId {
        ScenarioElementId::from_parts(place, 1)
    }

    const RELEASED: LeftButton = LeftButton { held: false, just_pressed: false, just_released: false };
    const PRESS: LeftButton = LeftButton { just_pressed: true, ..RELEASED };
    const HOLD: LeftButton = LeftButton { held: true, ..RELEASED };
    const RELEASE: LeftButton = LeftButton { just_released: true, ..RELEASED };

    /// A host with one loaded area and controllable tile picking.
    #[derive(Default)]
    struct Rec {
        did: Vec<Did>,
        outside: bool,
        missing: bool,
        select_mode: AreaMode,
        button: LeftButton,
        picked: bool,
    }

    impl AreaHost for Rec {
        fn activate(&mut self, _: &mut ee_sim::World) {}
        fn edit_list(&mut self, edit: ListEdit, _: &mut ee_sim::World) {
            self.did.push(Did::List(edit));
        }
        fn area_at(&mut self, place: u32, _: &ee_sim::World) -> Option<ScenarioElementId> {
            if self.missing {
                self.did.push(Did::NotThere(place));
            }
            (!self.missing).then(|| area(place))
        }
        fn load(&mut self, area: ScenarioElementId, _: &mut ee_sim::World) -> StoredArea {
            self.did.push(Did::Load(area));
            StoredArea {
                rectangle: [10.0, 12.0, 20.0, 30.0],
                anchor: [5, 6],
                has_rectangle: false,
                has_anchor: true,
                mode: self.select_mode,
            }
        }
        fn store(&mut self, area: ScenarioElementId, mode: AreaMode, _: &mut ee_sim::World) {
            self.did.push(Did::Store(area, mode));
        }
        fn set_rectangle(&mut self, area: ScenarioElementId, rectangle: [f32; 4], _: &mut ee_sim::World) {
            self.did.push(Did::Rectangle(area, rectangle));
        }
        fn set_anchor(&mut self, area: ScenarioElementId, anchor: [i32; 2], _: &mut ee_sim::World) {
            self.did.push(Did::Anchor(area, anchor));
        }
        fn mouse(&self) -> [f32; 2] {
            [0.0; 2]
        }
        fn left_button(&self) -> LeftButton {
            self.button
        }
        fn in_view(&self, _: [f32; 2]) -> bool {
            !self.outside
        }
        fn pick(&self, _: [f32; 2], _: &ee_sim::World) -> Option<[i32; 2]> {
            self.picked.then_some([7, 9])
        }
        fn ground(&self, _: [f32; 2], _: &ee_sim::World) -> [i32; 2] {
            [70, 90]
        }
        fn begin_paint(&mut self) {
            self.did.push(Did::BeginPaint);
        }
        fn end_paint(&mut self) {
            self.did.push(Did::EndPaint);
        }
    }

    fn screen() -> (Rec, AreaScreen) {
        (Rec::default(), AreaScreen::new(SharedEditorModel::default()))
    }

    #[test]
    fn model_center_defaults_to_none_and_follows_the_active_geometry() {
        let mut area = TriggerArea { mode: AreaMode::ContinentTile, ..TriggerArea::default() };
        assert_eq!(area.center(), None);
        area.point = [9.0, 12.0];
        area.has_point = true;
        area.rectangle = [-2.0, 8.0, 5.0, 11.0];
        area.has_rectangle = true;
        assert_eq!(area.center(), Some([9.0, 12.0]));
        area.mode = AreaMode::Rectangle;
        assert_eq!(area.center(), Some([1.5, 9.5]));
        assert_eq!(area.flags(), 7);
    }

    #[test]
    fn new_is_in_rectangle_mode_with_nothing_drawn() {
        let (_, s) = screen();
        assert_eq!(s.state().flags(), 1);
        assert_eq!(s.state().center(), None);
    }

    #[test]
    fn load_of_an_anchor_shows_the_button_and_highlights_the_point() {
        let sim_world = &mut ee_sim::World::new();
        let (mut h, s) = screen();
        s.event(&mut h, PageEvent::Load, 1, sim_world);
        // the area's index is the selection + 2
        assert_eq!(h.did, [Did::Load(area(3))]);
        assert_eq!(s.state().flags(), 1 | 4);
        assert_eq!(s.model.edit().brush.rect, [5., 6., 5., 6.]);
        assert!(!s.model.edit().brush.shown);
        assert!(s.state().no_selection_visible);
        // rectangle mode with no rectangle: no centre; point mode: the anchor
        assert_eq!(s.state().center(), None);
        s.set_area_mode(&mut h, AreaMode::ContinentTile);
        assert_eq!(s.state().center(), Some([5.0, 6.0]));
    }

    #[test]
    fn point_mode_round_trips_without_reading_a_combo() {
        let sim_world = &mut ee_sim::World::new();
        let (mut h, s) = screen();
        s.set_area_mode(&mut h, AreaMode::TownTile);
        h.did.clear();
        s.event(&mut h, PageEvent::Store, 0, sim_world);
        assert_eq!(h.did, [Did::Store(area(2), AreaMode::TownTile)]);
        s.set_area_mode(&mut h, AreaMode::Rectangle);
        h.select_mode = AreaMode::TownTile;
        s.event(&mut h, PageEvent::Load, 0, sim_world);
        assert_eq!(s.state().center(), Some([5.0, 6.0]));
    }

    #[test]
    fn a_missing_area_leaves_the_screen_as_it_was() {
        let sim_world = &mut ee_sim::World::new();
        let (mut h, s) = screen();
        h.missing = true;
        let before = s.state();
        s.event(&mut h, PageEvent::Load, 0, sim_world);
        assert_eq!(s.state(), before);
        s.event(&mut h, PageEvent::MoveUp, 3, sim_world);
        assert_eq!(h.did, [Did::NotThere(2), Did::List(ListEdit::MoveUp(5))]);
    }

    #[test]
    fn edge_scrolling_starts_a_pixel_inside_the_bounds() {
        assert_eq!(scroll_edges([10.0, 20.0, 1034.0, 467.0]), [10.0, 20.0, 1033.0, 466.0]);
        assert_eq!(scroll_edges([0.0, 0.0, 1024.0, 768.0]), [0.0, 0.0, 1023.0, 767.0]);
    }

    #[test]
    fn set_mode_with_the_ui_hidden_leaves_the_label_and_button() {
        let sim_world = &mut ee_sim::World::new();
        let (mut h, s) = screen();
        s.model.edit().ui_hidden = true;
        s.set_area_mode(&mut h, AreaMode::TownTile);
        assert!(!s.state().no_selection_visible);
        assert!(!s.model.edit().brush.shown);
    }

    #[test]
    fn painting_a_rectangle_begins_drags_and_ends() {
        let sim_world = &mut ee_sim::World::new();
        let (mut h, s) = screen();
        h.picked = true;
        h.button = PRESS;
        s.mouse_move(&mut h, [100.0, 100.0], sim_world);
        assert_eq!(s.model.edit().brush.rect, [7., 9., 7., 9.]);
        assert_eq!(s.state().flags(), 1 | 8);
        h.button = HOLD;
        h.picked = false;
        s.mouse_move(&mut h, [120.0, 110.0], sim_world);
        assert_eq!(s.model.edit().brush.rect, [7., 9., 70., 90.]);
        assert!(!s.state().has_rectangle);
        h.button = RELEASE;
        s.mouse_move(&mut h, [120.0, 110.0], sim_world);
        assert_eq!(s.state().flags(), 1 | 2);
        assert_eq!(s.state().rectangle, [7., 9., 70., 90.]);
        assert_eq!(s.state().center(), Some([38.5, 49.5]));
        // store: the rectangle set on the selected area, no anchor
        h.did.clear();
        s.event(&mut h, PageEvent::Store, 0, sim_world);
        assert_eq!(h.did, [Did::Store(area(2), AreaMode::Rectangle), Did::Rectangle(area(2), [7., 9., 70., 90.])]);
    }

    #[test]
    fn changing_page_or_mode_ends_a_drag_once_without_storing_the_preview() {
        let sim_world = &mut ee_sim::World::new();
        let events = [PageEvent::Deactivate, PageEvent::Load, PageEvent::Delete, PageEvent::New];
        for change in events.map(Some).into_iter().chain([None]) {
            let (mut h, s) = screen();
            h.picked = true;
            h.button = PRESS;
            s.mouse_move(&mut h, [100., 100.], sim_world);
            assert!(s.state().drag.is_some());
            match change {
                Some(event) => s.event(&mut h, event, 0, sim_world),
                None => s.set_area_mode(&mut h, AreaMode::ContinentTile),
            }
            assert!(s.state().drag.is_none());
            assert!(!s.state().has_rectangle);
            s.event(&mut h, PageEvent::Deactivate, 0, sim_world);
            assert_eq!(h.did.iter().filter(|did| **did == Did::EndPaint).count(), 1);
        }
    }

    #[test]
    fn lost_button_restores_the_saved_rectangle() {
        let sim_world = &mut ee_sim::World::new();
        let (mut h, s) = screen();
        let saved = [10., 20., 40., 50.];
        {
            let mut model = s.model.edit();
            model.trigger_area.rectangle = saved;
            model.trigger_area.has_rectangle = true;
        }
        h.picked = true;
        h.button = PRESS;
        s.mouse_move(&mut h, [100., 100.], sim_world);
        h.button = RELEASED;
        s.mouse_move(&mut h, [125., 120.], sim_world);
        assert!(s.state().drag.is_none());
        assert_eq!(s.state().rectangle, saved);
        assert_eq!(s.model.edit().brush.rect, saved);
    }

    #[test]
    fn reverse_drag_previews_without_overwriting_the_saved_area_and_cancels_outside() {
        let sim_world = &mut ee_sim::World::new();
        let (mut h, s) = screen();
        h.picked = true;
        h.button = PRESS;
        s.mouse_move(&mut h, [100., 100.], sim_world);
        s.corner([1, 2]);
        assert_eq!(s.model.edit().brush.rect, [1., 2., 7., 9.]);
        assert!(!s.state().has_rectangle);
        h.outside = true;
        h.button = RELEASE;
        s.mouse_move(&mut h, [-1., 5.], sim_world);
        assert!(s.state().drag.is_none());
        assert!(!s.model.edit().brush.shown);
        assert!(!s.state().has_rectangle);
    }

    #[test]
    fn a_drag_follows_the_mouse_between_its_moves() {
        let sim_world = &mut ee_sim::World::new();
        let (mut h, s) = screen();
        h.picked = true;
        h.button = PRESS;
        s.mouse_move(&mut h, [1.0, 1.0], sim_world);
        assert_eq!(h.did, [Did::BeginPaint]);
        h.picked = false;
        s.event(&mut h, PageEvent::Update, 0, sim_world);
        assert_eq!(s.model.edit().brush.rect, [7., 9., 70., 90.]);
        h.outside = true;
        h.picked = true;
        s.event(&mut h, PageEvent::Update, 0, sim_world);
        assert_eq!(s.model.edit().brush.rect, [7., 9., 70., 90.]);
    }

    #[test]
    fn point_mode_sets_the_anchor_on_release_over_a_tile() {
        let sim_world = &mut ee_sim::World::new();
        let (mut h, s) = screen();
        s.set_area_mode(&mut h, AreaMode::TownTile);
        h.button = RELEASE;
        s.mouse_move(&mut h, [1.0, 1.0], sim_world);
        assert_eq!(s.state().flags(), 0);
        h.picked = true;
        s.mouse_move(&mut h, [1.0, 1.0], sim_world);
        assert_eq!(s.state().flags(), 4);
        assert_eq!(s.state().point, [7.0, 9.0]);
    }
}
