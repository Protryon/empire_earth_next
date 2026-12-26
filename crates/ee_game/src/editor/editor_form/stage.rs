//! What opening and closing the editor changes in the game's view: the camera flags, the render list, the mouse, the
//! sounds and the mini map ([`EditorStage`]), in the original's order.

use crate::editor::editor_groups::TabKey;
use crate::gamecpp::game_actions_cpp_host::GameAction;
use ee_sim::world::camera_targets::CameraTargets;

pub(crate) trait EditorStage {
    fn fade_in(&mut self);
    /// The Players page refreshed .
    fn refresh_players(&mut self, players: TabKey, sim_world: &mut ee_sim::World);
    /// The music paused, the ambient sounds stopped and paused.
    fn pause_sounds(&mut self);
    /// The edge scroll's edges the window less a pixel.
    fn scroll_at_window_edges(&mut self, scroll: &mut GameAction);
    /// The game's flag of an editor view (the camera counts its own frames).
    fn set_editor_view(&mut self, camera: &CameraTargets, on: bool);
    /// The view rectangle (left, top, right, bottom).
    fn view(&mut self) -> [f32; 4];
    fn set_game_view(&mut self, rectangle: [f32; 4]);
    /// The frame's passes over the view redone and the camera following nothing.
    fn restart_view(&mut self, camera: &CameraTargets);
    /// The mini map laid out again.
    fn refresh_minimap(&mut self, sim_world: &mut ee_sim::World);
    /// The camera in the player's preferred mode.
    fn restore_camera(&mut self, sim_world: &mut ee_sim::World);
    /// The game's render list set to its base object.
    fn base_render_list(&mut self);
    /// The mouse bounded by the window.
    fn free_mouse(&mut self);
}

/// The editor's part of the screen on a `width` wide window.
fn editor_view(width: f32) -> [f32; 4] {
    [0.0, 0.0, width, 606.0]
}

/// Open the editor viewport and return the view to restore on exit.
pub(crate) fn open_world<S: EditorStage>(
    stage: &mut S,
    camera: &CameraTargets,
    players: TabKey,
    scroll: Option<&mut GameAction>,
    sim_world: &mut ee_sim::World,
) -> [f32; 4] {
    stage.fade_in();
    stage.refresh_players(players, sim_world);
    stage.pause_sounds();
    if let Some(scroll) = scroll {
        stage.scroll_at_window_edges(scroll);
    }
    camera.set_free(true);
    stage.set_editor_view(camera, true);
    let saved = stage.view();
    stage.set_game_view(editor_view(super::editor_width()));
    stage.restart_view(camera);
    stage.refresh_minimap(sim_world);
    saved
}

/// `EEUIFScenarioEditor::Close`: the game camera mode, the full background unloaded, the game's render list, the
/// window's mouse bounds.
pub(crate) fn close<S: EditorStage>(stage: &mut S, camera: &CameraTargets, sim_world: &mut ee_sim::World) {
    camera.set_free(false);
    stage.restore_camera(sim_world);
    stage.base_render_list();
    stage.free_mouse();
    stage.set_editor_view(camera, false);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::game_actions::ActionKind;

    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Step {
        FadeIn,
        Players(TabKey),
        Sounds,
        Edges(u32),
        EditorView(bool),
        View,
        GameView([f32; 4]),
        Restart,
        MiniMap,
        Camera,
        RenderList,
        Mouse,
    }

    /// Each step with the camera's free flag at the time.
    struct Rec<'a>(&'a CameraTargets, Vec<(Step, bool)>);

    impl Rec<'_> {
        fn step(&mut self, step: Step) {
            self.1.push((step, self.0.free()));
        }
    }

    impl EditorStage for Rec<'_> {
        fn fade_in(&mut self) {
            self.step(Step::FadeIn);
        }
        fn refresh_players(&mut self, players: TabKey, _: &mut ee_sim::World) {
            self.step(Step::Players(players));
        }
        fn pause_sounds(&mut self) {
            self.step(Step::Sounds);
        }
        fn scroll_at_window_edges(&mut self, scroll: &mut GameAction) {
            self.step(Step::Edges(scroll.elapsed));
        }
        fn set_editor_view(&mut self, _: &CameraTargets, on: bool) {
            self.step(Step::EditorView(on));
        }
        fn view(&mut self) -> [f32; 4] {
            self.step(Step::View);
            [0.0, 25.0, 1023.0, 783.0]
        }
        fn set_game_view(&mut self, rectangle: [f32; 4]) {
            self.step(Step::GameView(rectangle));
        }
        fn restart_view(&mut self, camera: &CameraTargets) {
            assert!(camera.following(), "following until the view restarts");
            camera.set_following(false);
            self.step(Step::Restart);
        }
        fn refresh_minimap(&mut self, _: &mut ee_sim::World) {
            self.step(Step::MiniMap);
        }
        fn restore_camera(&mut self, _: &mut ee_sim::World) {
            self.step(Step::Camera);
        }
        fn base_render_list(&mut self) {
            self.step(Step::RenderList);
        }
        fn free_mouse(&mut self) {
            self.step(Step::Mouse);
        }
    }

    #[test]
    fn opening_uses_the_editor_camera_during_view_changes() {
        let camera = CameraTargets::default();
        camera.set_following(true);
        let form = crate::ui_runtime::world_form::FormKey::from_word(0x305).unwrap();
        let players = TabKey { form, page: crate::editor::editor_groups::EditorPage::Players };
        let mut scroll = GameAction::new(ActionKind::Scroll);
        scroll.elapsed = 0x44;
        let mut stage = Rec(&camera, Vec::new());
        let saved = open_world(&mut stage, &camera, players, Some(&mut scroll), &mut ee_sim::World::new());
        assert_eq!(saved, [0.0, 25.0, 1023.0, 783.0]);
        assert_eq!(
            stage.1,
            [
                (Step::FadeIn, false),
                (Step::Players(players), false),
                (Step::Sounds, false),
                (Step::Edges(0x44), false),
                (Step::EditorView(true), true),
                (Step::View, true),
                (Step::GameView([0.0, 0.0, 1024.0, 606.0]), true),
                (Step::Restart, true),
                (Step::MiniMap, true),
            ]
        );
        assert!(!camera.following());
    }

    #[test]
    fn close_restores_the_game_in_order() {
        let camera = CameraTargets::default();
        camera.set_free(true);
        let mut stage = Rec(&camera, Vec::new());
        close(&mut stage, &camera, &mut ee_sim::World::new());
        assert_eq!(
            stage.1,
            [(Step::Camera, false), (Step::RenderList, false), (Step::Mouse, false), (Step::EditorView(false), false),]
        );
    }
}
