//! An effect's run: the button, the media, the conversions, the attributes and the rescaling.

use super::*;

pub(super) fn tag(name: &[u8; 4]) -> u32 {
    u32::from_le_bytes(*name)
}

pub(super) struct Ev<'a, H: EvHost + ?Sized> {
    pub(super) h: &'a mut H,
}

impl<'a, H: EvHost + ?Sized> Ev<'a, H> {
    /// EVUN observes the same unit state as the walk until a callback can mutate it.
    fn step(&mut self, state: EventUnit, applies: bool, value: i32) {
        if self.h.capturing() {
            self.h.unit_step(state, applies, value);
        }
    }

    /// `EEEvent::Trigger`.
    pub(super) fn trigger(
        &mut self,
        key: EventKey,
        mut actor: EventActor,
        first: (usize, Option<PreparedStep>),
        sim_world: &mut crate::World,
    ) -> i32 {
        let mut result = 0;
        // Fix the loop bound once but resolve subsequent slots after each callback.
        let (count, mut step) = first;
        for i in 0..count {
            if i != 0 {
                step = self.h.edit_event(|edit| edit.slot(&mut actor, key, i), sim_world).1;
            }
            if let Some(slot) = step.take() {
                result = self.run_effect(slot, key.id, &actor, sim_world);
            }
        }
        result
    }

    /// `EEEvent::RunEffect`: the EVRN record around the run.
    pub(super) fn run_effect(
        &mut self,
        slot: PreparedStep,
        id: TechnologyId,
        actor: &EventActor,
        sim_world: &mut crate::World,
    ) -> i32 {
        if !self.h.capturing() {
            return self.run_uncaptured(slot, id, actor, sim_world);
        }
        let mut r = self.h.record(tag(b"EVRN"));
        let EventStep { key, effect: e, enabled } = slot.step;
        r.u32(key);
        r.i32(e.map_or(-1, |e| e.kind));
        r.i32(e.map_or(-1, |e| e.attribute));
        r.i32(actor.player_index);
        r.i32(id.raw());
        r.i32(actor.unit_number);
        r.u32((if slot.context.loading { 1 } else { 0 }) | (if enabled { 2 } else { 0 }));
        let result = self.run_uncaptured(slot, id, actor, sim_world);
        r.i32(result as i32);
        self.h.commit(&r);
        result
    }

    fn run_uncaptured(
        &mut self,
        slot: PreparedStep,
        id: TechnologyId,
        actor: &EventActor,
        sim_world: &mut crate::World,
    ) -> i32 {
        let e = slot.step.effect.unwrap_or_default();
        let k = slot.step.key as i32;
        let p = slot.context.player;
        match slot.action {
            EventAction::Return(result) => result,
            EventAction::Attribute(targets) => self.attribute(k, &e, actor, p, targets, sim_world),
            EventAction::Prerequisite(target) => {
                self.h.prerequisite(target, id, sim_world);
                0
            }
            EventAction::Obsolete(target) => {
                self.h.obsolete(target, sim_world);
                0
            }
            EventAction::UnitModel(player, media) => self.unit_model(player, media, sim_world),
            EventAction::Research(target) => self.h.research(target, sim_world) as i32,
            EventAction::Button { player, asset, target } => self.button(player, asset, target, sim_world),
            EventAction::UnitSound(media, sound) => self.unit_sound(&e, media, sound, sim_world),
            EventAction::Convert => self.convert_replaced(k, &e, id, actor, sim_world),
        }
    }

    /// `SetEventButton`.
    pub(super) fn button(
        &mut self,
        p: PlayerHandle,
        button: ButtonHandle,
        target: Option<ClassMedia>,
        sim_world: &mut crate::World,
    ) -> i32 {
        if let Some(target) = target {
            let class = target.class.handle;
            if let Some(slot) = target.active {
                self.h.class_media(slot, MediaLink::Button(button), sim_world);
            }
            if !self.h.loading(sim_world) && Some(p) == self.h.current_player(sim_world) {
                let target = GroupClass { player: p, class };
                let mut groups = 0..20;
                while let Some(index) =
                    self.h.read_targets(|targets| targets.next_group(&mut groups, target), sim_world)
                {
                    self.h.refresh_group(index + 1, sim_world);
                }
            }
        }
        0
    }

