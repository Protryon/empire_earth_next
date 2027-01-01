//! Selection and player orders. The simulation revalidates every order at admission.
use crate::assets::{self, Assets, Mesh};
use crate::camera::{self, Camera, Point};
use ee_match_api::{Actor, Choice, Frame, Order, Request, Response, Terrain};
use std::collections::HashMap;

#[derive(Clone, Copy, Default)]
pub struct Modifiers {
    pub shift: bool,
    pub ctrl: bool,
}

pub struct Ping {
    pub at: Point,
    pub remaining: f32,
    pub attack: bool,
}

/// Values resolved by the same graphics controls for both hosts.
pub struct Graphics {
    pub sampling: ee_base::texture::TerrainSampler,
    pub shadows: bool,
    pub unit_lighting: bool,
    pub selection: [ee_hud::unit_marks::SelectionModel; 3],
}

impl Graphics {
    pub fn new(filtering: u32, trilinear: bool, shadows: bool, unit_lighting: bool, model_detail: i32) -> Self {
        use ee_hud::unit_marks::{selection_model, ModelDetail};
        let detail = ModelDetail::from_setting(model_detail);
        Self {
            sampling: ee_base::texture::TerrainSampler::for_settings(trilinear, filtering),
            shadows,
            unit_lighting,
            selection: std::array::from_fn(|i| selection_model(detail, i)),
        }
    }
}

pub struct Game {
    pub graphics: Graphics,
    pub assets: std::rc::Rc<Assets>,
    pub meshes: HashMap<String, Mesh>,
    pub terrain: Terrain,
    pub frame: Frame,
    pub camera: Camera,
    pub camera_input: crate::camera_input::Controls,
    pub selected: Vec<u32>,
    pub(crate) idle_walk: ee_hud::cycle::Walk,
    pub ghosts: HashMap<u32, Actor>,
    pub drag: Option<Point>,
    pub cursor: Point,
    pub hover: Option<u32>,
    pub intent: String,
    pub tech: u32,
    pub wall_start: Option<Point>,
    pub(crate) placement: Option<crate::placement::Preview>,
    pub ping: Option<Ping>,
    flare: Option<(Point, i32)>,
    pub notice: String,
    sound: String,
    pub show_health: bool,
    pub opacity: HashMap<u32, f32>,
    pub hidden_mode: u32,
    pub follow: Option<u32>,
    pub groups: [Vec<u32>; 10],
    pub orders: Vec<Order>,
    pub dirty: bool,
}

impl Game {
    pub fn new(assets: Assets) -> Self {
        Self {
            assets: std::rc::Rc::new(assets),
            graphics: Graphics::new(2, true, true, true, 2),
            meshes: HashMap::new(),
            terrain: Terrain::default(),
            frame: Frame::default(),
            camera: Camera::default(),
            camera_input: Default::default(),
            selected: vec![],
            idle_walk: Default::default(),
            ghosts: HashMap::new(),
            drag: None,
            cursor: [-1.; 2],
            hover: None,
            intent: String::new(),
            tech: 0,
            wall_start: None,
            placement: None,
            ping: None,
            flare: None,
            notice: String::new(),
            sound: String::new(),
            show_health: false,
            opacity: Default::default(),
            hidden_mode: 1,
            follow: None,
            groups: Default::default(),
            orders: vec![],
            dirty: true,
        }
    }

    pub fn take_sound(&mut self) -> Option<(String, assets::Sample)> {
        let key = std::mem::take(&mut self.sound);
        if key.is_empty() {
            return None;
        }
        let sample = self.assets.sounds.get(&key).copied().unwrap_or_default();
        Some((key, sample))
    }

    pub fn request(&mut self, ticks: u8) -> Request {
        Request {
            ticks,
            map: self.terrain.side == 0,
            draw: true,
            save: false,
            orders: std::mem::take(&mut self.orders),
            players: None,
            interface: None,
        }
    }

