//! Interpret a player's click before submitting it to the simulation. Both
//! screen hosts use this code. Picking and visual effects stay with the screen.
use crate::game_ids::ResourceType;
use crate::ids::{ClassId, FamilyId, PlayerHandle, PlayerId, UnitClassHandle, UnitHandle};
use crate::message_ids::GameMessageKind;
use crate::unit_ids::{EEUnitCategory, UnitKinds};
use crate::world::{ClassView, UnitClass, UnitView};
use crate::World;
use ee_base::math::hull::trunc_long;
use ee_data::known;

mod selection;
pub use selection::Selection;

/// One member of a record message (`EEMRecordValue`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ActionValue {
    Int(i64),
    Float(f32),
    Point([f32; 2]),
}

impl From<bool> for ActionValue {
    fn from(v: bool) -> Self {
        Self::Int(v.into())
    }
}
impl From<i32> for ActionValue {
    fn from(v: i32) -> Self {
        Self::Int(v.into())
    }
}
impl From<u32> for ActionValue {
    fn from(v: u32) -> Self {
        Self::Int(v.into())
    }
}
impl From<f32> for ActionValue {
    fn from(v: f32) -> Self {
        Self::Float(v)
    }
}
impl From<[f32; 2]> for ActionValue {
    fn from(v: [f32; 2]) -> Self {
        Self::Point(v)
    }
}

/// The key modifiers (`kModifierShift`, `kModifierControl`).
pub const SHIFT: u32 = ee_base::lle_enums::ModifierState::Shift as u32;
pub const CONTROL: u32 = ee_base::lle_enums::ModifierState::Control as u32;

/// A right click: the world point, whether it may move the group, and how.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Click {
    pub at: [f32; 2],
    /// Without it the click only orders a target.
    pub moves: bool,
    pub modifiers: u32,
    pub rotating: bool,
    pub facing: f32,
    /// A forced move, whatever is under the mouse.
    pub force: bool,
}

impl Click {
    pub fn shift(&self) -> bool {
        self.modifiers & SHIFT != 0
    }
    pub fn control(&self) -> bool {
        self.modifiers & CONTROL != 0
    }
}

/// The selected group as the click found it.
#[derive(Clone, Copy)]
pub struct Group {
    pub size: usize,
    pub kinds: UnitKinds,
}

impl Group {
    pub fn has(&self, kind: UnitKinds) -> bool {
        self.kinds.has_any(kind)
    }
}

/// `EEMPathTo`: the group sent to a point.
#[derive(Clone, Copy)]
pub struct PathTo {
    pub facing: f32,
    pub at: [f32; 2],
    pub control: bool,
    pub rotating: bool,
    pub shift: bool,
    pub force: bool,
}

impl PathTo {
    /// The click's move, unforced and to another place.
    pub fn from_click(click: &Click, at: [f32; 2]) -> Self {
        Self {
            facing: click.facing,
            at,
            control: click.control(),
            rotating: click.rotating,
            shift: click.shift(),
            force: false,
        }
    }
}

/// Arguments in the game's record order, without any transport or screen state.
#[derive(Debug, Clone, PartialEq)]
pub struct Command {
    pub kind: GameMessageKind,
    pub values: Vec<ActionValue>,
}

impl Command {
    pub fn new(kind: GameMessageKind, values: &[ActionValue]) -> Self {
        Self { kind, values: values.to_vec() }
    }

    pub fn build(at: [f32; 2], size: i64, tech: i32, queued: u8) -> Self {
        let offset = (size.max(1) / 2) as f32;
        let point = at.map(|p| p - offset);
        Self::new(GameMessageKind::BuildUnit, &[point.into(), tech.into(), ActionValue::Int(queued.into())])
    }

    pub fn rally(at: [f32; 2], target: Option<u32>, actor: u32, queued: bool) -> Self {
        let target = target.map_or(ActionValue::Int(-1), Into::into);
        Self::new(GameMessageKind::SetRallyGoal, &[at.into(), target, actor.into(), queued.into()])
    }

    pub fn wall(start: [f32; 2], end: [f32; 2], tech: i32, player: PlayerId) -> Self {
        Self::new(GameMessageKind::BuildWall, &[start.into(), end.into(), tech.into(), u32::from(player.raw()).into()])
    }

    pub fn gate(at: [f32; 2], tech: i32, side: i32, player: PlayerId) -> Self {
        Self::new(GameMessageKind::BuildGate, &[at.into(), tech.into(), side.into(), u32::from(player.raw()).into()])
    }

