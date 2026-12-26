//! Feed the desktop command layout with the selected class and the player's live technology tree.
pub(super) use crate::hud::panel_layout::production_button;
use crate::hud::panel_layout::{panel_buttons, EeScreensPanelResearch, EeScreensPanelView, PanelAction, PanelMode};
use crate::iced_ui::hud::{Assets, Behavior, CommandFace, Control, FormationKind};
use ee_hud::panel::{Command, TRADES};
use ee_play::game::Game;
use ee_web_api::{Actor, Choice};
use std::collections::HashMap;

pub(super) const RESOURCES: [&str; 5] = ["Food", "Wood", "Stone", "Gold", "Iron"];

#[derive(Default)]
pub(super) struct Binding {
    pub name: &'static str,
    pub value: u32,
    pub key: Option<char>,
    pub help: String,
    pub face: CommandFace,
    pub sprite: Option<Control>,
    pub counts: bool,
}

pub(super) type Buttons = HashMap<Control, Binding>;

pub(super) fn cost(amounts: [i32; 5]) -> String {
    amounts
        .into_iter()
        .zip(RESOURCES)
        .filter(|&(n, _)| n > 0)
        .map(|(n, r)| format!("{n} {r}"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn technology(game: &Game, actor: &Actor, choice: &Choice, id: i32) -> Binding {
    let tech = choice.tech;
    let key = game
        .assets
        .tech
        .get(&tech)
        .filter(|s| game.product(s.hotkey) == Some(tech))
        .and_then(|s| ee_play::input::label(s.hotkey));
    let verb = if choice.spell.is_some() {
        "Cast"
    } else if choice.place {
        "Build"
    } else if tech < 15 {
        "Advance to"
    } else if choice.product > 0 {
        "Train"
    } else {
        "Research"
    };
    let powered = choice.spell.is_none_or(|s| {
        game.selected.iter().any(|&id| game.get(id).is_some_and(|a| a.class == choice.producer && a.power >= s.cost))
    });
    let mut help = format!("{verb} {}", game.technology(tech));
    if let Some(key) = key {
        help.push_str(&format!(" ({key})"));
    }
    let price = choice.spell.map_or_else(|| cost(choice.price), |s| format!("{} power", s.cost));
    if !price.is_empty() {
        help.push_str(&format!("   {price}"));
    }
    if let Some([have, need]) = choice.progress {
        help.push_str(&format!("   {have}/{need} requirements"));
    }
    if choice.counts {
        help.push_str("   Counts toward the next epoch");
    }
    let queue_count = actor.queue.iter().filter(|&&item| item == tech).count() as i32
        + i32::from(actor.current.map(production_button) == Some(tech));
    let face = CommandFace { icon_id: Some(id), disabled: !choice.available || !powered, queue_count, number: None };
    Binding { name: "tech", value: tech, key, help, face, counts: choice.counts, sprite: None }
}

fn command(game: &Game, actor: &Actor, strings: &HashMap<u32, String>, c: Command) -> Option<Binding> {
    let value = c.button();
    let mut face = CommandFace { icon_id: Some(value as i32), ..Default::default() };
    let mut sprite = None;
    let mut help = strings.get(&(6001 + value)).cloned().unwrap_or_default();
    let name = match c {
        Command::Trade(trade) => {
            let quote = game.frame.trades.iter().find(|q| q.button == value)?;
            let resource = RESOURCES[trade.resource.index()];
            let verb = if trade.sell { "Sell" } else { "Buy" };
            help = format!("{verb} 100 {resource} for {} gold. Shift for a larger trade.", quote.gold);
            face.disabled = !quote.affordable;
            "exchange"
        }
        Command::Behaviors => {
            sprite = Some(Control::Behavior(match actor.behavior {
                Some(0) => Behavior::Scout,
                Some(1) => Behavior::StandGround,
                Some(2) => Behavior::Guard,
                _ => Behavior::Aggressive,
            }));
            "behaviors"
        }
        Command::Formations => {
            sprite = Some(Control::Formation(FormationKind::ShortLine));
            "formations"
        }
        Command::AtomicBomberRally if !game.frame.players.iter().any(|p| p.id == actor.owner && p.epoch >= 10) => {
            return None
        }
        _ => ee_play::input::command_name(c, actor.locked)?,
    };
    let key = game
        .assets
        .buttons
        .get(&value)
        .filter(|&&key| game.product(key).is_none())
        .and_then(|&key| ee_play::input::label(key));
    if help.is_empty() {
        help = name.replace('-', " ");
    }
    if let Some(key) = key {
        help.push_str(&format!(" ({key})"));
    }
    if sprite.is_some() {
        face.icon_id = None;
    }
    Some(Binding { name, value, key, help, face, sprite, counts: false })
}

pub(super) fn buttons(game: &Game, assets: &Assets, strings: &HashMap<u32, String>) -> Buttons {
    let mut out = Buttons::new();
    let Some(actor) = game.mine() else { return out };
    if !game.intent.is_empty() {
        return out;
    }
    // A parked aircraft has no map position yet. It can leave the base, or select its carrier.
    if let Some(plane) = game.frame.cargo.iter().find(|p| p.parked && p.actor.id == actor.id) {
        let base = game.get(plane.carrier).and_then(|a| game.assets.object(a).icon);
        for (slot, name, value, icon_id, help, disabled) in [
            (0, "release", actor.id, game.assets.object(actor).icon, "Take off", !plane.ready),
            (1, "select", plane.carrier, base, "Select the air base", false),
        ] {
            out.insert(
                Control::Action(slot),
                Binding {
                    name,
                    value,
                    help: help.into(),
                    face: CommandFace { icon_id, disabled, ..Default::default() },
                    ..Default::default()
                },
            );
        }
        return out;
    }
    let Some(abilities) = game.frame.abilities.get(&actor.class) else { return out };
    let position = |id| assets.button_specs.get(&id).map_or(-1, |s| s.position);
    let view = EeScreensPanelView {
        unit: true,
        complex: true,
        built: actor.built,
        alive: actor.hp[0] > 0,
        commandable: actor.commandable,
        owned: true,
        cancel_hidden: game.intent.is_empty(),
        player: true,
        human: true,
        mode: if abilities.market { PanelMode::Market } else { PanelMode::CommandsAndResearch },
        commands: abilities.commands.map(Command::in_slot),
        trade_positions: TRADES.map(|t| position(Command::Trade(t).button() as i32)),
        ..Default::default()
    };
    let choices: Vec<_> = game
        .frame
        .choices
        .iter()
        .filter(|c| c.producer == actor.class && game.show_choice(c))
        .filter_map(|c| Some((c, game.assets.tech.get(&c.tech)?.icon?)))
        .collect();
    let slots: Vec<_> = choices
        .iter()
        .map(|&(c, id)| {
            let position = position(id);
            EeScreensPanelResearch {
                position,
                command: id,
                repeatable: c.kind == 3,
                eligible: (0..10000).contains(&position),
            }
        })
        .collect();
    for button in panel_buttons(&view, &slots) {
        let binding = match button.action {
            PanelAction::Research(index) => {
                let (c, id) = choices[index];
                technology(game, actor, c, id)
            }
            PanelAction::Command(c) => {
                let Some(b) = command(game, actor, strings, c) else { continue };
                b
            }
            PanelAction::Stop => continue,
        };
        out.insert(button.control, binding);
    }
    out
}
