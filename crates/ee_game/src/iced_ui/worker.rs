//! The desktop form stays with the simulation. Only its immutable Iced
//! snapshot and the player's local interaction cross the process boundary.

use super::hud::remote::{self, Presentation, Query, Target};
use super::{hud_model, mailbox::mailbox};
use crate::hud::{
    main_form::UnitMenu, main_form_fields, main_group, main_group_ffi::Panel, status_button::CommandTarget,
};
use crate::input::mouse_modes::MouseMode;
use crate::ui_runtime::world_form::{self, FormKey};
use ee_sim::{ids::SavedUnitId, World};

mod dialogs;
mod placement;
pub(crate) use dialogs::diplomacy::resolve as diplomacy;

pub(crate) fn interface(cell: &'static crate::sim_world::WorldCell, online: bool) -> ee_web_sim::Interface {
    use crate::hud::main_game::{next_hidden_mode, HiddenUnits};
    let mut hidden = HiddenUnits::default();
    let mut map = crate::rts::minimap::WorkingMap::default();
    let mut map_tick = None;
    let mut pixels = Vec::new();
    let mut forms = dialogs::Forms::default();
    let mut form: Option<FormKey> = None;
    Box::new(move |session, seat, input, models| {
        let mut q: Query = serde_json::from_value(input).map_err(|e| e.to_string())?;
        // A target can leave sight while a selection request is in flight.
        session.inspect(|world| {
            let owned =
                |id| world.units().get_by_saved(SavedUnitId::new(id)).is_some_and(|unit| unit.rts.player == Some(seat));
            q.selected.retain(|&id| owned(id) || ee_web_sim::visible_target(world, seat, id).is_ok());
            for group in &mut q.groups {
                *group = group.filter(|&id| owned(id));
            }
        });
        let command = q.dialog.take();
        session.present(seat, &q.selected, |world| {
            let first = form.is_none();
            let key = *form.get_or_insert_with(|| {
                let key = world_form::register_hud(Default::default(), cell, world.shared.clone());
                main_form_fields::replace_group(Some(key), true);
                key
            });
            let (command, notice) = forms.tick(command, seat, world);
            let mut shown = present(key, first, &q, world)?;
            shown.notice = notice;
            shown.placement = placement::read(cell, world, seat, &q);
            if let Some(preview) = &shown.placement {
                models.add(preview.pieces.iter().map(|p| &p.model), &mut shown.models);
            }
            // The standalone driver has no persistent published viewer,
            // so read that viewer's layers only inside this presentation.
            if map_tick != Some(q.map_tick) {
                use super::hud::remote::map::Image;
                use crate::hud::mini_map::{bounds, entries};
                let extent = crate::ui_runtime::uit_direct::map_extent(world);
                if extent.width != 0 && extent.height != 0 {
                    let layers = map.sample(extent, world);
                    let current = layers.pixels.composite_rgba();
                    if pixels != current {
                        pixels = current;
                        let rect = bounds(extent, &layers.map_to_pixel);
                        shown.map = Some(Image {
                            map_to_pixel: entries(&layers.map_to_pixel),
                            pixel_to_map: entries(&layers.pixel_to_map),
                            bounds: [rect.left, rect.top, rect.right, rect.bottom],
                            runs: Image::pack(&pixels),
                        });
                    }
                }
                map_tick = Some(q.map_tick);
            }
            shown.dialog = command.and_then(|command| forms.process(command, seat, online, &cell.camera, world));
            if q.toggle_hidden {
                let (mode, id) = next_hidden_mode(hidden);
                hidden = mode;
                if mode == HiddenUnits::Normal {
                    crate::ui_host::scr_rec::mark_hidden_moved(world);
                }
                shown.notice =
                    u16::try_from(id).ok().and_then(ee_base::util::strings::resource_string).map(str::to_owned);
            }
            shown.hidden_mode = hidden as u32;
            if hidden != HiddenUnits::Opaque {
                for (_, unit) in world.units().iter() {
                    if !unit.rts.is_valid || unit.rts.is_queued_for_delete {
                        continue;
                    }
                    let Some(class) = unit.unit.unit_class.and_then(|id| world.class(id)) else { continue };
                    if hidden.translucent(world, unit, class.fields.is_obstacle)
                        && ee_web_sim::visible_target(world, seat, unit.rts.unit_id).is_ok()
                    {
                        shown.opacity.insert(unit.rts.unit_id, ee_render::frame::fill::FILL_SEE_THROUGH);
                    }
                }
            }
            serde_json::to_value(shown).map_err(|e| e.to_string())
        })?
    })
}

