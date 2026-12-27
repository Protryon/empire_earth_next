//! Resolve IDs and permissions at the worker boundary. Both clients pass
//! screen input to ee_sim::controls, then submit records to the same engine.
use ee_hud::{
    buttons::{self, AirportCommand, ButtonMessage, EeScreensButtonFacts, EeScreensButtonUnit},
    panel::Command as Button,
};
use ee_match_api::Order;
use ee_sim::{
    controls::{Click, Command, PathTo, Selection, CONTROL, SHIFT},
    ids::{PlayerId, SavedUnitId, UnitHandle},
    message_ids::GameMessageKind as Kind,
    netmsg::{
        bodies::replay::{Message, Supplement},
        records::EE_NETMSG_RECORD_BYTES,
    },
    World,
};

pub struct Packet {
    slot: u8,
    kind: Kind,
    fast: u8,
    fields: [u8; EE_NETMSG_RECORD_BYTES],
    list: Vec<u8>,
    grant: Option<Grant>,
    computer: Option<&'static [u8]>,
}

struct Grant {
    name: Vec<u8>,
    resource: i32,
    can_buy: bool,
    allow_custom: bool,
}

impl Packet {
    fn new(slot: u8, kind: Kind, fast: u8) -> Self {
        Self { slot, kind, fast, fields: [0; EE_NETMSG_RECORD_BYTES], list: Vec::new(), grant: None, computer: None }
    }

    // Commands with no unit target also need the sender's fast-selection id.
    fn player(slot: u8, command: Command, sequence: u8) -> Result<Vec<Self>, &'static str> {
        let fields = command.fixed_fields().ok_or("Invalid order fields")?;
        Ok(vec![
            Self::new(slot, Kind::UnselectAllUnits, sequence),
            Self { fields, ..Self::new(slot, command.kind, sequence) },
        ])
    }

    pub fn diplomacy(
        world: &World,
        me: PlayerId,
        action: ee_match_api::Diplomacy,
        host: &super::Host,
        sequence: u8,
    ) -> Result<Vec<Self>, &'static str> {
        if !action.bounded() {
            return Err("Invalid diplomacy action");
        }
        let player = world.player(me).ok_or("Missing player")?;
        if player.rts.observer_mode || player.saved.game_result != 0 {
            return Err("Not a playing seat");
        }
        let super::Negotiation { command, ai: computer } = (host.diplomacy)(world, me, action)?;
        let mut packets = Self::player(player.rts.slot, command, sequence)?;
        packets.last_mut().unwrap().computer = computer;
        Ok(packets)
    }

    pub fn speed(world: &World, player: PlayerId, speed: f32, sequence: u8) -> Result<Vec<Self>, &'static str> {
        let slot = world.player(player).ok_or("Missing player")?.rts.slot;
        Self::player(slot, Command::new(Kind::GameSpeed, &[speed.into()]), sequence)
    }

    pub fn supplement(&self) -> Supplement<'_> {
        if let Some(ai) = self.computer {
            return Supplement::Text(ai);
        }
        match &self.grant {
            Some(g) => Supplement::Civilization {
                name: &g.name,
                resource: g.resource,
                can_buy: g.can_buy,
                allow_custom: g.allow_custom,
            },
            None => Supplement::None,
        }
    }

    fn civilization(
        world: &World,
        me: PlayerId,
        choice: &ee_match_api::Civilization,
        catalog: &super::Civilizations,
    ) -> Result<Self, &'static str> {
        use ee_sim::{
            ids::{CivUpgrade, NetSlot},
            tech::{
                civ_file::{RequestOptions, RequestRules, UpgradeRequest},
                civilization::{civ_base_cost, upgrade_cost},
            },
        };

        let player = world.player(me).ok_or("Missing player")?;
        let refused = "Civilization selection refused";
        if !choice.bounded() {
            return Err("Invalid civilization");
        }
        // The timer sets civilization_locked on every remote seat before
        // opening that player's editor. Only a confirmed purchase spends it.
        if player.saved.civ_upgrades_purchased || player.saved.civilization_chosen {
            return Err("Civilization already locked");
        }
        if player.saved.game_result != 0 {
            return Err("Game over");
        }
        let options = super::rules(world);
        let allow_custom = options.allow_custom_civs;
        let scenario = options.is_scenario_game;
        let tables = world.tech().civ_tables();
        let mut points = player.civilization.available_points;
        let mut owned = player.civilization.purchased_upgrades.as_slice().to_vec();
        let upgrades: Vec<_> = choice.upgrades.iter().copied().map(CivUpgrade::from_record).collect();
        if !allow_custom && !scenario && !catalog.get(choice.name.as_bytes()).is_some_and(|c| c.upgrades == upgrades) {
            return Err("Invalid preset civilization");
        }
        for &upgrade in &upgrades {
            if allow_custom && !tables.lookup_level(upgrade).is_some_and(|level| level.value != 0.) {
                return Err("Invalid civilization upgrade");
            }
            if owned.contains(&upgrade) {
                return Err("Duplicate civilization upgrade");
            }
            if allow_custom {
                let cost = upgrade_cost(civ_base_cost(tables, upgrade), tables.extra_cost(upgrade), &owned, upgrade);
                points = points.checked_sub(cost).ok_or("Not enough civilization points")?;
            }
            owned.push(upgrade);
        }
        let request = UpgradeRequest { name: choice.name.as_bytes(), upgrades: &upgrades };
        let rules = RequestRules {
            game: Some(RequestOptions { allow_custom, scenario }),
            editor: false,
            lobby_custom: allow_custom,
        };
        let key = world.player_key(me);
        let resource = request.validate(world, key, key, rules).map_err(|_| refused)?;
        let name = u16::try_from(resource)
            .ok()
            .filter(|&id| id != 0)
            .and_then(ee_base::util::strings::resource_string_for_get)
            .unwrap_or_else(|| choice.name.as_bytes().to_vec());

        // Both peers derive this host approval from the same pre-turn
        // state. A relay input cannot submit the privileged grant directly.
        let mut grant = Packet::new(NetSlot::Host.raw(), Kind::CivUpgradesPurchased, 0);
        grant.fields[0] = me.raw();
        grant.fields[1..5].copy_from_slice(&resource.to_le_bytes());
        grant.list = choice.upgrades.iter().flat_map(|id| id.to_le_bytes()).collect();
        grant.grant = Some(Grant { name, resource, can_buy: !scenario, allow_custom });
        Ok(grant)
    }

    pub fn civilization_timer(notice: ee_sim::units::physics_tick::CivNotice) -> Self {
        use ee_sim::{ids::NetSlot, units::physics_tick::CivNotice};
        let mut packet = Self::new(NetSlot::Host.raw(), Kind::CivTimerExpired, 0);
        packet.fields[0] = u8::from(notice == CivNotice::Warning);
        packet
    }

    pub fn message(&self) -> Message<'_> {
        Message {
            slot: self.slot,
            target: 0xff,
            kind: self.kind.into(),
            fast: self.fast,
            fields: self.fields,
            list: &self.list,
        }
    }
}

