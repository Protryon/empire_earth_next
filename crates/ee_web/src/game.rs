//! Selection and player orders. The simulation revalidates every order at admission.
use crate::assets::{self, Assets, Mesh};
use crate::camera::{self, Camera, Point};
use ee_web_api::{Actor, Choice, Frame, Order, Request, Response, Terrain};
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

pub struct Game {
    pub assets: std::rc::Rc<Assets>,
    pub meshes: HashMap<String, Mesh>,
    pub terrain: Terrain,
    pub frame: Frame,
    pub camera: Camera,
    pub selected: Vec<u32>,
    pub ghosts: HashMap<u32, Actor>,
    pub drag: Option<Point>,
    pub cursor: Point,
    pub hover: Option<u32>,
    pub intent: String,
    pub tech: u32,
    pub ping: Option<Ping>,
    pub notice: String,
    pub sound: String,
    pub show_health: bool,
    pub groups: [Vec<u32>; 10],
    pub orders: Vec<Order>,
    pub dirty: bool,
}

impl Game {
    pub fn new(assets: Assets) -> Self {
        Self {
            assets: std::rc::Rc::new(assets),
            meshes: HashMap::new(),
            terrain: Terrain::default(),
            frame: Frame::default(),
            camera: Camera::default(),
            selected: vec![],
            ghosts: HashMap::new(),
            drag: None,
            cursor: [-1.; 2],
            hover: None,
            intent: String::new(),
            tech: 0,
            ping: None,
            notice: String::new(),
            sound: String::new(),
            show_health: false,
            groups: Default::default(),
            orders: vec![],
            dirty: true,
        }
    }

    pub fn request(&mut self, ticks: u8) -> Request {
        Request {
            ticks,
            map: self.terrain.side == 0,
            draw: true,
            save: false,
            orders: std::mem::take(&mut self.orders),
        }
    }