    pub fn research(unit: u32, tech: i32, five: bool) -> Self {
        Self::new(GameMessageKind::ResearchTechnology, &[unit.into(), tech.into(), five.into()])
    }

    pub fn cancel(unit: u32, tech: i32, current: bool, five: bool) -> Self {
        Self::new(GameMessageKind::RemoveTechnology, &[unit.into(), tech.into(), current.into(), five.into()])
    }

    pub fn garrison(target: u32, first: u32) -> Self {
        Self::new(GameMessageKind::LoadGarrison, &[target.into(), first.into(), 0.into()])
    }

    pub fn unload(first: u32, [x, y]: [i32; 2]) -> Self {
        Self::new(GameMessageKind::UnloadTransport, &[first.into(), x.into(), y.into()])
    }

    pub fn attack(target: u32, queued: bool, convert: bool) -> Self {
        Self::new(GameMessageKind::AttackUnit, &[target.into(), queued.into(), convert.into()])
    }

    pub fn attack_ground([x, y]: [f32; 2]) -> Self {
        Self::new(GameMessageKind::AttackGround, &[x.into(), y.into()])
    }

    pub fn heal(unit: u32) -> Self {
        Self::new(GameMessageKind::HealUnit, &[unit.into()])
    }

    /// Use the same numeric conversions and field layout as the desktop sender.
    pub fn fixed_fields(&self) -> Option<[u8; crate::netmsg::records::EE_NETMSG_RECORD_BYTES]> {
        use crate::netmsg::records::{record_member, NumericValue, EE_NETMSG_RECORD_BYTES};
        let mut fields = [0; EE_NETMSG_RECORD_BYTES];
        for (i, &arg) in self.values.iter().enumerate() {
            let field = record_member(self.kind, i as u32 + 1)?;
            let value = match arg {
                ActionValue::Int(x) => NumericValue::Integer(x),
                ActionValue::Float(x) => NumericValue::Floats([x, 0., 0.]),
                ActionValue::Point([x, y]) => NumericValue::Floats([x, y, 0.]),
            };
            if !value.write(field, &mut fields) {
                return None;
            }
        }
        Some(fields)
    }

    pub fn path(to: PathTo) -> Self {
        Self::new(
            GameMessageKind::PathTo,
            &[
                to.facing.into(),
                to.at[0].into(),
                to.at[1].into(),
                (!to.control).into(),
                to.rotating.into(),
                to.shift.into(),
                to.force.into(),
            ],
        )
    }
}

pub enum Order {
    Send(Command),
    Move,
    Nothing,
}

fn unit_view(unit: UnitHandle, world: &World) -> Option<UnitView<'_>> {
    UnitView::from_world_handle(world, unit)
}

/// The complex unit of a unit; a complex unit's own one is itself.
fn complex_view(unit: UnitHandle, world: &World) -> Option<UnitView<'_>> {
    unit_view(unit, world)?.complex_unit()
}

fn class_view(unit: UnitHandle, world: &World) -> Option<ClassView<'_>> {
    unit_view(unit, world)?.class()
}

/// One fact of a unit's class (its zero for a unit that is gone).
fn of_class<R: Default>(unit: UnitHandle, world: &World, read: impl FnOnce(&UnitClass) -> R) -> R {
    class_view(unit, world).map(|class| read(class.unit_class())).unwrap_or_default()
}

