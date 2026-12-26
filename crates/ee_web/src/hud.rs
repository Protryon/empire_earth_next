//! Compact UI data from the most recent completed frame. Text stays text in the DOM.
use crate::camera::{self, Point};
use crate::{game::Game, scene};
use ee_web_api::{Actor, Choice};
use serde_json::{json, Value};

pub const MINI: usize = 168;
const EPOCHS: [&str; 15] = [
    "Prehistoric Age",
    "Stone Age",
    "Copper Age",
    "Bronze Age",
    "Dark Age",
    "Middle Ages",
    "Renaissance",
    "Imperial Age",
    "Industrial Age",
    "Atomic Age - WW1",
    "Atomic Age - WW2",
    "Atomic Age - Modern",
    "Digital Age",
    "Nano Age",
    "Space Age",
];

fn age(epoch: u32) -> &'static str {
    EPOCHS.get(epoch as usize).copied().unwrap_or("Epoch")
}

impl Game {
    fn technology(&self, id: u32) -> String {
        if id < 15 {
            return age(id).to_string();
        }
        self.assets.tech.get(&id).map_or_else(|| format!("Technology {id}"), |t| t.name.clone())
    }

    fn describe(&self, a: &Actor, root: &str) -> Value {
        let obj = self.assets.object(a);
        let current = a.current.map(|t| self.technology(t));
        let queue = a.queue.iter().map(|&t| (t, self.technology(t))).collect::<Vec<_>>();
        let abilities = self.frame.abilities.get(&a.class).copied().unwrap_or_default();
        let status = if self.frame.cargo.iter().any(|p| p.parked && p.actor.id == a.id) {
            "At air base"
        } else if !a.built {
            "Under construction"
        } else if a.owner == 0 {
            ""
        } else if a.current.is_some() {
            "Producing"
        } else {
            match a.action {
                0 => "Moving",
                3 if obj.building => "Ready",
                3 => "Idle",
                6 => "Gathering",
                _ => "Working",
            }
        };
        json!({"id":a.id,"class":a.class,"owner":a.owner,"name":obj.name,"icon":self.assets.url(root,&obj.icon),"hp":a.hp,
            "resource":a.resource,"amount":a.amount,"built":a.built,"building":obj.building,"mobile":obj.mobile,
            "worker":obj.family=="citizen","status":status,"current":current,"remaining":(a.production.max(0) as u32).div_ceil(1000),"queue":queue,
            "tech":a.current,"power":a.power,"abilities":abilities,"behavior":a.behavior,"cargo":a.cargo,"garrisoned":a.garrisoned,"locked":a.locked})
    }

    fn option(&self, c: &Choice, root: &str) -> Option<Value> {
        let tech = self.assets.tech.get(&c.tech);
        if !self.show_choice(c) {
            return None;
        }
        let icon = tech.map_or("", |t| t.icon.as_str());
        let action = if c.spell.is_some() {
            "Cast"
        } else if c.place {
            "Build"
        } else if c.tech < 15 {
            "Advance to"
        } else if c.product > 0 {
            "Train"
        } else {
            "Research"
        };
        let powered = c.spell.is_none_or(|spell| {
            self.selected.iter().any(|&id| self.get(id).is_some_and(|a| a.class == c.producer && a.power >= spell.cost))
        });
        Some(
            json!({"id":c.tech,"spell":c.spell,"name":self.technology(c.tech),"action":action,"icon":self.assets.url(root,icon),
            "key":tech.filter(|t|self.product(t.hotkey)==Some(c.tech)).and_then(|t|crate::input::label(t.hotkey)),
            "progress":c.progress,"counts":c.counts,"available":c.available && powered,"cost":c.price,
            "duration":c.duration,"place":c.place}),
        )
    }