pub fn visible(world: &World, me: PlayerId, id: u32) -> Result<UnitHandle, &'static str> {
    let u = world.units().get_by_saved(SavedUnitId::new(id)).ok_or("Target no longer exists")?;
    let [x, y] = u.rts.tile_xy.ok_or("Target is off the map")?;
    if !u.rts.is_valid
        || u.rts.is_queued_for_delete
        || u.complex.container.is_some()
        || (u.rts.player != Some(me)
            && (u.complex.is_cloaked
                || (!world.player(me).is_some_and(|p| p.rts.sees_all)
                    && world
                        .map()
                        .and_then(|m| m.tile(x.into(), y.into()))
                        .is_none_or(|t| t.visibility(me.index()) < 2))))
    {
        return Err("Target lost");
    }
    u.key().ok_or("Target lost")
}

fn resolve(world: &World, me: PlayerId, units: &[UnitHandle], order: &Order) -> Result<Command, &'static str> {
    let actor = world.units().get_by_handle(units.first().copied()).ok_or("Select a unit you control")?;
    let id = actor.rts.unit_id;
    let player = world.player(me).ok_or("Missing player")?;
    let Order { at, tech, value, queued, .. } = *order;
    let inside = |p: [f32; 2]| {
        p.into_iter().all(|n| n.is_finite() && n >= 0. && n < world.map().map_or(0, |map| map.size()) as f32)
    };
    if !inside(at) || (order.kind == "wall" && !order.end.is_some_and(inside)) {
        return Err("Outside the map");
    }
    let target = order.target.map(|t| visible(world, me, t)).transpose()?;
    let picked = || order.target.ok_or("Choose a target");
    let class = actor.unit.unit_class.ok_or("Missing unit class")?;
    let check_slot = |button: Button| {
        if actor.complex.is_built && world.class(class).is_some_and(|c| c.fields.commands.contains(&button.button())) {
            Ok(())
        } else {
            Err("This unit has no such command")
        }
    };
    let press = |message| buttons::status_button(message).ok_or("Command needs a target");
    let command = match order.kind.as_str() {
        "context" => {
            let modifiers = (u32::from(queued) * SHIFT) | (u32::from(order.control) * CONTROL);
            let click = Click { at, moves: true, modifiers, ..Default::default() };
            Selection { player: me, units }.click(click, target, world).ok_or("No order here")?
        }
        "move" => Command::path(PathTo { facing: 0., at, control: true, rotating: false, shift: queued, force: true }),
        "ground" => Command::attack_ground(at),
        "unload" => Command::unload(id, at.map(|p| p as i32)),
        "rally" => Command::rally(at, order.target, id, queued),
        "patrol" => Command::new(Kind::AddPatrolPoint, &[at.into()]),
        "stop" => press(ButtonMessage::Stop)?,
        "explore" => press(ButtonMessage::Explore)?,
        "attack" | "convert" => Command::attack(picked()?, queued, order.kind == "convert"),
        "heal" => Command::heal(picked()?),
        "board" => Command::new(Kind::LoadTransport, &[picked()?.into(), (-1).into(), 0.into()]),
        "garrison" => {
            let target = world.units().get_by_handle(target).ok_or("Choose a building")?;
            let class = world.class(target.unit.unit_class.ok_or("Invalid garrison")?).ok_or("Invalid garrison")?;
            if !target.complex.is_built
                || target.rts.player != Some(me)
                || class.fields.garrison_capacity <= target.complex.garrison_count
            {
                return Err("Select a completed building with garrison space");
            }
            Command::garrison(picked()?, id)
        }
        "drop" => Command::new(Kind::DropoffResource, &[picked()?.into()]),
        "gather" => Command::new(Kind::GatherResource, &[picked()?.into(), queued.into()]),
        "repair" => Command::new(Kind::RepairUnit, &[picked()?.into(), queued.into()]),
        "farm" => Command::new(Kind::SmartFarmers, &[picked()?.into(), queued.into()]),
        "replant" => press(ButtonMessage::ReplantFarms)?,
        "lock" | "unlock" => press(ButtonMessage::Lock(order.kind == "lock"))?,
        "disband" => press(ButtonMessage::Disband)?,
        "release" => {
            let passenger =
                ee_sim::world::UnitView::from_world_saved_id(world, value).ok_or("Passenger unavailable")?;
            if passenger.player_id() != Some(me)
                || passenger.queued_for_delete()
                || !passenger.is_complex()
                || passenger.container_key() != Some(units[0])
            {
                return Err("No longer aboard this transport");
            }
            let action = ee_hud::cargo::release(world, &passenger).ok_or("Unit has a pending order")?;
            ee_hud::cargo::icon_bar(action)
        }
        "pack" | "unpack" => {
            let pack = order.kind == "pack";
            check_slot(if pack { Button::Pack } else { Button::Unpack })?;
            press(ButtonMessage::Pack(pack))?
        }
        "fanaticism" | "manufacturing" => {
            let owner = world.player_key(me).ok_or("Missing player")?;
            let powers = buttons::rally_powers(owner, units[0], world);
            if order.kind == "fanaticism" {
                let group = units
                    .iter()
                    .map(|&unit| EeScreensButtonUnit {
                        present: true,
                        in_set: ee_sim::units::UnitMembership { unit: Some(unit), index: 0x2f }.resolve(world),
                        cloaked: world.units().get_by_handle(unit).is_some_and(|u| u.complex.cloaked > 0),
                        ..Default::default()
                    })
                    .collect::<Vec<_>>();
                let facts = EeScreensButtonFacts { has_group: true, ..Default::default() };
                if !powers.fanaticism || !buttons::available(buttons::ButtonTest::Fanatic, &facts, &group) {
                    return Err("No selected unit can use Fanaticism");
                }
                press(ButtonMessage::GoFanatic)?
            } else {
                use ee_data::world_constants::EEWorldConstant;
                let delay = EEWorldConstant::kWorldDeathmatchJitManufacturingDelay as u32;
                let facts = EeScreensButtonFacts {
                    clock: world.saved_physics().game_clock,
                    jit_delay: world.data().world_entry(delay).unwrap_or_default().long_value as u32,
                    game_resources: super::rules(world).resources as i32,
                    ..Default::default()
                };
                if !powers.jit || !buttons::available(buttons::ButtonTest::JustInTime, &facts, &[]) {
                    return Err("Just-in-time manufacturing is unavailable");
                }
                press(ButtonMessage::JustInTime)?
            }
        }
        "rally-timer" => {
            if class != ee_data::known::unit::B_AIRPORT || !actor.complex.is_built || !(1..=3).contains(&value) {
                return Err("Select a completed airport and a rally timer");
            }
            Command::new(Kind::IncrementRallyTimer, &[value.into()])
        }
        "self-destruct" => {
            check_slot(Button::SelfDestruct)?;
            press(ButtonMessage::SelfDestruct)?
        }
        "clear-airport" => {
            check_slot(Button::ClearAirport)?;
            press(ButtonMessage::ClearAirport)?
        }
        "airport" => {
            let button = Button::in_slot(value).ok_or("Unknown airport order")?;
            let command = AirportCommand::from_button(button).ok_or("Unknown airport order")?;
            check_slot(button)?;
            buttons::airport(command, at, order.target.map(SavedUnitId::new), queued)
        }
        "exchange" => {
            if !actor.complex.is_built || class != ee_data::known::unit::B_MARKET_CP {
                return Err("Select a market");
            }
            let Button::Trade(trade) = Button::from_button(value) else { return Err("Invalid exchange") };
            let (_, affordable) = ee_hud::economy::exchange(world, me, trade).ok_or("Trade unavailable")?;
            let facts = EeScreensButtonFacts { affordable, ..Default::default() };
            if !buttons::available(buttons::command_test(Button::Trade(trade)), &facts, &[]) {
                return Err("Insufficient resources");
            }
            press(ButtonMessage::Exchange { trade, shift: queued })?
        }
        "upgrade" | "cancel-upgrade" => {
            let kind = ee_sim::game_ids::EEImprovementKind::from_id(value).ok_or("Unknown attribute")?;
            let offer = ee_hud::economy::upgrade(world, me, class, kind).ok_or("Cannot improve this class")?;
            let buy = order.kind == "upgrade";
            if buy && (!actor.complex.is_built || !offer.affordable) {
                return Err(if offer.maxed { "Upgrade limit reached" } else { "Cannot afford this improvement" });
            }
            if !buy && !offer.running && offer.waiting == 0 {
                return Err("Improvement already completed");
            }
            buttons::improvement(id, kind, buy)
        }
        "cast" => {
            let option = super::technology::choice(world, me, class, tech).ok_or("No such ability")?;
            let spell = option.spell.ok_or("No such ability")?;
            if !option.available || !actor.complex.is_built {
                return Err("Ability unavailable");
            }
            let test = buttons::tech_test(true, spell.cost);
            let facts = EeScreensButtonFacts {
                has_group: true,
                can_produce: option.available,
                calamity_cost: spell.cost,
                ..Default::default()
            };
            let selected = units
                .iter()
                .filter_map(|&key| {
                    let u = world.units().get_by_handle(Some(key))?;
                    let unit_type = u.unit.unit_class?;
                    Some(EeScreensButtonUnit {
                        present: true,
                        unit_type,
                        power: u.complex.power,
                        in_node: unit_type == class
                            || super::technology::choice(world, me, unit_type, tech).is_some_and(|c| c.available),
                        ..Default::default()
                    })
                })
                .collect::<Vec<_>>();
            if !buttons::available(test, &facts, &selected) {
                return Err("Not enough power");
            }
            let (victim, tile) = if spell.global {
                (-1, actor.rts.tile_xy.ok_or("Caster is off the map")?)
            } else if spell.unit {
                let victim = world.units().get_by_handle(target).ok_or("Choose a unit")?;
                (victim.rts.unit_id as i32, victim.rts.tile_xy.ok_or("Target is off the map")?)
            } else {
                (-1, at.map(|x| x as i32))
            };
            buttons::cast(id as i32, victim, tile, ee_sim::ids::TechnologyId::new(tech as i32))
        }
        // Older saved order journals use "delete" for whole-group deletion.
        "delete" | "delete-one" => Command::new(Kind::KillUnit, &[(order.kind == "delete").into()]),
        "formation" if value <= 7 => Command::new(Kind::ChangeFormation, &[value.into(), true.into()]),
        "behavior" if matches!(value, 0 | 1 | 2 | 5) => Command::new(Kind::SetUnitBehavior, &[value.into()]),
        "cancel-current" | "cancel-queued" => {
            let current = order.kind == "cancel-current";
            if current && actor.complex.current_research.is_none_or(|t| t.raw() as u32 != tech) {
                return Err("Production already completed");
            }
            Command::cancel(id, tech as i32, current, !current && queued)
        }
        "build" | "place" | "wall" | "gate" | "research" => {
            let option = super::technology::choice(world, me, class, tech).ok_or("Cannot produce that here")?;
            if !option.available
                || option.spell.is_some()
                || option.place != (order.kind != "research")
                || option.wall != (order.kind == "wall")
                || option.gate != (order.kind == "gate")
            {
                return Err("Technology unavailable");
            }
            if option.price.into_iter().enumerate().any(|(i, price)| price > player.saved.resource_caps[i + 2]) {
                return Err("Insufficient resources");
            }
            let tech = tech as i32;
            match order.kind.as_str() {
                "research" => Command::research(id, tech, queued),
                "wall" => Command::wall(at, order.end.ok_or("Choose the end of the wall")?, tech, me),
                "gate" if (1..=4).contains(&value) => Command::gate(at, tech, value as i32, me),
                "gate" => return Err("Invalid gate alignment"),
                // Earlier turn journals already store the top left tile.
                "build" => Command::build(at, 1, tech, queued.into()),
                _ => {
                    let size = world
                        .class(ee_sim::ids::ClassId::new(option.product))
                        .ok_or("Missing building")?
                        .fields
                        .tile_size;
                    Command::build(at, size.into(), tech, queued.into())
                }
            }
        }
        _ => return Err("Unknown order"),
    };
    Ok(command)
}