/// Read-only questions asked by the target rules. Live units come from the
/// borrowed World. Recorded desktop input tests can supply each answer.
pub trait TargetHost {
    fn can_gather(&mut self, worker: UnitHandle, target: UnitHandle, world: &World) -> bool;
    fn can_heal(&mut self, healer: Option<UnitHandle>, patient: Option<UnitHandle>, world: &World) -> bool;
    fn category(&mut self, unit: UnitHandle, world: &World) -> Option<EEUnitCategory> {
        class_view(unit, world).map(|class| class.category())
    }
    fn class(&mut self, unit: UnitHandle, world: &World) -> Option<UnitClassHandle> {
        class_view(unit, world).map(|class| class.handle())
    }
    fn complex_unit(&mut self, unit: UnitHandle, world: &World) -> Option<UnitHandle> {
        unit_view(unit, world)?.complex_key()
    }
    fn family(&mut self, unit: UnitHandle, world: &World) -> FamilyId {
        class_view(unit, world).map(|class| class.family()).unwrap_or_default()
    }
    fn first_selected(&mut self, world: &World) -> Option<UnitHandle>;
    fn group_contains(&mut self, unit: Option<UnitHandle>, world: &World) -> bool;
    fn group_count_of(&mut self, category: EEUnitCategory, world: &World) -> usize;
    fn group_first_of(&mut self, category: EEUnitCategory, world: &World) -> Option<UnitHandle>;
    fn group_first_with(&mut self, kind: UnitKinds, world: &World) -> Option<UnitHandle>;
    fn group_size(&mut self, world: &World) -> usize;
    fn has_air_traffic(&mut self, unit: UnitHandle, world: &World) -> bool {
        of_class(unit, world, |class| class.fields.air_traffic_type != 0)
    }
    fn has_resource(&mut self, unit: UnitHandle, world: &World) -> bool {
        unit_view(unit, world).is_some_and(|unit| unit.resource_type() != ResourceType::NONE)
    }
    fn hit_points(&mut self, unit: UnitHandle, world: &World) -> i64 {
        unit_view(unit, world).map_or(0, |unit| unit.hit_points())
    }
    fn is_air_base(&mut self, unit: UnitHandle, world: &World) -> bool {
        of_class(unit, world, |class| class.fields.is_air_base())
    }
    fn is_animal(&mut self, unit: UnitHandle, world: &World) -> bool {
        of_class(unit, world, |class| class.fields.is_animal())
    }
    fn is_built(&mut self, unit: UnitHandle, world: &World) -> bool {
        complex_view(unit, world).is_some_and(|unit| unit.is_built())
    }
    fn is_complex_built(&mut self, unit: UnitHandle, world: &World) -> bool {
        unit_view(unit, world).is_some_and(|unit| unit.is_built())
    }
    fn is_drop_site(&mut self, unit: UnitHandle, world: &World) -> bool {
        of_class(unit, world, |class| class.fields.is_drop_site())
    }
    fn is_enemy(&mut self, player: PlayerId, world: &World) -> bool;
    fn is_land_building(&mut self, unit: UnitHandle, world: &World) -> bool {
        class_view(unit, world).is_some_and(|class| crate::units::cls_dispatch::is_land_building(class.category()))
    }
    fn is_medic(&mut self, unit: UnitHandle, world: &World) -> bool {
        of_class(unit, world, |class| class.fields.is_medic)
    }
    fn is_transport(&mut self, unit: UnitHandle, world: &World) -> bool {
        of_class(unit, world, |class| class.fields.is_transport())
    }
    fn location(&mut self, unit: UnitHandle, world: &World) -> [f32; 2] {
        let [x, y, _] = complex_view(unit, world).map_or([0.0; 3], |unit| unit.location());
        [x, y]
    }
    fn max_hit_points(&mut self, unit: UnitHandle, world: &World) -> i64 {
        unit_view(unit, world).and_then(|unit| unit.stats()).map_or(0, |stats| stats.max_hit_points())
    }
    fn may_gather(&mut self, _target: UnitHandle, _world: &World) -> bool {
        true
    }
    fn on_tile(&mut self, unit: UnitHandle, world: &World) -> bool {
        unit_view(unit, world).is_some_and(|unit| unit.has_tile_node())
    }
    fn only_drop_site(&mut self, farm: Option<UnitHandle>, world: &World) -> Option<u32>;
    fn resource_amount(&mut self, unit: UnitHandle, world: &World) -> i64 {
        unit_view(unit, world).map_or(0, |unit| unit.resource_amount())
    }
    fn unit_id(&mut self, unit: UnitHandle, world: &World) -> u32;
    fn unit_player(&mut self, unit: UnitHandle, world: &World) -> Option<PlayerHandle> {
        Some(unit_view(unit, world)?.player()?.key())
    }
    fn unit_player_id(&mut self, unit: UnitHandle, world: &World) -> PlayerId {
        unit_view(unit, world).and_then(|unit| unit.player()).map_or(PlayerId::GAIA, |owner| owner.player_id())
    }
    fn unit_tile_x(&mut self, unit: UnitHandle, world: &World) -> i32 {
        unit_view(unit, world).map_or(0, |unit| unit.tile_or_far().0 as i32)
    }
    fn unit_tile_y(&mut self, unit: UnitHandle, world: &World) -> i32 {
        unit_view(unit, world).map_or(0, |unit| unit.tile_or_far().1 as i32)
    }
    fn unit_type(&mut self, unit: UnitHandle, world: &World) -> ClassId {
        class_view(unit, world).map(|class| class.unit_type()).unwrap_or_default()
    }
    fn valid_tile(&mut self, at: [i32; 2], world: &World) -> bool;
    fn world_unit(&mut self, id: i32, world: &World) -> Option<UnitHandle>;
}

pub struct Targeting<H>(pub H);

