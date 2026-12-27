//! Building footprints and model poses supplied by the simulation's
//! placement pass. Cursor movement never enters a player's command log.
use crate::game::Game;
use ee_match_api::Actor;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cursor {
    pub tile: [i32; 2],
    pub start: Option<[f32; 2]>,
    pub tech: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Piece {
    pub model: Actor,
    pub allowed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Edge {
    pub blocked: bool,
    pub from: [f32; 3],
    pub to: [f32; 3],
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Gate {
    pub wall: u32,
    pub tile: [i32; 2],
    pub direction: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Preview {
    pub cursor: Cursor,
    pub gates: Vec<Gate>,
    pub pieces: Vec<Piece>,
    pub edges: Vec<Edge>,
}

impl Game {
    pub fn placement_cursor(&self) -> Option<Cursor> {
        if !matches!(self.intent.as_str(), "place" | "wall" | "gate") || self.terrain.side == 0 {
            return None;
        }
        let wall = self
            .hover
            .and_then(|id| self.get(id))
            .filter(|a| self.intent == "gate" && self.assets.object(a).family == "walls");
        let at = wall.map_or_else(|| self.camera.pick(&self.terrain, self.cursor), |a| [a.pos[0], a.pos[1]]);
        let tile = at.map(|v| v.floor() as i32);
        crate::camera::index(&self.terrain, tile[0], tile[1])?;
        Some(Cursor { tile, start: self.wall_start, tech: self.tech })
    }

    // The list covers all eligible walls. A click can use it even when a new
    // ghost pose at the current pointer is still on its way from the worker.
    pub(crate) fn gate_sites(&self) -> &[Gate] {
        self.placement
            .as_ref()
            .filter(|p| self.intent == "gate" && self.tech == p.cursor.tech)
            .map_or(&[], |p| p.gates.as_slice())
    }

    /// A late reply must never put an old preview under a new command.
    pub fn preview(&self) -> Option<&Preview> {
        let shown = self.placement.as_ref()?;
        (self.placement_cursor() == Some(shown.cursor)).then_some(shown)
    }

    pub fn show_preview(&mut self, placement: Option<Preview>) {
        self.dirty |= placement.is_some() || self.placement.is_some();
        self.placement = placement;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pending_gate() -> Game {
        let mut game = Game::new(Default::default());
        game.terrain.side = 8;
        game.terrain.height = vec![0.; 64];
        game.terrain.ground = vec![0; 64];
        game.frame.local = 1;
        game.frame.actors.push(Actor {
            id: 77,
            owner: 1,
            commandable: true,
            built: true,
            hp: [100, 100],
            ..Default::default()
        });
        game.selected.push(77);
        game.camera.size = [800., 600.];
        game.camera.focus = [3.5, 3.5, 0.];
        game.intent = "gate".into();
        game.tech = 6054;
        game.show_preview(Some(Preview {
            cursor: Cursor { tile: [2, 3], start: None, tech: game.tech },
            gates: vec![Gate { wall: 77, tile: [3, 3], direction: 4 }],
            edges: vec![],
            pieces: vec![],
        }));
        game
    }

    #[test]
    fn click_uses_the_wall_under_the_pointer_even_if_the_pose_is_late() {
        let mut game = pending_gate();
        game.point([400., 300.]);
        assert!(game.preview().is_none());
        game.press([400., 300.], false, Default::default());
        assert_eq!(game.orders.len(), 1);
        assert_eq!(game.orders[0].value, 4);
        assert_eq!(game.orders[0].at, [3.5, 3.5]);
        assert!(game.gate_sites().is_empty());
    }

    #[test]
    fn a_different_gate_or_an_ineligible_wall_does_not_use_old_highlights() {
        let mut game = pending_gate();
        game.tech += 1;
        game.press([400., 300.], false, Default::default());
        assert!(game.orders.is_empty());
        let mut game = pending_gate();
        game.camera.focus = [2.5, 3.5, 0.];
        game.point([400., 300.]);
        assert!(game.preview().is_some());
        game.press([400., 300.], false, Default::default());
        assert!(game.orders.is_empty());
    }
}