    /// `SetEventUnitModel`.
    pub(super) fn unit_model(&mut self, p: PlayerHandle, media: EventMedia, sim_world: &mut crate::World) -> i32 {
        let EventMedia { target, upgrade, old_model: old, model: Some(model), scale } = media else { return 9 };
        let class = target.class.handle;
        if let Some(slot) = target.active {
            self.h.class_media(slot, MediaLink::Model(model), sim_world);
        }
        let mut walk = RosterWalk::Linked { player: p, previous: None };
        while let Some(progress) =
            self.h.read_targets(|targets| targets.next_model(&mut walk, class, upgrade), sim_world)
        {
            self.h.swap_graphic(progress, old, model, sim_world);
        }
        if let Some(scale) = scale {
            self.h.edit_event(|edit| edit.0.set_scale(p, upgrade, class, scale), sim_world);
        }
        0
    }

    /// `SetEventUnitSound`.
    fn unit_sound(
        &mut self,
        e: &EeScenarioEvEffect,
        media: EventMedia,
        sound: SoundObjectHandle,
        sim_world: &mut crate::World,
    ) -> i32 {
        use EETechEffectKind as Kind;
        let EventMedia { target, .. } = media;
        let slot = match e.kind() {
            Some(Kind::kTechEffectAcknowledgeSound) => SoundSlot::AcknowledgeFirst,
            Some(Kind::kTechEffectCreationSound) => SoundSlot::Creation,
            Some(Kind::kTechEffectDeathSound) => SoundSlot::Death,
            Some(Kind::kTechEffectSelectionSound) => SoundSlot::SelectionFirst,
            Some(Kind::kTechEffectAcknowledgeSound2) => SoundSlot::AcknowledgeSecond,
            Some(Kind::kTechEffectSelectionSound2) => SoundSlot::SelectionSecond,
            _ => return 0,
        };
        if let Some(upgrade) = target.active {
            self.h.class_media(upgrade, MediaLink::Sound(slot, sound), sim_world);
        }
        0
    }

    /// The conversion with the units that the player has in the place of others: into them, and from them too.
    fn convert_replaced(
        &mut self,
        k: i32,
        e: &EeScenarioEvEffect,
        id: TechnologyId,
        actor: &EventActor,
        sim_world: &mut crate::World,
    ) -> i32 {
        let published = self.h.published_player(actor.player_index, sim_world);
        let [to, from] = self.h.edit_event(
            |edit| {
                let player = edit.0.conversion_owner(actor.player_index, actor.player, published).flatten();
                [e.new_unit_class, e.unit_class].map(|unit| edit.0.replacement(player, unit))
            },
            sim_world,
        );
        // (a trait's own conversion names both)
        let to = to.or(e.new_unit_class);
        let result = self.convert(k, &EeScenarioEvEffect { new_unit_class: to, ..*e }, id, actor, sim_world);
        // (an effect of a single unit converts that unit, whatever its class)
        let Some(from) = from.filter(|&from| actor.unit.is_none() && Some(from) != to) else { return result };
        let also = EeScenarioEvEffect { unit_class: Some(from), new_unit_class: to, ..*e };
        if self.convert(k, &also, id, actor, sim_world) == 0 {
            0
        } else {
            result
        }
    }

