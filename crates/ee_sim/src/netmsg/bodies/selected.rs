//! The orders to the units selected.

use super::*;

/// These orders only change fields. Neither can change selection
/// membership or call back into the game. AI and network orders share this walk.
#[derive(Clone, Copy)]
pub(super) enum SelectionEdit {
    RallyTimer { queue: usize },
    Gate { locked: bool },
    Behavior { index: i64 },
}

impl SelectionEdit {
    pub(super) fn decode(record: &Record<'_>) -> Option<Self> {
        match record.message_type {
            Kind::IncrementRallyTimer => Some(Self::RallyTimer { queue: usize::from(record.u8(1)) }),
            Kind::LockUnlock => Some(Self::Gate { locked: record.bool(1) }),
            Kind::SetUnitBehavior => Some(Self::Behavior { index: i64::from(record.i32(1)) }),
            _ => None,
        }
    }

    pub(super) fn apply_in(self, world: &mut crate::World, group: Option<GroupId>) {
        let count = View(world).group_count(group);
        if matches!(self, Self::Gate { .. }) && View(world).group_unit(group, 0).is_none() {
            return;
        }
        for i in 0..count {
            let unit = View(world).group_unit(group, i);
            match self {
                Self::RallyTimer { queue } => {
                    if let Some(airport) = unit.filter(|_| View(world).unit_type(unit) == known::unit::B_AIRPORT) {
                        crate::units::goals::extend_rally_timer(world, airport, queue);
                    }
                }
                Self::Gate { locked } => crate::units::uc_rest::set_gate_lock(world, unit, locked),
                Self::Behavior { index } => {
                    let changeable = world
                        .units()
                        .get_by_handle(unit)
                        .and_then(|u| world.class(u.unit.unit_class?))
                        .is_some_and(|class| class.fields.can_change_behavior);
                    if changeable {
                        let behavior = crate::world::unit_fields::behavior_id_from_index(world, index as usize);
                        world.units_mut().get_by_handle_mut(unit).expect("selected unit").complex.behavior = behavior;
                    }
                }
            }
        }
    }
}

/// Keep the original selection length, but resolve each member after
/// the previous action. A single-unit order never searches the group.
pub(in crate::netmsg) struct SelectedOrders {
    pub player: Option<PlayerHandle>,
    pub(super) group: Option<GroupId>,
    pub(super) members: std::ops::Range<u32>,
    pub(super) order: SelectionOrder,
}

pub(super) enum SelectionOrder {
    Kill,
    Pack { pack: bool, id: PlayerId, map: PlacementMap },
    Research { kind: ClassId, change: Research },
    Single,
}

#[derive(Clone, Copy)]
pub(crate) enum Research {
    Toggle,
    Remove { technology: TechnologyId, count: u8 },
}

pub(in crate::netmsg) enum SelectedAction {
    Delete(UnitHandle, Option<DeleteRefund>),
    Replace(Replacement, bool),
    NoRoom,
    Research(UnitHandle, Research),
}

pub(in crate::netmsg) enum SelectedInput {
    Kill { single: bool },
    Pack(bool),
    Research { unit: u32, change: Research },
}

impl SelectedInput {
    pub(in crate::netmsg) fn decode(m: &Record<'_>) -> Option<Self> {
        Some(match m.message_type {
            Kind::KillUnit => Self::Kill { single: m.u8(1) == 0 },
            Kind::PackUnpack => Self::Pack(m.bool(1)),
            Kind::RemoveTechnology => {
                let change = if m.bool(3) && !m.bool(4) {
                    Research::Toggle
                } else {
                    Research::Remove { technology: m.technology(2), count: if m.bool(4) { 5 } else { 1 } }
                };
                Self::Research { unit: m.u32(1), change }
            }
            _ => return None,
        })
    }
}

impl SelectedOrders {
    /// Validate the clicked unit, selection and first actionable member
    /// under the same view.
    pub(in crate::netmsg) fn start(
        v: &mut dyn Simulation,
        input: SelectedInput,
        (player, group): (Option<PlayerHandle>, Option<GroupId>),
        map: PlacementMap,
    ) -> Option<(Self, Option<SelectedAction>)> {
        let single =
            |action| Some((Self { player, group, members: 0..0, order: SelectionOrder::Single }, Some(action)));
        let order = match input {
            SelectedInput::Kill { single: only_first } => {
                group?;
                if only_first {
                    let u = v.group_unit(group, 0);
                    let unit = u?;
                    if !v.is_complex(u) || !alive_or_path_point(v, u) || !v.can_delete(u) {
                        return None;
                    }
                    return single(SelectedAction::Delete(unit, delete_quote(v, u)));
                }
                SelectionOrder::Kill
            }
            SelectedInput::Pack(pack) => {
                v.group_unit(group, 0)?;
                SelectionOrder::Pack { pack, id: v.player_id(player), map }
            }
            SelectedInput::Research { unit, change } => SelectionOrder::Research { kind: v.living_type(unit)?, change },
        };
        let mut orders = Self { player, group, members: 0..v.group_count(group), order };
        let action = orders.next(v);
        Some((orders, action))
    }

    pub(in crate::netmsg) fn pending(&self) -> bool {
        !self.members.is_empty()
    }
    pub(in crate::netmsg) fn next(&mut self, v: &mut dyn Simulation) -> Option<SelectedAction> {
        for i in self.members.by_ref() {
            let u = v.group_unit(self.group, i);
            match self.order {
                SelectionOrder::Kill if alive_or_path_point(v, u) && v.can_delete(u) => {
                    return Some(SelectedAction::Delete(u?, delete_quote(v, u)))
                }
                SelectionOrder::Pack { pack, id, map } => {
                    if v.hp(u) <= 0 || v.packed(u) == pack {
                        continue;
                    }
                    let class = v.packed_class(u);
                    if class.is_none() {
                        continue;
                    }
                    let request = Replacement { unit: u, player: RecordedPlayer::from(id), class };
                    if !pack && !v.can_unpack(self.player, &request, map) {
                        return Some(SelectedAction::NoRoom);
                    }
                    return Some(SelectedAction::Replace(request, pack));
                }
                SelectionOrder::Research { kind, change } => {
                    let c = v.complex(u);
                    if let Some(c) = c.filter(|_| v.hp(u) > 0 && v.unit_type(u) == kind) {
                        return Some(SelectedAction::Research(c, change));
                    }
                }
                _ => {}
            }
        }
        None
    }
}