    pub fn receive(&mut self, reply: Response, bytes: &[u8]) -> Result<(), &'static str> {
        assets::unpack(reply.models, bytes, &mut self.meshes)?;
        let start = self.terrain.side == 0;
        if let Some(terrain) = reply.terrain {
            if terrain.surfaces.iter().any(|s| s.corners.iter().any(|&n| n > 3)) {
                return Err("Invalid terrain triangle");
            }
            self.terrain = terrain;
        }
        if reply.frame.visibility.len() != self.terrain.ground.len()
            || self.terrain.ground.len() != self.terrain.height.len()
            || self.terrain.ground.len() != self.terrain.side as usize * self.terrain.side as usize
        {
            return Err("Inconsistent terrain and fog");
        }
        let hidden = |a: &Actor| {
            camera::index(&self.terrain, a.pos[0] as i32, a.pos[1] as i32)
                .is_some_and(|i| reply.frame.visibility.as_bytes()[i] == b'1')
        };
        self.ghosts.retain(|_, a| hidden(a));
        for a in self.frame.selectable_on_map() {
            if a.owner != reply.frame.local
                && (self.assets.object(a).building || a.owner == 0 && a.resource >= 0)
                && hidden(a)
            {
                self.ghosts.insert(a.id, a.clone());
            }
        }
        if !start {
            for a in &reply.frame.actors {
                self.ghosts.remove(&a.id);
                if a.owner == reply.frame.local
                    && a.commandable
                    && a.built
                    && !self.frame.actors.iter().any(|old| old.id == a.id && old.built)
                {
                    self.sound.clone_from(&self.assets.object(a).create);
                }
            }
        }
        if let Some(last) = reply.frame.notices.last() {
            self.notice.clone_from(last)
        }
        self.selected.retain(|&id| reply.frame.selectable().any(|a| a.id == id));
        self.frame = reply.frame;
        if let Some(tile) = self.frame.flare {
            self.show_flare(tile.map(|v| v as f32));
        }
        for group in &mut self.groups {
            group.retain(|&id| {
                self.frame.selectable().any(|a| a.id == id && a.owner == self.frame.local && a.commandable)
            });
        }
        if let Some(id) = self.follow {
            if self.get(id).is_some() {
                self.center(id)
            } else {
                self.follow = None;
            }
        }
        if start {
            self.home();
            self.camera.set_zoom((self.camera.size[1] / 6.6).clamp(54., 115.));
        }
        self.hover = self.hit(self.cursor);
        self.dirty = true;
        Ok(())
    }

    pub fn get(&self, id: u32) -> Option<&Actor> {
        self.frame.selectable().find(|a| a.id == id)
    }

    pub fn active(&self) -> Option<&Actor> {
        self.get(*self.selected.first()?)
    }

    pub fn mine(&self) -> Option<&Actor> {
        self.active().filter(|a| a.owner == self.frame.local && a.commandable)
    }

    pub fn choice(&self, id: u32) -> Option<&Choice> {
        let active = self.mine()?;
        self.frame.choices.iter().find(|c| c.tech == id && c.producer == active.class)
    }

    pub(crate) fn center(&mut self, id: u32) {
        if let Some(a) = self.get(id) {
            let p = [a.pos[0], a.pos[1]];
            self.camera.jump(&self.terrain, p);
        }
        self.dirty = true;
    }

    pub fn home(&mut self) {
        self.follow = None;
        if let Some(a) = self
            .frame
            .selectable_on_map()
            .filter(|a| a.owner == self.frame.local)
            .max_by_key(|a| (self.assets.object(a).building, a.hp[1]))
        {
            let id = a.id;
            self.center(id);
        }
    }

    pub fn hit(&self, p: Point) -> Option<u32> {
        let mut hit = None;
        let mut best = f32::MAX;
        for a in self.frame.selectable_on_map() {
            let object = self.assets.object(a);
            if a.mesh.is_empty() && !a.commandable {
                continue;
            }
            let [x, y, _] = self.camera.project(a.pos);
            let height = self.meshes.get(&a.mesh).map_or(0.8, |m| m.height) * a.scale;
            let w = if object.building {
                object.tiles as f32 * 0.56
            } else if a.owner == 0 {
                0.34
            } else {
                0.18
            };
            let w = (self.camera.zoom * w).max(9.);
            let h = (height * self.camera.zoom * 0.57).max(w * 0.75).max(11.);
            let score = ((p[0] - x) / w).powi(2) + ((p[1] - y + h * 0.57) / h).powi(2);
            let priority = if object.mobile {
                0.
            } else if object.building {
                2.
            } else {
                3.
            };
            if score < 1.15 && score + priority < best {
                best = score + priority;
                hit = Some(a.id)
            }
        }
        hit
    }

    pub(crate) fn controlled(&self, id: u32) -> bool {
        self.get(id).is_some_and(|a| a.owner == self.frame.local && a.commandable)
    }

    /// Selection shortcuts and group recall add units. A Shift-click on the
    /// map, by contrast, toggles the individual unit under the cursor.
    pub fn pick_units(&mut self, ids: Vec<u32>, add: bool) {
        let mut picked = if add && self.mine().is_some() { self.selected.clone() } else { Vec::new() };
        for id in ids {
            if picked.len() == 200 {
                break;
            }
            if self.controlled(id) && !picked.contains(&id) {
                picked.push(id)
            }
        }
        self.select(picked, false);
    }

    fn select(&mut self, mut ids: Vec<u32>, extend: bool) {
        self.follow = None;
        if extend && !self.selected.is_empty() && self.mine().is_some() {
            let single = ids.len() == 1;
            for id in ids {
                if self.get(id).is_some_and(|a| a.owner == self.frame.local && a.commandable) {
                    if !self.selected.contains(&id) {
                        self.selected.push(id)
                    } else if single {
                        self.selected.retain(|&other| other != id)
                    }
                }
            }
        } else {
            ids.truncate(200);
            self.selected = ids;
        }
        self.selected.truncate(200);
        self.sound = self.mine().map(|a| self.assets.object(a).select.clone()).unwrap_or_default();
        self.dirty = true;
    }

    pub fn cancel(&mut self) {
        self.drag = None;
        self.intent.clear();
        self.tech = 0;
        self.wall_start = None;
        self.placement = None;
        self.dirty = true;
    }

    pub fn point(&mut self, p: Point) {
        self.cursor = p;
        let next = self.hit(p);
        self.dirty |= self.hover != next || self.drag.is_some() || !self.intent.is_empty();
        self.hover = next;
    }

    /// The minimap uses the same simulation clock as player events, so a
    /// pause also pauses the twenty-second alert.
    pub fn flare(&self) -> Option<Point> {
        self.flare.filter(|&(_, until)| self.frame.ms < until).map(|(point, _)| point)
    }

    fn show_flare(&mut self, tile: Point) {
        self.flare = Some((tile, self.frame.ms.saturating_add(20_000)));
        self.dirty = true;
    }

    pub fn send_flare(&mut self, at: Point) {
        self.cancel();
        if !self.frame.result.is_empty()
            || self.orders.len() >= 64
            || !at.iter().all(|v| v.is_finite() && *v >= 0.)
            || camera::index(&self.terrain, at[0] as i32, at[1] as i32).is_none()
        {
            return;
        }
        let tile = at.map(f32::trunc);
        self.show_flare(tile);
        self.ping = Some(Ping { at, remaining: 0.8, attack: false });
        // In a two-player match an enemy's lockstep client must never
        // receive a private map coordinate. The sender still sees it.
        if self.frame.players.iter().any(|p| p.human && p.id != self.frame.local && !p.ally) {
            return;
        }
        self.orders.push(Order { kind: "flare".to_owned(), at: tile, ..Default::default() });
    }

    pub fn press(&mut self, p: Point, right: bool, mods: Modifiers) {
        self.point(p);
        if self.intent == "flare" {
            self.send_flare(self.camera.pick(&self.terrain, p));
        } else if right {
            if !self.intent.is_empty() {
                self.cancel()
            } else {
                self.context(self.camera.pick(&self.terrain, p), self.hover, mods)
            }
        } else if !self.intent.is_empty() {
            let at = self.camera.pick(&self.terrain, p);
            let kind = self.intent.clone();
            if kind == "wall" && self.wall_start.is_none() {
                self.wall_start = Some(at);
                self.dirty = true;
                return;
            }
            let target = if matches!(kind.as_str(), "move" | "place" | "wall" | "gate" | "ground" | "patrol" | "unload")
            {
                None
            } else {
                self.hover
            };
            if target.is_none()
                && matches!(
                    kind.as_str(),
                    "gather" | "farm" | "attack" | "convert" | "repair" | "heal" | "garrison" | "drop" | "board"
                )
            {
                self.notice = "Choose a visible unit or resource".into();
                return;
            }
            if kind == "cast"
                && target.is_none()
                && self.choice(self.tech).and_then(|c| c.spell).is_some_and(|s| s.unit)
            {
                self.notice = "Choose a visible unit".into();
                return;
            }
            self.issue(&kind, at, target, self.tech, mods);
            if mods.shift && kind == "wall" {
                self.wall_start = Some(at);
            } else if !mods.shift {
                self.cancel()
            }
        } else {
            self.drag = Some(p);
        }
    }

    pub fn release(&mut self, p: Point, mods: Modifiers, double: bool) {
        let Some(start) = self.drag.take() else { return };
        self.point(p);
        let distance = (start[0] - p[0]).hypot(start[1] - p[1]);
        if distance <= 5. {
            let mut ids: Vec<_> = self.hover.into_iter().collect();
            if let Some(first) =
                self.hover.and_then(|id| self.get(id)).filter(|a| a.owner == self.frame.local && (double || mods.ctrl))
            {
                ids = self
                    .frame
                    .selectable_on_map()
                    .filter(|a| {
                        let [x, y, _] = self.camera.project(a.pos);
                        a.owner == first.owner
                            && a.commandable
                            && (a.class == first.class
                                || self.assets.object(first).family == "citizen"
                                    && self.assets.object(a).family == "citizen")
                            && (0.0..self.camera.size[0]).contains(&x)
                            && (0.0..self.camera.size[1]).contains(&y)
                    })
                    .map(|a| a.id)
                    .collect();
            }
            self.select(ids, mods.shift);
        } else {
            let mut units = Vec::new();
            let mut buildings = Vec::new();
            for a in self.frame.selectable_on_map() {
                if a.owner != self.frame.local || !a.commandable {
                    continue;
                }
                let [x, y, _] = self.camera.project(a.pos);
                let head = y - self.camera.zoom * 0.16;
                if x >= start[0].min(p[0])
                    && x <= start[0].max(p[0])
                    && y >= start[1].min(p[1])
                    && head <= start[1].max(p[1])
                {
                    if self.assets.object(a).mobile {
                        units.push(a.id)
                    } else {
                        buildings.push(a.id)
                    }
                }
            }
            self.select(if units.is_empty() { buildings } else { units }, mods.shift);
        }
    }

    pub fn context(&mut self, at: Point, target: Option<u32>, mods: Modifiers) {
        // Classification needs the player's live class, group and target data.
        self.issue("context", at, target, 0, mods);
    }

    fn issue(&mut self, kind: &str, mut at: Point, target: Option<u32>, arg: u32, mods: Modifiers) {
        if !self.frame.result.is_empty() || self.orders.len() >= 64 {
            return;
        }
        if kind != "resign" && self.mine().is_none() {
            return;
        }
        let location = matches!(
            kind,
            "move"
                | "context"
                | "place"
                | "wall"
                | "gate"
                | "rally"
                | "ground"
                | "unload"
                | "patrol"
                | "airport"
                | "cast"
        );
        if location
            && (at.iter().any(|&v| v < 0.) || camera::index(&self.terrain, at[0] as i32, at[1] as i32).is_none())
        {
            self.notice = "Outside the map".to_owned();
            return;
        }
        let units = if kind == "release" {
            let Some(passenger) = self.frame.cargo.iter().find(|p| p.actor.id == arg && p.ready) else {
                self.notice = "Passenger no longer available".into();
                return;
            };
            vec![passenger.carrier]
        } else {
            self.selected.iter().copied().filter(|&id| self.controlled(id)).collect()
        };
        let (tech, value) = match kind {
            "formation" | "behavior" | "upgrade" | "cancel-upgrade" | "exchange" | "airport" | "release"
            | "rally-timer" => (0, arg),
            "gate" => {
                let Some(cursor) = self.placement_cursor() else { return };
                let Some(site) = self.gate_sites().iter().find(|g| g.tile == cursor.tile) else { return };
                at = site.tile.map(|v| v as f32 + 0.5);
                (arg, site.direction)
            }
            "cancel-current" | "cancel-queued" | "research" | "cast" | "place" | "wall" => (arg, 0),
            _ => (0, 0),
        };
        let (start, end) = self.wall_start.map_or((at, None), |start| (start, Some(at)));
        self.orders.push(Order {
            kind: kind.into(),
            units,
            tech,
            target,
            at: start,
            end,
            value,
            queued: mods.shift,
            control: mods.ctrl,
            ..Default::default()
        });
        if location || target.is_some() {
            self.ping = Some(Ping {
                at,
                remaining: 0.8,
                attack: matches!(kind, "attack" | "ground" | "convert")
                    || target
                        .and_then(|id| self.get(id))
                        .is_some_and(|a| self.frame.players.iter().any(|p| p.id == a.owner && p.enemy)),
            });
        }
        self.sound = self.mine().map(|a| self.assets.object(a).confirm.clone()).unwrap_or_default();
        self.dirty = true;
    }

    pub fn action(&mut self, action: &str, value: u32, mods: Modifiers) {
        let speed = matches!(action, "speed-up" | "speed-down");
        if speed || matches!(action, "attack-all" | "attack-enemies") {
            if !(speed && self.frame.speed_locked) && self.frame.result.is_empty() && self.orders.len() < 64 {
                self.orders.push(Order { kind: action.to_owned(), ..Default::default() });
            }
            return;
        }
        self.cancel();
        match action {
            "home" => self.home(),
            "center" => {
                if let Some(&id) = self.selected.first() {
                    self.center(id)
                }
            }
            "select" => self.select(vec![value], mods.shift),
            "clear" => self.select(vec![], false),
            "health" => self.show_health = !self.show_health,
            "idle" | "military" | "town" => self.cycle_units(action, value, mods),
            "follow" => {
                self.follow = if self.follow.is_some() { None } else { self.selected.first().copied() };
                if let Some(id) = self.follow {
                    self.center(id);
                    self.notice = "Following selection".into();
                }
            }
            "army" => {
                self.select(
                    self.frame
                        .selectable_on_map()
                        .filter(|a| {
                            a.owner == self.frame.local
                                && a.commandable
                                && self.assets.object(a).mobile
                                && self.assets.object(a).family != "citizen"
                        })
                        .map(|a| a.id)
                        .collect(),
                    false,
                );
            }
            "group" | "add-group" if value < 10 => {
                let group = value as usize;
                if action == "group" && (mods.ctrl || mods.shift) {
                    let ids = self.selected.iter().copied().filter(|&id| self.controlled(id)).collect::<Vec<_>>();
                    if !ids.is_empty() {
                        let saved = &mut self.groups[group];
                        if mods.ctrl {
                            saved.clear()
                        }
                        for id in ids {
                            if !saved.contains(&id) && saved.len() < 200 {
                                saved.push(id)
                            }
                        }
                    }
                } else {
                    let ids = self.groups[group].clone();
                    if !ids.is_empty() {
                        if ids == self.selected && action == "group" {
                            self.center(ids[0])
                        }
                        self.pick_units(ids, action == "add-group")
                    }
                }
            }
            "tech" => {
                if let Some(choice) = self.choice(value).filter(|c| c.available) {
                    if let Some(spell) = choice.spell {
                        if spell.global {
                            self.issue("cast", [0.; 2], None, value, mods);
                        } else {
                            self.tech = value;
                            self.intent = "cast".into();
                        }
                    } else if choice.place {
                        self.intent = if choice.wall {
                            "wall"
                        } else if choice.gate {
                            "gate"
                        } else {
                            "place"
                        }
                        .into();
                        self.tech = value;
                    } else {
                        self.issue("research", [0.; 2], None, value, mods);
                    }
                } else {
                    self.notice = "Technology unavailable".to_owned()
                }
            }
            "stop" | "explore" | "resign" | "delete" | "delete-one" | "disband" | "formation" | "behavior"
            | "cancel-current" | "cancel-queued" | "replant" | "lock" | "unlock" | "upgrade" | "cancel-upgrade"
            | "exchange" | "self-destruct" | "clear-airport" | "release" | "pack" | "unpack" | "fanaticism"
            | "manufacturing" | "rally-timer" => self.issue(action, [0.; 2], None, value, mods),
            "airport" if self.mine().is_some() => {
                self.intent = "airport".into();
                self.tech = value;
            }
            "flare" => self.intent = "flare".into(),
            "assimilate" => self.intent = "convert".into(),
            "restore" => self.intent = "heal".into(),
            "move" | "attack" | "rally" | "ground" | "gather" | "repair" | "garrison" | "drop" | "unload" | "heal"
            | "convert" | "farm" | "board" | "patrol"
                if self.mine().is_some() =>
            {
                self.intent = action.into()
            }
            _ => {}
        }
    }
}