    /// `ConvertEventUnits`.
    fn convert(
        &mut self,
        k: i32,
        e: &EeScenarioEvEffect,
        id: TechnologyId,
        actor: &EventActor,
        sim_world: &mut crate::World,
    ) -> i32 {
        let EventActor { player_index: index, unit, .. } = *actor;
        let published = self.h.published_player(index, sim_world);
        let to = e.new_unit_class.unwrap_or_default();
        let mut result = 0;
        // Source resolution and level copying form one edit. The queued
        // replacement may re-enter the event engine, so dispatch it afterwards.
        let Some(ConversionPlan { player: p, from, in_set, conversion, queued }) =
            self.h.edit_event(|edit| edit.conversion(e, actor, published, id), sim_world)
        else {
            return 3;
        };
        let units = if let Some((from_class, technology)) = queued {
            if let Some(player) = p {
                self.h.replace_queued(player, from_class, technology, sim_world);
            }
            self.h.units_of_type(from, index, sim_world)
        } else {
            unit.into_iter().collect()
        };
        if !units.is_empty() {
            let mut walk = ConversionWalk {
                start: Some(((p, from), to, conversion)),
                class: None,
                restore: None,
                units: units.into_iter(),
            };
            let mut new = None;
            while let Some((u, state)) = walk.next(self.h, sim_world) {
                let step = effects::conversion_unit(&state.view);
                if step == 0 {
                    self.step(state, false, 0);
                    continue;
                }
                let replace = step == 2;
                self.step(state, replace, new.is_some() as i32);
                if replace {
                    new = self.h.replace_unit(
                        crate::units::uu_body::Replacement {
                            unit: Some(u),
                            player: i64::from(index as u32),
                            class: walk.class,
                        },
                        sim_world,
                    );
                }
                if conversion.set_behavior && new.is_some() {
                    walk.restore = new;
                }
            }
        } else {
            result = 3;
        }
        let flags = (if unit.is_some() { 1 } else { 0 })
            | (if in_set { 2 } else { 0 })
            | (if result == 3 { 4 } else { 0 })
            | (if effects::is_conscription(id) { 8 } else { 0 });
        self.h.unit_walk(WalkRecord::Conversion { effect: k, from, flags, to });
        result
    }

    /// Follow current links, then pending slots. The EVHP callback precedes
    /// EVUN, which samples fresh state before the actual unit mutation.
    pub(super) fn rescale_units(
        &mut self,
        player: PlayerHandle,
        change: Rescale,
        capture: bool,
        effect: i32,
        sim_world: &mut crate::World,
    ) {
        let Rescale { flight, unit_type, old, new } = change;
        for pending in [false, true] {
            let mut roster = if pending {
                RosterWalk::Pending { player, index: 0 }
            } else {
                RosterWalk::Linked { player, previous: None }
            };
            let walk = if flight {
                EeTechUnitWalk::FlightTime
            } else if pending {
                EeTechUnitWalk::PendingHitPoints
            } else {
                EeTechUnitWalk::HitPoints
            };
            loop {
                let record_steps = self.h.capturing();
                let next = self.h.read_targets(
                    |targets| targets.next_rescale(&mut roster, walk, change, record_steps, capture),
                    sim_world,
                );
                let Some((TargetUnit { handle, mut state }, step)) = next else { break };
                if !step.rescaled {
                    self.step(state, false, 0);
                    continue;
                }
                if capture {
                    let value = if flight { state.view.flight_time } else { state.view.hit_points };
                    self.h.rescale(i32::from(flight), state.id, value, old, new, step.amount);
                    state = self.h.read_targets(|targets| targets.state(handle), sim_world);
                }
                self.step(state, step.applies, step.value);
                if step.applies && flight {
                    self.h.set_flight(handle, step.value, sim_world);
                } else if step.applies {
                    self.h.set_hit_points(handle, step.value, sim_world);
                }
            }
            self.h.unit_walk(WalkRecord::Rescale { effect, flight, pending, unit_type, old, new });
        }
    }

    fn capture_player(&mut self, call: &mut Record, player: Option<PlayerHandle>, sim_world: &mut crate::World) {
        match player {
            None => call.i32(-1),
            Some(player) => self.h.edit_event(|edit| edit.capture_player(call, player), sim_world),
        }
    }