    pub fn hud(&self, root: &str) -> String {
        let me = self.frame.players.iter().find(|p| p.id == self.frame.local);
        let selected = self.active().map(|a| self.describe(a, root));
        let choices = self
            .mine()
            .filter(|a| a.built)
            .map(|a| {
                self.frame
                    .choices
                    .iter()
                    .filter(|c| c.producer == a.class)
                    .filter_map(|c| self.option(c, root))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let units = self
            .selected
            .iter()
            .take(24)
            .filter_map(|&id| {
                let unit = self.get(id)?;
                let o = self.assets.object(unit);
                Some(json!([unit.id, o.name, self.assets.url(root, &o.icon)]))
            })
            .collect::<Vec<_>>();
        let cargo = self
            .frame
            .cargo
            .iter()
            .filter(|p| self.selected.as_slice() == [p.carrier])
            .map(|p| {
                let o = self.assets.object(&p.actor);
                let action = if p.parked { "Launch" } else { "Unload" };
                json!({"id":p.actor.id, "name":o.name,"icon":self.assets.url(root,&o.icon), "hp":p.actor.hp,
                "ready":p.ready,"action":action})
            })
            .collect::<Vec<_>>();
        let hovered = self.hover.and_then(|id| self.get(id)).map(|a| self.describe(a, root));
        let mode = match self.intent.as_str() {
            "place" => format!("Place {}", self.technology(self.tech)),
            "cast" => format!("Cast {}", self.technology(self.tech)),
            "airport" => "Choose an aircraft target (Shift to queue)".into(),
            "wall" if self.wall_start.is_some() => "Choose the end of the wall".into(),
            "wall" => "Choose the start of the wall".into(),
            "gate" => format!("Place {} (Tab to rotate)", self.technology(self.tech)),
            "garrison" => "Choose a building to add citizens to its population".into(),
            "patrol" => "Choose a patrol point (Shift to add more)".into(),
            "board" => "Choose a transport".into(),
            "ground" => "Attack ground".into(),
            _ => self.intent.clone(),
        };
        let idle = self.frame.shortcuts.idle_workers.len();
        json!({
            "pt":self.frame.pt,"ms":self.frame.ms,"checksum":self.frame.checksum,"inputs":self.frame.inputs,
            "local":self.frame.local,"player":me,"epoch":age(me.map_or(0,|s|s.epoch)),"result":self.frame.result,
            "selected":selected,"count":self.selected.len(),"units":units,"cargo":cargo,"choices":choices,"hover":hovered,
            "commands":self.commands(root),"mode":mode,"intent":self.intent,"idle":idle,"health":self.show_health,"groups":self.groups.each_ref().map(|g|g.len())
        }).to_string()
    }

    fn map_point(&self, [x, y]: Point) -> Point {
        let side = self.terrain.side.max(1) as f32;
        [0.5 + (x - y) / side, (x + y) / side - 0.5]
    }

    pub fn from_mini(&self, [x, y]: Point) -> Point {
        let k = self.terrain.side as f32 * 0.5;
        [(x + y) * k, (y - x + 1.) * k]
    }

    pub fn viewport(&self) -> Vec<f32> {
        let [w, h] = self.camera.size;
        [[0., 0.], [w, 0.], [w, h], [0., h]]
            .into_iter()
            .flat_map(|p| self.map_point(self.camera.pick(&self.terrain, p)))
            .collect()
    }

    pub fn minimap(&self) -> Vec<u8> {
        let mut pixels = vec![0; MINI * MINI * 4];
        let visibility = self.frame.visibility.as_bytes();
        for y in 0..MINI {
            for x in 0..MINI {
                let [a, b] = self.from_mini([(x as f32 + 0.5) / MINI as f32, (y as f32 + 0.5) / MINI as f32]);
                let Some(i) = camera::index(&self.terrain, a as i32, b as i32) else { continue };
                let k = match visibility[i] {
                    b'2' => 1.,
                    b'1' => 0.47,
                    _ => 0.,
                };
                let col = match self.terrain.ground[i] {
                    1 | 10 => [55., 126., 152.],
                    9 | 2 => [141., 136., 118.],
                    11 => [208., 181., 124.],
                    _ => [141., 169., 85.],
                };
                let base = (y * MINI + x) * 4;
                for c in 0..3 {
                    pixels[base + c] = (col[c] * k) as u8 + 8
                }
                pixels[base + 3] = 255;
            }
        }
        for a in self.frame.actors.iter().chain(self.ghosts.values()) {
            if a.owner == 0 && a.resource < 0 {
                continue;
            }
            let [x, y] = self.map_point([a.pos[0], a.pos[1]]).map(|v| (v * MINI as f32) as i32);
            let r = if self.assets.object(a).building { 2 } else { i32::from(a.owner != 0) };
            let c = if self.selected.contains(&a.id) {
                [255; 4]
            } else if a.owner == 0 {
                match a.resource {
                    1 => [38, 91, 55, 255],
                    3 => [249, 208, 55, 255],
                    _ => [222, 204, 180, 255],
                }
            } else {
                scene::team(a.owner, self).map(|v| (255. * v) as u8)
            };
            for j in (y - r).max(0)..=(y + r).min(MINI as i32 - 1) {
                for i in (x - r).max(0)..=(x + r).min(MINI as i32 - 1) {
                    let base = (j as usize * MINI + i as usize) * 4;
                    pixels[base..base + 4].copy_from_slice(&c);
                }
            }
        }
        pixels
    }
}
