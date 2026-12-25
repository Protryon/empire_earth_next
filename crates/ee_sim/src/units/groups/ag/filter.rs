//! Which units of a group follow an order.

use super::*;

/// A filter scans through every member that can stay without a callback.
/// After a removal the next member occupies the removed index.
#[derive(Clone, Copy)]
pub(super) enum Filter {
    Attackers,
    Mobile,
    AroundUnit(SpreadTarget),
    Resource(Option<UnitHandle>),
    Tile { tile: (i32, i32), unload: bool },
    Calamity(CastOrder),
}

fn attacker(s: &EeUnitsAgUnit) -> bool {
    s.commandable != 0
        && s.hit_points > 0
        && s.is_built != 0
        && (s.attack != 0.0 || s.air_traffic_type != 0 || s.has_role(Role::CountsAsAttacker) || s.is_priest != 0)
}

pub(super) fn mobile(s: &EeUnitsAgUnit) -> bool {
    s.commandable != 0 && s.hit_points > 0 && (s.max_velocity != 0.0 || s.unit_type == known::unit::B_AIRPORT)
}

pub enum Departure {
    Remove,
    Split(UnitHandle, SplitRoute),
    /// A priest that cannot attack the target must be able to convert its complex unit.
    CheckRange {
        target: Option<UnitHandle>,
        player: Option<PlayerHandle>,
        convert: Option<Option<UnitHandle>>,
        slow: bool,
    },
    HoldAttacker,
}

pub struct FilterWalk {
    pub(in crate::units) group: crate::ids::GroupId,
    pub(super) filter: Filter,
    pub(super) index: u32,
    pub(super) target: Option<(Option<UnitHandle>, EeUnitsAgUnit)>,
    checking_range: bool,
}

