//! The command list and key handling read the same snapshot of the selection.
//! The DOM receives button faces and values, without deciding which orders exist.
use crate::game::Game;
use ee_hud::panel::Command;
use serde_json::{json, Value};

const ATTRIBUTES: [&str; 16] = [
    "Area effect",
    "Attack",
    "Arrow armor",
    "Gun armor",
    "Laser armor",
    "Missile armor",
    "Pierce armor",
    "Shock armor",
    "Endurance",
    "Hit points",
    "Leadership",
    "Range",
    "Repair",
    "",
    "Speed",
    "Transport",
];
const RESOURCES: [&str; 5] = ["Food", "Wood", "Stone", "Gold", "Iron"];

impl Game {
    pub(super) fn commands(&self, root: &str) -> Vec<Value> {
        let mut cards = Vec::new();
        let Some(a) = self.mine() else { return cards };
        if let Some(plane) = self.frame.cargo.iter().find(|p| p.actor.id == a.id && p.parked) {
            return vec![
                json!({"action":"release","value":a.id,"name":"Take off","symbol":"\u{2708}","disabled":!plane.ready}),
                json!({"action":"select","value":plane.carrier,"name":"Air base","symbol":"\u{2691}"}),
            ];
        }
        let Some(can) = self.frame.abilities.get(&a.class) else { return cards };
        let object = self.assets.object(a);
        let bindings = self.command_keys();
        let has = |action| bindings.iter().any(|&(name, _, _)| name == action);
        let mut add = |action: &str, name: &str, symbol: &str, hint: &str| {
            let (_, number, key) = bindings.iter().copied().find(|&(id, _, _)| id == action).unwrap_or(("", 0, 0));
            let icon = (number != 0)
                .then(|| self.assets.command_icons.get(&number))
                .flatten()
                .map(|s| self.assets.url(root, s));
            let active = self.intent == action || (self.intent == "airport" && self.tech == number);
            cards.push(json!({"action":action,"name":name,"symbol":symbol,"hint":hint,"icon":icon,
                "value":number,"key":crate::input::label(key),"active":active}));
        };
        if object.mobile {
            add("move", "Move", "↗", "");
            add("stop", "Stop", "■", "");
            if can.gather {
                add("gather", "Gather", "⚒", "Gather from a resource");
                if object.family == "citizen" {
                    add("repair", "Repair", "✚", "Repair or finish a building");
                }
                add("drop", "Drop off", "⇥", "Return carried resources");
            } else if has("restore") {
                add("restore", "Repair", "✚", "Repair a machine");
            } else if has("assimilate") {
                add("assimilate", "Assimilate", "✥", "Take control of an enemy machine");
            } else if can.heal {
                add("heal", "Heal", "✚", "");
            } else if can.convert {
                add("convert", "Convert", "✥", "");
            } else if !can.transport {
                add("attack", "Attack", "⚔", "");
            }
            if can.attack_ground {
                add("ground", "Target", "◎", "Attack ground");
            }
            if can.patrol {
                add("patrol", "Patrol", "⇄", "Shift-click to add points to a patrol route");
            }
            if has("explore") {
                add("explore", "Explore", "✧", "");
            }
            if can.garrison {
                add("garrison", "Garrison", "⛫", "Add citizens permanently to a building's population");
            }
            if !can.transport {
                add("board", "Board", "⇨", "Board a transport or enter a fortress");
            }
            if has("self-destruct") {
                add("self-destruct", "Detonate", "⊗", "Self-destruct");
            }
        } else if object.building && a.built {
            if can.tower {
                add("attack", "Attack", "⚔", "");
            }
            if can.granary {
                add("replant", "Replant", "⚘", "Replant farms");
            }
            if can.gate {
                if a.locked {
                    add("unlock", "Unlock", "⚿", "");
                } else {
                    add("lock", "Lock", "⚿", "");
                }
            }
        }
        if a.built && can.rally && !has("fighters") {
            add("rally", "Rally", "⚑", "Set rally point");
        }
        if can.transport {
            add("unload", "Unload", "⇩", "Choose a landing point");
        }
        for (action, label, help) in [
            ("fighters", "Fighters", "Send fighters on patrol"),
            ("bombers", "Bombers", "Set a bombing target"),
            ("atomic", "Atomic", "Set a target for atomic bombers"),
            ("clear-airport", "Clear", "Clear aircraft orders"),
        ] {
            if has(action)
                && (action != "atomic" || self.frame.players.iter().any(|p| p.id == a.owner && p.epoch >= 10))
            {
                add(action, label, "✈", help);
            }
        }
        if can.disband {
            add("disband", "Disband", "↩", "Disband the selection for a partial refund");
        }
        if can.delete {
            add("delete", "Delete", "×", "Remove one unit (Delete) or the selection (Shift + Delete)");
        }
        if self.intent == "gate" {
            add("turn-gate", "Rotate", "↻", "Rotate gate (Tab)");
        }
        if !self.intent.is_empty() {
            add("cancel", "Cancel", "×", "Cancel (Esc)");
        }
        if a.built && can.market {
            for quote in &self.frame.trades {
                let Command::Trade(trade) = Command::from_button(quote.button) else { continue };
                let resource = RESOURCES[trade.resource.index()];
                let mode = if trade.sell { "Sell" } else { "Buy" };
                let gold = quote.gold;
                cards.push(json!({"action":"exchange","value":quote.button,"name":format!("{mode} {resource}"),
                    "symbol":format!("{gold}g"),"disabled":!quote.affordable,
                    "hint":format!("{mode} 100 {resource} for {gold} gold. Shift-click for a larger trade.")}));
            }
        }
        if let Some(list) = self.frame.upgrades.get(&a.class).filter(|_| a.built) {
            for u in list {
                if u.maxed && u.level == 0 && u.pending == 0 {
                    continue;
                }
                let Some(name) = ATTRIBUTES.get(u.kind as usize) else { continue };
                let label = if u.level > 0 { format!("{name} +{}", u.level) } else { (*name).to_owned() };
                let status = if u.maxed {
                    "Upgrade limit reached".to_owned()
                } else {
                    format!("Improve {name} for all {}", object.name)
                };
                cards.push(json!({"action":"upgrade","value":u.kind,"name":label,"symbol":if u.maxed {"✓"}else{"+"},
                    "hint":status,"disabled":u.maxed,"costly":!u.affordable,"cost":(!u.maxed).then_some(u.cost)}));
                if u.pending > 0 {
                    let status = if u.running { "Improving" } else { "Queued" };
                    cards.push(json!({"action":"cancel-upgrade","value":u.kind,"name":format!("Cancel {name}"),
                        "symbol":format!("{} ×",u.pending),"hint":format!("{status} {name}. Cancel one upgrade"),"active":true}));
                }
            }
        }
        cards
    }
}