    /// `ApplyEventAttribute` with its EVAT records.
    pub(super) fn attribute(
        &mut self,
        k: i32,
        e: &EeScenarioEvEffect,
        actor: &EventActor,
        p: Option<PlayerHandle>,
        targets: AttributeTargets,
        sim_world: &mut crate::World,
    ) -> i32 {
        let index = actor.player_index;
        let mut result: i32 = 0;
        let capture = self.h.capturing();
        let mut call = self.h.record(tag(b"EVAT"));
        if capture {
            call.u32(0);
            call.i32(k as i32);
            call.i32(e.attribute);
            call.i32(index as i32);
        }
        let values = EeTechEffectValues { value: e.value, offset: e.offset, factor: e.factor };
        let classes = match targets {
            AttributeTargets::Player(player, op) => {
                self.h.edit_event(
                    |edit| edit.player_attribute(player, op, &values, capture.then_some(&mut call)),
                    sim_world,
                );
                if capture {
                    self.h.commit(&call);
                }
                return 0;
            }
            AttributeTargets::Classes(classes) => classes,
        };
        if capture {
            self.capture_player(&mut call, p, sim_world);
        }
        if let Some(p) = p {
            for &class in &classes {
                let mut rec = self.h.record(tag(b"EVAT"));
                let follow = self.h.edit_event(
                    |edit| {
                        apply_class(
                            edit.0,
                            ClassTargetInput { class, player: p, effect: e, key: k },
                            &values,
                            &mut result,
                            capture.then_some(&mut rec),
                        )
                    },
                    sim_world,
                );
                if let Some((upgrade, unit_type, work)) = follow {
                    match work {
                        UnitWork::Sight(base) => {
                            self.refresh_units(Some(p), unit_type, k, Refresh::Sight(false), sim_world);
                            self.h.edit_event(|edit| edit.sight(upgrade, base, &values), sim_world);
                            self.refresh_units(Some(p), unit_type, k, Refresh::Sight(true), sim_world);
                        }
                        UnitWork::Rescale { flight, old, new } => {
                            if !self.h.loading(sim_world) {
                                let change = Rescale { flight, unit_type, old, new };
                                self.rescale_units(p, change, capture, k, sim_world);
                            }
                        }
                        UnitWork::Area => {
                            if !self.h.loading(sim_world) {
                                let player =
                                    actor.player.or_else(|| self.h.published_player(index, sim_world).flatten());
                                self.refresh_units(player, unit_type, k, Refresh::Area, sim_world);
                            }
                        }
                    }
                    if capture {
                        rec.i32(result);
                        self.h.edit_event(|edit| capture_upgrade(edit.0, &mut rec, upgrade), sim_world);
                    }
                }
                if capture {
                    self.h.commit(&rec);
                }
            }
        } else {
            result = 9;
        }
        if capture {
            call.u32(classes.len() as u32);
            call.i32(result as i32);
            self.capture_player(&mut call, p, sim_world);
            self.h.commit(&call);
        }
        result
    }

    fn refresh_units(
        &mut self,
        player: Option<PlayerHandle>,
        unit_type: ClassId,
        effect: i32,
        refresh: Refresh,
        sim_world: &mut crate::World,
    ) {
        let mut walk = RosterWalk::Snapshot { player, handles: None };
        loop {
            let record_steps = self.h.capturing();
            let next = self
                .h
                .read_targets(|targets| targets.next_refresh(&mut walk, refresh, unit_type, record_steps), sim_world);
            let Some((TargetUnit { handle, state }, applies)) = next else { break };
            let complex = state.complex;
            self.step(state, applies, 0);
            if applies {
                match refresh {
                    Refresh::Sight(enabled) => self.h.sight(handle, enabled, sim_world),
                    Refresh::Area => {
                        if let Some(complex) = complex {
                            self.h.make_area_effects(complex, sim_world);
                        }
                    }
                }
            }
        }
        self.h.unit_walk(match refresh {
            Refresh::Sight(enabled) => WalkRecord::Sight { effect, unit_type, enabled },
            Refresh::Area => WalkRecord::Area { effect, unit_type },
        });
    }
}

#[derive(Clone, Copy)]
pub(super) enum Refresh {
    Sight(bool),
    Area,
}

/// Work that can re-enter the simulation. Release all record borrows first.
pub(super) enum UnitWork {
    Sight(f32),
    Rescale { flight: bool, old: u32, new: i32 },
    Area,
}

pub(super) struct ClassTargetInput<'a> {
    pub(super) class: Option<UnitClassHandle>,
    pub(super) player: PlayerHandle,
    pub(super) effect: &'a EeScenarioEvEffect,
    pub(super) key: i32,
}

fn capture_upgrade(records: &mut impl EventEdits, r: &mut Record, upgrade: Option<StatsHandle>) {
    if upgrade.is_none() {
        r.u32(0);
    } else if let Some(u) = records.fields(upgrade) {
        r.bytes(&upgrade_bytes(u));
    }
}