pub fn encode(
    world: &World,
    me: PlayerId,
    order: &Order,
    sequence: u8,
    catalog: &super::Civilizations,
) -> Result<Vec<Packet>, &'static str> {
    let slot = world.player(me).ok_or("Missing player")?.rts.slot;
    if order.kind == "civilization" {
        let choice = order.civilization.as_ref().ok_or("Missing civilization")?;
        return Ok(vec![Packet::civilization(world, me, choice, catalog)?]);
    }
    if order.kind == "cheat" {
        let [code, parameter] = order.cheat.ok_or("Missing cheat code")?;
        return Packet::player(slot, Command::new(Kind::CheatCode, &[code.into(), parameter.into()]), sequence);
    }
    if order.kind == "flare" {
        let [x, y] = order.at;
        let Some(map) = world.map() else { return Err("Missing map") };
        if ![x, y].iter().all(|v| v.is_finite() && *v >= 0. && *v < map.size() as f32)
            || map.tile(x as i64, y as i64).is_none()
        {
            return Err("Outside the map");
        }
        let command = Command::new(Kind::SendFlare, &[(x as i32).into(), (y as i32).into()]);
        return Packet::player(slot, command, sequence);
    }
    if matches!(order.kind.as_str(), "attack-all" | "attack-enemies") {
        let command =
            Command::new(Kind::AttackPlayers, &[(me.raw() as i32).into(), (order.kind == "attack-all").into()]);
        return Packet::player(slot, command, sequence);
    }
    if order.kind == "resign" {
        return Packet::player(slot, Command::new(Kind::Resign, &[]), sequence);
    }
    let mut select = Packet::new(slot, Kind::SelectTheseUnits, sequence);
    let mut active = Vec::new();
    for &id in &order.units {
        let Some(unit) = world.units().get_by_saved(SavedUnitId::new(id)) else { continue };
        let Some(key) = unit.key() else { continue };
        if unit.rts.player == Some(me)
            && unit.rts.is_valid
            && !unit.rts.is_queued_for_delete
            && unit.complex.is_commandable
            && unit.complex.container.is_none_or(|carrier| {
                ee_sim::world::UnitView::from_world_id(world, carrier).is_some_and(|u| {
                    u.valid()
                        && u.player_id() == Some(me)
                        && u.class().is_some_and(|c| c.unit_class().fields.is_air_base())
                })
            })
            && unit.unit.unit_class != Some(ee_data::known::unit::PATHPOINT)
            && !active.contains(&key)
        {
            select.list.extend(id.to_le_bytes());
            active.push(key);
        }
        if active.len() >= 200 {
            break;
        }
    }
    let command = resolve(world, me, &active, order)?;
    let fields = command.fixed_fields().ok_or("Invalid order fields")?;
    let packet = Packet { fields, ..Packet::new(slot, command.kind, sequence) };
    Ok(vec![select, packet])
}