impl<H: TargetHost> Targeting<H> {
    /// The unit's location for a move onto it: its complex unit's, else its tile's centre.
    fn unit_spot(&mut self, unit: UnitHandle, world: &World) -> [f32; 2] {
        if self.0.complex_unit(unit, world).is_some() {
            self.0.location(unit, world)
        } else {
            self.tile_center(unit, world)
        }
    }
    fn tile_center(&mut self, unit: UnitHandle, world: &World) -> [f32; 2] {
        let x = self.0.unit_tile_x(unit, world) as f32 + 0.5;
        let y = self.0.unit_tile_y(unit, world) as f32 + 0.5;
        [x, y]
    }

    /// `CreateLoadTransportMessage`: the group's transport of the category loads the group, or into the clicked
    /// transport of its class; `None` when nothing fits.
    fn load_transport(&mut self, category: EEUnitCategory, target_id: u32, world: &World) -> Option<Command> {
        let load = |transport: u32, into: ActionValue| {
            Some(Command::new(GameMessageKind::LoadTransport, &[transport.into(), into, 0.into()]))
        };
        let transport = self.0.group_first_of(category, world)?;
        let transport_id = self.0.unit_id(transport, world);
        if transport_id == target_id && self.0.is_complex_built(transport, world) {
            if self.0.group_size(world) > 1 {
                return load(transport_id, (-1).into());
            }
            return None;
        }
        if let Some(target) = self.0.world_unit(target_id as i32, world) {
            if self.0.class(target, world) == self.0.class(transport, world)
                && self.0.group_size(world) > 1
                && self.0.on_tile(target, world)
                && self.0.is_built(target, world)
            {
                return load(target_id, (-1).into());
            }
        }
        if self.0.is_complex_built(transport, world) {
            load(transport_id, target_id.into())
        } else {
            None
        }
    }

    /// The order onto a targetable unit (`Execute`'s middle).
    pub fn order_on(
        &mut self,
        target: UnitHandle,
        player: Option<PlayerHandle>,
        click: &Click,
        group: Group,
        can_drop: bool,
        world: &World,
    ) -> Order {
        let citizens = group.has(UnitKinds::CITIZEN);
        let shift = ActionValue::from(click.shift());
        let owner = self.0.unit_player(target, world);
        let id = self.0.unit_id(target, world);
        let target_id = ActionValue::from(id);
        let worker = self.0.group_first_with(UnitKinds::CITIZEN, world);
        let naval_worker = self.0.group_first_with(UnitKinds::NAVAL_CITIZEN, world);
        let gathers = worker.is_some_and(|worker| self.0.can_gather(worker, target, world))
            || naval_worker.is_some_and(|worker| self.0.can_gather(worker, target, world));
        if gathers {
            if !self.0.may_gather(target, world) {
                return Order::Move;
            }
            if owner != player {
                return self.order(GameMessageKind::GatherResource, &[target_id, shift]);
            }
            if self.needs_repair(target, citizens, world) {
                return self.order(GameMessageKind::RepairUnit, &[target_id, shift]);
            }
            if !self.0.is_land_building(target, world) {
                return Order::Nothing;
            }
            if self.0.group_size(world) > 1 && self.is_type(target, known::unit::B_FARM, world) {
                let farm = self.0.complex_unit(target, world);
                if let Some(site) = self.0.only_drop_site(farm, world) {
                    return self.order(GameMessageKind::SmartFarmers, &[site.into(), shift]);
                }
            }
            return self.order(GameMessageKind::GatherResource, &[target_id, shift]);
        }
        let owner_id = self.0.unit_player_id(target, world);
        if owner != player && self.0.is_enemy(owner_id, world) {
            return self.order_on_enemy(target, owner_id, target_id, click, citizens, can_drop, world);
        }
        if let Some(healer) = self.0.first_selected(world) {
            if self.0.is_medic(healer, world)
                && self.0.hit_points(target, world) > 0
                && self.0.on_tile(healer, world)
                && self.0.on_tile(target, world)
            {
                let healer = self.0.complex_unit(healer, world);
                let patient = self.0.complex_unit(target, world);
                if self.0.can_heal(healer, patient, world) {
                    return self.order(GameMessageKind::HealUnit, &[target_id]);
                }
            }
        }
        if owner != player {
            let at = self.unit_spot(target, world);
            return Order::Send(Command::path(PathTo::from_click(click, at)));
        }
        // the player's own unit
        if self.needs_repair(target, citizens, world) {
            return self.order(GameMessageKind::RepairUnit, &[target_id, shift]);
        }
        let unit_type = self.0.unit_type(target, world);
        if self.0.is_drop_site(target, world)
            || ((unit_type == known::unit::B_DOCK || self.is_type(target, known::unit::B_NAVY_YARD, world))
                && self.0.group_count_of(EEUnitCategory::kUnitCategoryAirplane, world) < group.size)
        {
            if !self.is_type(target, known::unit::B_GRANARY_IMPROVED, world)
                && !self.is_type(target, known::unit::B_GRANARY, world)
            {
                return self.order(GameMessageKind::DropoffResource, &[target_id]);
            }
            return self.order(GameMessageKind::SmartFarmers, &[target_id, shift]);
        }
        const TRANSPORTS: [(UnitKinds, EEUnitCategory); 5] = [
            (UnitKinds::HELICOPTER_TRANSPORT, EEUnitCategory::kUnitCategoryHelicopterTransport),
            (UnitKinds::LAND_TRANSPORT, EEUnitCategory::kUnitCategoryLandTransport),
            (UnitKinds::NAVAL_TRANSPORT, EEUnitCategory::kUnitCategoryNavalTransport),
            (UnitKinds::SPACE_TRANSPORT, EEUnitCategory::kUnitCategorySpaceTransport),
            (UnitKinds::FORTRESS, EEUnitCategory::kUnitCategoryFortress),
        ];
        if let Some(&(_, category)) = TRANSPORTS.iter().find(|(kind, _)| group.has(*kind)) {
            return self.load_transport(category, id, world).map_or(Order::Nothing, Order::Send);
        }
        if self.0.is_transport(target, world) && self.0.on_tile(target, world) && self.0.is_built(target, world) {
            return self.order(GameMessageKind::LoadTransport, &[target_id, (-1).into(), 0.into()]);
        }
        if self.is_type(target, known::unit::PATHPOINT, world) {
            return Order::Move;
        }
        if self.0.is_air_base(target, world) {
            return self.order(GameMessageKind::ReturnToBase, &[target_id, shift]);
        }
        let complex = self.0.complex_unit(target, world);
        if self.0.group_contains(complex, world) && click.moves {
            return Order::Move;
        }
        let mut at = self.unit_spot(target, world);
        if !self.0.valid_tile(at.map(trunc_long), world) {
            at = self.tile_center(target, world);
        }
        Order::Send(Command::path(PathTo::from_click(click, at)))
    }