/// Class fields, upgrade slot and before/after snapshots belong to one
/// generation. Only a gameplay walk defers the final snapshot.
pub(super) fn apply_class(
    records: &mut impl EventEdits,
    input: ClassTargetInput<'_>,
    v: &EeTechEffectValues,
    result: &mut i32,
    mut capture: Option<&mut Record>,
) -> Option<(Option<StatsHandle>, ClassId, UnitWork)> {
    let ClassTargetInput { class, player, effect: e, key } = input;
    let (cf, upgrade) = records.class_data(player, class);
    if let Some(r) = capture.as_deref_mut() {
        r.u32(1);
        r.i32(key);
        r.i32(i32::from(cf.unit_type.raw()));
        capture_upgrade(records, r, upgrade);
    }
    let op = effects::attribute(e.attribute);
    let i = op.index as usize;
    let follow = |work| Some((upgrade, cf.unit_type, work));
    use EeTechAttributeOp::*;
    match op.op {
        LineOfSight => return follow(UnitWork::Sight(cf.line_of_sight)),
        MaxHitPoints => {
            let (old, new) = records.change_max_hp(upgrade, cf.hit_points, v);
            if old != 0 {
                return follow(UnitWork::Rescale { flight: false, old, new });
            }
        }
        AreaEffectTemplate => {
            *result = 0;
            if class.is_some() {
                if let Some(u) = records.fields(upgrade) {
                    u.area_effect_templates[0] = e.area_effect as i32;
                }
                return follow(UnitWork::Area);
            }
        }
        Terrain => {
            let terrain = TerrainType::new(e.terrain_type);
            if effects::terrain_type_valid(terrain) {
                if let Some(u) = records.fields(upgrade) {
                    u.terrain_mask = effects::terrain_mask(u.terrain_mask, terrain, e.value != 0.);
                }
                // The set may alias the direct target. Its stricter comparison runs last.
                for unit_type in records.unit_types_in_set(e.unit_set as u32) {
                    let slot = records.class_upgrade(ClassTarget { player, unit_type });
                    if let Some(u) = records.fields(slot) {
                        u.terrain_mask = effects::terrain_mask(u.terrain_mask, terrain, e.value == 1.);
                    }
                }
            }
        }
        Name => records.set_name(upgrade, e.value),
        Unknown | PopulationBonus | TributeFee | PlayerFlag => *result = 9,
        Nothing => {}
        op => {
            if let Some(u) = records.fields(upgrade) {
                match op {
                    Attack => u.attack = effects::apply_f32(cf.attack as f32, u.attack, v),
                    ReloadTime => {
                        u.reload_time = effects::apply_i32(cf.reload_time as i32, u.reload_time as i32, v) as i32
                    }
                    Range => {
                        let range = effects::apply_f32(cf.range, u.range, v);
                        records.set_range(upgrade, range);
                    }
                    AreaEffect => u.area_effect = effects::apply_f32(cf.area_effect, u.area_effect, v),
                    MaxVelocity => {
                        let velocity = effects::apply_f32(cf.max_velocity, u.max_velocity, v);
                        records.set_velocity(upgrade, velocity);
                    }
                    FlightTime => {
                        let old = u.flight_time as u32;
                        let new = effects::apply_i32(cf.flight_time as i32, u.flight_time as i32, v);
                        u.flight_time = new;
                        if old != 0 {
                            return follow(UnitWork::Rescale { flight: true, old, new });
                        }
                    }
                    Leadership => u.leadership = effects::apply_f32(cf.leadership as f32, u.leadership, v),
                    Armor => u.armor[i] = effects::apply_f32(cf.armor[i] as f32, u.armor[i], v),
                    GatherTime => {
                        u.gather_times[i] = effects::gather_time(u.gather_times[i] as i32, cf.gather_times[i] as i32, v)
                    }
                    ConvertsPriests => u.converts_priests = true,
                    ConvertsBuildings => u.converts_buildings = true,
                    PowerRegeneration => {
                        u.power_regeneration =
                            effects::apply_i32(cf.power_regeneration as i32, u.power_regeneration as i32, v)
                    }
                    Regeneration => {
                        u.regeneration = effects::apply_i32(cf.regeneration as i32, u.regeneration as i32, v)
                    }
                    Power => u.power = effects::apply_i32(cf.power as i32, u.power as i32, v),
                    _ => unreachable!("handled before borrowing upgrade"),
                }
            }
        }
    }
    if let Some(r) = capture {
        r.i32(*result);
        capture_upgrade(records, r, upgrade);
    }
    None
}