fn present(key: FormKey, first: bool, q: &Query, world: &mut World) -> Result<Presentation, String> {
    let [w, h] = q.size;
    let size = ((w - 1.).max(1.), (h - 1.).max(1.));
    let group = main_form_fields::main_group_key(Some(key)).ok_or("Missing form 11 panel")?;
    let mut panel = Panel::of_group(group).ok_or("Missing form 11")?;
    let _viewport = hud_model::Viewport::enter(size);
    if first {
        hud_model::layout();
        main_group::open(&mut panel, world);
    }
    let mode = match q.targeting.as_str() {
        "" => MouseMode::Normal,
        "airport" => crate::hud::command_panel::command_mode(ee_hud::panel::Command::from_button(q.command))
            .map_or(MouseMode::Normal, |start| start.mode),
        "rally" => MouseMode::Rally,
        "flare" => MouseMode::Flare,
        "ground" => MouseMode::AttackGround,
        "convert" | "assimilate" => MouseMode::Convert,
        "heal" => MouseMode::Heal,
        "unload" => MouseMode::Unload,
        "garrison" => MouseMode::Garrison,
        "wall" => MouseMode::Wall,
        "gate" => MouseMode::Gate,
        "cast" => MouseMode::Calamity,
        _ => MouseMode::Build,
    };
    main_form_fields::with_fields(Some(key), |fields| fields.ui_state = mode);
    hud_model::clock_mode(Some(q.clock));
    for (index, id) in q.groups.iter().enumerate() {
        let unit = id.and_then(|id| world.units().get_by_saved(SavedUnitId::new(id))?.key());
        let face = crate::menu::shells_saved::face(&mut crate::ui_host::game_cpp::Ffi, unit, world);
        hud_model::record_saved_group(index as u32, face);
    }
    for (name, text) in &q.chat {
        hud_model::chat::post(name.clone(), text.clone(), [1., 0.87, 0.48], 5000);
    }
    // The standalone tick driver does not emit desktop UI posts when a
    // technology changes. Rebind a retained selection before counting its
    // queue, just as the desktop selection notification does.
    if !q.selected.is_empty() && !main_group::wants_refresh(&mut panel, world) {
        crate::hud::main_group_ffi::show_selected_commands(group, world);
    }
    main_group::refresh(&mut panel, world);
    for (menu, remote) in
        [(UnitMenu::Behaviors, remote::Panel::Behaviors), (UnitMenu::Formations, remote::Panel::Formations)]
    {
        let open = q.panel == Some(remote);
        hud_model::record_group(menu.controls(), open);
        hud_model::record_background(menu.background(), open);
    }
    crate::hud::main_form_ffi::present(key, q.paused, q.messages, q.fps, world);
    let mut snapshot = hud_model::live::snapshot_at(size, world);
    let targets = mailbox(|m| {
        snapshot
            .controls
            .iter()
            .filter_map(|item| {
                let control = item.control;
                let action = match m.hud.command_input(control).map(|(target, _)| target) {
                    Some(CommandTarget::Research(t)) => Target::Research(t.technology.raw() as u32),
                    Some(CommandTarget::Command(c)) => Target::Command(c.button()),
                    None => Target::Improvement(m.hud.improvement(control)?.attribute as u32),
                };
                Some((control, action))
            })
            .collect()
    });
    let selection = mailbox(|m| m.hud.icon_selection.clone());
    let units = (0..snapshot.unit_icon_bar.slots.len())
        .filter_map(|index| {
            let unit = selection.unit(&mut crate::hud::icon_bar::Bar::Refresh(size.0), index, world)?;
            Some(unit.id(world).raw())
        })
        .collect::<Vec<_>>();
    for (icon, id) in snapshot.unit_icon_bar.slots.iter_mut().zip(&units) {
        icon.marked = q.marked.contains(id);
    }
    Ok(Presentation { snapshot, targets, units, ..Default::default() })
}
