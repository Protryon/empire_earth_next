//! Local view state saved beside a simulation checkpoint. The simulation owns
//! entities. Restore camera settings and saved IDs only after the first frame.
use crate::game::Game;
use ee_base::math::camera::ZoomMode;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
struct View {
    focus: [f32; 2],
    angle: f32,
    zoom: f32,
    #[serde(default)]
    zoom_style: u32,
    selected: Vec<u32>,
    groups: [Vec<u32>; 10],
    follow: Option<u32>,
    health: bool,
}

impl Game {
    pub fn save_view(&self) -> String {
        let [x, y, _] = self.camera.focus;
        serde_json::to_string(&View {
            focus: [x, y],
            angle: self.camera.angle,
            zoom: self.camera.zoom,
            zoom_style: self.camera.mode() as u32,
            selected: self.selected.clone(),
            groups: self.groups.clone(),
            follow: self.follow,
            health: self.show_health,
        })
        .expect("serializable camera and selection")
    }

    pub fn restore_view(&mut self, saved: &str) -> bool {
        if saved.len() > 65536 || self.terrain.side == 0 {
            return false;
        }
        let Ok(view) = serde_json::from_str::<View>(saved) else { return false };
        let side = self.terrain.side as f32;
        if !view.focus.iter().all(|x| (0.0..=side).contains(x))
            || !(44. / 3.0..=210.0).contains(&view.zoom)
            || view.zoom_style > ZoomMode::Isometric as u32
            || !view.angle.is_finite()
        {
            return false;
        }
        let filter = |ids: Vec<u32>, local: bool| {
            let mut chosen = Vec::new();
            for id in ids.into_iter().take(200) {
                if !chosen.contains(&id) && (if local { self.controlled(id) } else { self.get(id).is_some() }) {
                    chosen.push(id);
                }
            }
            chosen
        };
        let many = view.selected.len() > 1;
        let selected = filter(view.selected, many);
        self.groups = view.groups.map(|group| filter(group, true));
        self.selected = selected;
        self.follow = view.follow.filter(|id| self.selected.contains(id));
        self.show_health = view.health;
        self.camera.turn(view.angle - self.camera.angle);
        self.camera.set_mode(ZoomMode::from_number(view.zoom_style));
        self.camera.set_zoom(view.zoom);
        self.camera.jump(&self.terrain, view.focus);
        self.dirty = true;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ee_match_api::Actor;

    fn fixture() -> Game {
        let mut game = Game::new(Default::default());
        game.terrain.side = 6;
        game.terrain.height = vec![0.5; 36];
        game.terrain.ground = vec![0; 36];
        game.frame.local = 1;
        game.frame.actors = vec![
            Actor { id: 77, owner: 1, commandable: true, hp: [65, 65], ..Default::default() },
            Actor { id: 101, owner: 2, commandable: true, hp: [65, 65], ..Default::default() },
        ];
        game
    }

    #[test]
    fn a_flare_is_local_without_an_ally_and_never_uses_the_unit_selection() {
        let mut game = fixture();
        game.frame.players = vec![ee_match_api::Seat { id: 2, human: true, enemy: true, ..Default::default() }];
        game.action("flare", 0, Default::default());
        game.send_flare([3.2, 1.6]);
        assert_eq!(game.flare(), Some([3., 1.]));
        assert!(game.orders.is_empty() && game.intent.is_empty());
        game.frame.ms = 20000;
        assert_eq!(game.flare(), None);
        game.frame.players[0].enemy = false;
        game.frame.players[0].ally = true;
        game.send_flare([f32::NAN, 3.]);
        assert!(game.orders.is_empty());
        game.send_flare([1.25, 3.75]);
        assert_eq!(game.orders.len(), 1);
        let order = &game.orders[0];
        assert!(order.units.is_empty());
        assert_eq!((&*order.kind, order.at), ("flare", [1., 3.]));
    }

    #[test]
    fn death_drops_the_lead_and_follow_target_while_the_corpse_still_draws() {
        let mut game = fixture();
        game.selected = vec![77];
        game.groups[3] = vec![77];
        game.follow = Some(77);
        let mut frame = game.frame.clone();
        frame.visibility = "2".repeat(36);
        frame.actors[0].hp[0] = 0;
        game.receive(ee_match_api::Response { frame, ..Default::default() }, &[]).unwrap();
        assert_eq!(game.frame.actors.len(), 2);
        assert!(game.selected.is_empty());
        assert!(game.groups[3].is_empty());
        assert_eq!(game.follow, None);
        game.frame.actors[0].amount = 10;
        assert!(game.get(77).is_some());
    }

    #[test]
    fn view_round_trip_only_retains_valid_group_members() {
        let mut start = fixture();
        start.groups[1] = vec![77, 77, 80, 101];
        start.selected = vec![77, 80];
        start.follow = Some(77);
        start.camera.jump(&start.terrain, [2., 4.]);
        start.camera.turn(0.7);
        start.camera.set_mode(ZoomMode::Epic);
        start.camera.set_zoom(119.);
        start.show_health = true;
        let mut game = fixture();
        assert!(game.restore_view(&start.save_view()));
        assert_eq!(game.groups[1], [77]);
        assert_eq!(game.selected, [77]);
        assert_eq!(game.follow, Some(77));
        assert_eq!(game.camera.focus, [2., 4., 0.5]);
        assert_eq!(game.camera.angle, start.camera.angle);
        assert_eq!(game.camera.zoom, 119.);
        assert_eq!(game.camera.mode(), ZoomMode::Epic);
        assert!(game.show_health);
        assert!(game.orders.is_empty());
    }

    #[test]
    fn malformed_view_does_not_break_a_valid_game() {
        let mut game = fixture();
        let original = game.save_view();
        let mut broken = fixture();
        broken.camera.zoom = 0.;
        assert!(!game.restore_view(&broken.save_view()));
        assert!(!game.restore_view("{}"));
        assert_eq!(game.save_view(), original);
    }
}