    fn order(&mut self, kind: GameMessageKind, values: &[ActionValue]) -> Order {
        Order::Send(Command::new(kind, values))
    }

    /// A damaged land building for citizens.
    fn needs_repair(&mut self, unit: UnitHandle, citizens: bool, world: &World) -> bool {
        citizens
            && self.0.is_land_building(unit, world)
            && self.0.hit_points(unit, world) < self.0.max_hit_points(unit, world)
    }

    /// The order onto an enemy's unit: an animal of the wild gathered or hunted, anything alive attacked.
    #[allow(clippy::too_many_arguments)]
    fn order_on_enemy(
        &mut self,
        target: UnitHandle,
        owner_id: PlayerId,
        target_id: ActionValue,
        click: &Click,
        citizens: bool,
        can_drop: bool,
        world: &World,
    ) -> Order {
        let shift = ActionValue::from(click.shift());
        let animal = self.0.is_animal(target, world);
        if self.0.has_resource(target, world)
            && owner_id == PlayerId::GAIA
            && self.0.resource_amount(target, world) > 0
            && (!can_drop || !self.0.is_animal(target, world))
        {
            if citizens || animal {
                return self.order(GameMessageKind::GatherResource, &[target_id, shift]);
            }
            let Some(selected) = self.0.first_selected(world) else { return Order::Nothing };
            let unit_type = self.0.unit_type(selected, world);
            let category = self.0.category(selected, world);
            if unit_type == known::unit::B_AIRPORT
                || (matches!(
                    category,
                    Some(EEUnitCategory::kUnitCategoryNavalBuilding | EEUnitCategory::kUnitCategorySpaceBuilding)
                ) && self.0.has_air_traffic(selected, world)
                    && self.0.family(target, world) != known::family::FISH)
            {
                let selected_id = self.0.unit_id(selected, world);
                let rally = [click.at.into(), target_id, selected_id.into(), shift];
                return self.order(GameMessageKind::SetRallyGoal, &rally);
            }
        } else if self.0.hit_points(target, world) > 0 {
            return self.order(GameMessageKind::AttackUnit, &[target_id, shift, false.into()]);
        }
        Order::Send(Command::path(PathTo::from_click(click, click.at)))
    }
    fn is_type(&mut self, unit: UnitHandle, unit_type: ClassId, world: &World) -> bool {
        self.0.unit_type(unit, world) == unit_type
    }
}