impl FilterWalk {
    pub(in crate::units) fn next(
        &mut self,
        r: &impl AgRecords,
        groups: &mut SplitGroups,
    ) -> Option<(UnitHandle, Departure)> {
        // Resolve the live ID once, before any removal can replace it.
        // The later range checks and attack launch retain that same target.
        match self.filter {
            Filter::AroundUnit(target) => {
                self.target.get_or_insert_with(|| {
                    let unit = match target {
                        SpreadTarget::Handle(handle) => handle,
                        SpreadTarget::Live(id) => r.live_handle(id),
                    };
                    (unit, r.unit(unit))
                });
            }
            Filter::Resource(target) => {
                self.target.get_or_insert_with(|| (target, r.unit(target)));
            }
            Filter::Calamity(order) => {
                groups.cast.get_or_insert_with(|| r.cast_target(order));
            }
            _ => {}
        }
        loop {
            let count = r.group(self.group).count;
            while self.index < count {
                let Some((unit, s)) = r.member(self.group, self.index) else { break };
                let departure = match self.filter {
                    Filter::Attackers => (!attacker(&s)).then_some(Departure::Remove),
                    Filter::Mobile => (!mobile(&s)).then_some(Departure::Remove),
                    Filter::AroundUnit(_) if !self.checking_range => (!attacker(&s)).then_some(Departure::Remove),
                    Filter::AroundUnit(_) => {
                        let (target, t) = self.target.as_ref().expect("attack target");
                        if s.hit_points <= 0 {
                            Some(Departure::Remove)
                        } else {
                            let attacks = s.unit_type == known::unit::B_AIRPORT
                                || s.carrier()
                                || s.has_role(Role::StoresMissiles)
                                || r.can_attack_class(unit, t.class_obj);
                            let slow = s.range > s.line_of_sight;
                            if attacks && !slow {
                                None
                            } else if !attacks && s.is_priest == 0 {
                                Some(if slow { Departure::Remove } else { Departure::Split(unit, SplitRoute::Move) })
                            } else {
                                Some(Departure::CheckRange {
                                    target: *target,
                                    player: s.player,
                                    convert: (!attacks).then_some(t.complex),
                                    slow,
                                })
                            }
                        }
                    }
                    Filter::Calamity(order) => {
                        let (node, _) = groups.cast.expect("resolved cast order");
                        let casts = s.commandable != 0
                            && s.hit_points > 0
                            && s.has_special_attack != 0
                            && r.can_cast(unit, (order.class, node));
                        (!casts).then_some(Departure::HoldAttacker)
                    }
                    Filter::Resource(_) | Filter::Tile { .. } => {
                        let stays = if matches!(self.filter, Filter::Tile { unload: true, .. }) {
                            s.is_transport != 0 || s.paratrooper_bomber != 0
                        } else {
                            s.citizen()
                        };
                        if s.commandable != 0 && s.hit_points > 0 && stays {
                            None
                        } else if s.hit_points > 0 && s.max_velocity > 0. {
                            let route = if let Filter::Tile { tile, .. } = self.filter {
                                SplitRoute::Tile { tile, on_map: s.tile.is_some() }
                            } else {
                                self.target
                                    .as_ref()
                                    .filter(|(_, t)| t.family == known::family::ANIMAL)
                                    .map_or(SplitRoute::Move, |(_, t)| SplitRoute::Animal(t.class_obj))
                            };
                            Some(Departure::Split(unit, route))
                        } else {
                            Some(Departure::Remove)
                        }
                    }
                };
                if let Some(call) = departure {
                    return Some((unit, call));
                }
                self.index += 1;
            }
            match self.filter {
                Filter::AroundUnit(_) if !self.checking_range => {
                    self.checking_range = true;
                    self.index = 0;
                }
                Filter::AroundUnit(_) if groups.moving.is_some() => {
                    self.group = groups.moving.unwrap();
                    self.index = 0;
                    self.filter = Filter::Mobile;
                }
                _ => {
                    if let Filter::Resource(target) = self.filter {
                        if groups.moving.is_some() {
                            let t = r.unit(target);
                            groups.point = {
                                let (x, y) = t.tile_or_far();
                                [x as f32, y as f32]
                            };
                        }
                    }
                    if matches!(self.filter, Filter::Mobile) && count == 0 {
                        groups.moving = None;
                    }
                    return None;
                }
            }
        }
    }
}

pub(super) fn filter_members<H: AgHost + ?Sized>(
    h: &mut H,
    group: crate::ids::GroupId,
    filter: Filter,
    sim_world: &mut crate::World,
) -> SplitGroups {
    let mut groups = SplitGroups::new(group);
    let mut walk = FilterWalk { group, filter, index: 0, target: None, checking_range: false };
    while let Some((unit, call)) = h.next_departure(&mut walk, &mut groups, sim_world) {
        match call {
            Departure::Remove => {}
            Departure::Split(member, route) => h.join_split(&mut groups, member, route, sim_world),
            Departure::HoldAttacker => {
                h.join_split(&mut groups, unit, SplitRoute::Attacker, sim_world);
                h.dereference(unit, sim_world);
            }
            Departure::CheckRange { target, player, convert, slow } => {
                let able = convert.is_none_or(|complex| {
                    complex.is_some_and(|complex| h.can_priest_convert(unit, complex, sim_world))
                });
                if able && (!slow || h.seen_by(target, player, sim_world)) {
                    walk.index += 1;
                } else {
                    h.remove(walk.group, unit, sim_world);
                }
            }
        }
    }
    groups
}

pub fn keep_attackers<H: AgHost + ?Sized>(h: &mut H, g: crate::ids::GroupId, sim_world: &mut crate::World) {
    filter_members(h, g, Filter::Attackers, sim_world);
}

pub fn keep_mobile<H: AgHost + ?Sized>(h: &mut H, g: crate::ids::GroupId, sim_world: &mut crate::World) {
    filter_members(h, g, Filter::Mobile, sim_world);
}