    pub fn receive(&mut self, reply: Response, bytes: &[u8]) -> Result<(), &'static str> {
        assets::unpack(reply.models, bytes, &mut self.meshes)?;
        let start = self.terrain.side == 0;
        if let Some(terrain) = reply.terrain {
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
        for a in &self.frame.actors {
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
        self.selected.retain(|&id| reply.frame.actors.iter().any(|a| a.id == id));
        self.frame = reply.frame;
        if start {
            self.home();
            self.camera.zoom = (self.camera.size[1] / 6.6).clamp(54., 115.);
        }
        self.hover = self.hit(self.cursor);
        self.dirty = true;
        Ok(())
    }

    pub fn get(&self, id: u32) -> Option<&Actor> {
        self.frame.actors.iter().find(|a| a.id == id)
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

    fn center(&mut self, id: u32) {
        if let Some(a) = self.get(id) {
            let p = [a.pos[0], a.pos[1]];
            self.camera.jump(&self.terrain, p);
        }
        self.dirty = true;
    }

    pub fn home(&mut self) {
        if let Some(a) = self
            .frame
            .actors
            .iter()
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
        for a in &self.frame.actors {
            let object = self.assets.object(a);
            if a.mesh.is_empty() && !a.commandable || a.hp[0] <= 0 && a.amount <= 0 {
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

    fn select(&mut self, mut ids: Vec<u32>, extend: bool) {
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
        self.dirty = true;
    }

    pub fn point(&mut self, p: Point) {
        self.cursor = p;
        let next = self.hit(p);
        self.dirty |= self.hover != next || self.drag.is_some() || !self.intent.is_empty();
        self.hover = next;
    }

    pub fn press(&mut self, p: Point, right: bool, mods: Modifiers) {
        self.point(p);
        if right {
            if !self.intent.is_empty() {
                self.cancel()
            } else {
                self.context(self.camera.pick(&self.terrain, p), self.hover, mods)
            }
        } else if !self.intent.is_empty() {
            let at = self.camera.pick(&self.terrain, p);
            let kind = self.intent.clone();
            let target = if matches!(kind.as_str(), "move" | "build" | "ground") { None } else { self.hover };
            if target.is_none()
                && matches!(kind.as_str(), "gather" | "attack" | "repair" | "heal" | "garrison" | "drop")
            {
                self.notice = "Choose a visible unit or resource".into();
                return;
            }
            self.issue(&kind, at, target, self.tech, mods.shift);
            if !mods.shift {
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
                    .actors
                    .iter()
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
            for a in &self.frame.actors {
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
        let Some(active) = self.mine() else { return };
        let obj = self.assets.object(active);
        let worker = obj.family == "citizen";
        let kind = if obj.building {
            "rally"
        } else if let Some(t) = target.and_then(|id| self.get(id)) {
            if t.owner != self.frame.local && t.owner != 0 {
                "attack"
            } else if worker && t.resource >= 0 && t.amount > 0 && t.owner == 0 {
                "gather"
            } else if worker && self.assets.object(t).building {
                if !t.built || t.hp[0] < t.hp[1] {
                    "repair"
                } else if active.amount > 0 {
                    "drop"
                } else {
                    "garrison"
                }
            } else if t.owner == 0 && t.resource >= 0 {
                "attack"
            } else {
                "move"
            }
        } else {
            "move"
        };
        self.issue(kind, at, target, 0, mods.shift);
    }

    fn issue(&mut self, kind: &str, at: Point, target: Option<u32>, tech: u32, queued: bool) {
        if !self.frame.result.is_empty() || self.orders.len() >= 64 {
            return;
        }
        if kind != "resign" && self.mine().is_none() {
            return;
        }
        let location = matches!(kind, "move" | "build" | "rally" | "ground" | "unload");
        if location
            && (at.iter().any(|&v| v < 0.) || camera::index(&self.terrain, at[0] as i32, at[1] as i32).is_none())
        {
            self.notice = "Outside the map".to_owned();
            return;
        }
        let units = self
            .selected
            .iter()
            .copied()
            .filter(|&id| self.get(id).is_some_and(|a| a.owner == self.frame.local && a.commandable))
            .collect();
        self.orders.push(Order { kind: kind.into(), units, tech, target, at, queued });
        if location || target.is_some() {
            self.ping = Some(Ping { at, remaining: 0.8, attack: kind == "attack" || kind == "ground" });
        }
        self.sound = self.mine().map(|a| self.assets.object(a).confirm.clone()).unwrap_or_default();
        self.dirty = true;
    }

    pub fn action(&mut self, action: &str, value: u32, mods: Modifiers) {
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
            "idle" => {
                let idle = self
                    .frame
                    .actors
                    .iter()
                    .filter(|a| {
                        a.owner == self.frame.local
                            && a.commandable
                            && a.action == 3
                            && self.assets.object(a).family == "citizen"
                    })
                    .map(|a| a.id)
                    .collect::<Vec<_>>();
                if let Some(&id) =
                    idle.iter().find(|&&id| id > self.selected.first().copied().unwrap_or_default()).or(idle.first())
                {
                    self.select(vec![id], false);
                    self.center(id);
                } else {
                    self.notice = "No idle citizens".to_owned()
                }
            }
            "army" => {
                self.select(
                    self.frame
                        .actors
                        .iter()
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
            "group" if value < 10 => {
                let group = value as usize;
                if mods.ctrl {
                    if self.mine().is_some() {
                        self.groups[group] = self.selected.clone()
                    }
                } else {
                    let ids = self.groups[group]
                        .iter()
                        .copied()
                        .filter(|id| self.get(*id).is_some_and(|a| a.owner == self.frame.local))
                        .collect::<Vec<_>>();
                    if !ids.is_empty() {
                        if ids == self.selected {
                            self.center(ids[0])
                        }
                        self.select(ids, mods.shift);
                    }
                }
            }
            "tech" => {
                if let Some(choice) = self.choice(value).filter(|c| c.available) {
                    if choice.place {
                        self.tech = value;
                        self.intent = "build".into()
                    } else {
                        self.issue("research", [0.; 2], None, value, mods.shift);
                    }
                } else {
                    self.notice = "Technology unavailable".to_owned()
                }
            }
            "stop" | "explore" | "resign" => self.issue(action, [0.; 2], None, 0, false),
            "move" | "build" | "attack" | "rally" | "ground" | "gather" | "repair" | "garrison" | "drop" | "unload"
            | "heal"
                if self.mine().is_some() =>
            {
                self.intent = action.into()
            }
            _ => {}
        }
    }
}
