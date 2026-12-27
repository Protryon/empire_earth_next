//! Match state for replay checks, the shell and input automation.
use crate::game::Game;
use ee_match_api::Actor;
use serde_json::{json, Value};

impl Game {
    pub fn technology(&self, id: u32) -> String {
        self.assets.tech.get(&id).map_or_else(|| format!("Technology {id}"), |t| t.name.clone())
    }

    fn describe(&self, a: &Actor) -> Value {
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
        json!({"id":a.id,"class":a.class,"owner":a.owner,"name":obj.name,"hp":a.hp,
            "resource":a.resource,"amount":a.amount,"built":a.built,"building":obj.building,"mobile":obj.mobile,
            "worker":obj.family=="citizen","status":status,"current":current,"remaining":(a.production.max(0) as u32).div_ceil(1000),"queue":queue,
            "tech":a.current,"power":a.power,"abilities":abilities,"behavior":a.behavior,"cargo":a.cargo,"garrisoned":a.garrisoned,"locked":a.locked})
    }

    pub fn match_state(&self) -> String {
        let me = self.frame.players.iter().find(|p| p.id == self.frame.local);
        let selected = self.active().map(|a| self.describe(a));
        json!({
            "pt":self.frame.pt,"ms":self.frame.ms,"checksum":self.frame.checksum,"inputs":self.frame.inputs,
            "cheats":self.frame.cheats_enabled,"speed":self.frame.speed,"speed_locked":self.frame.speed_locked,"zoom":self.camera.zoom,"zoom_style":self.camera.mode() as u32,
            "local":self.frame.local,"player":me,"epoch":self.technology(me.map_or(0,|s|s.epoch)),"result":self.frame.result,
            "selected":selected,"count":self.selected.len(),"intent":self.intent,"flare":self.flare(),
            "idle":self.frame.shortcuts.idle_workers.len(),"health":self.show_health,"hidden":self.hidden_mode,"translucent":self.opacity.len(),"groups":self.groups.each_ref().map(|g|g.len())
        }).to_string()
    }
}
