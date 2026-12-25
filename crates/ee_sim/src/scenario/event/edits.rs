//! What an effect changes in the world.

use super::*;

#[derive(Clone, Copy)]
pub(super) struct EventKey {
    pub(super) event: i32,
    pub(super) id: TechnologyId,
}

pub(super) struct ConversionPlan {
    pub(super) player: Option<PlayerHandle>,
    pub(super) from: ClassId,
    pub(super) in_set: bool,
    pub(super) conversion: effects::EeTechConversion,
    pub(super) queued: Option<(Option<UnitClassHandle>, Option<TechnologyId>)>,
}

/// One event operation on borrowed tables. Only owned results and capture
/// bytes leave the operation. Later slots must resolve their targets again.
pub struct EventMutation<'a, R>(pub(super) &'a mut R);

impl<'a, R: EventRoster + EventEdits> EventMutation<'a, R> {
    pub(in crate::scenario) fn new(records: &'a mut R) -> Self {
        Self(records)
    }

    pub(super) fn slot(self, actor: &mut EventActor, key: EventKey, index: usize) -> (usize, Option<PreparedStep>) {
        actor.begin_slot(self.0, key, index)
    }

    pub(super) fn conversion(
        self,
        e: &EeScenarioEvEffect,
        actor: &EventActor,
        published: Option<Option<PlayerHandle>>,
        id: TechnologyId,
    ) -> Option<ConversionPlan> {
        let records = self.0;
        let p = records.conversion_owner(actor.player_index, actor.player, published)?;
        let unit = actor.unit;
        let to = e.new_unit_class.unwrap_or_default();

        let source = p.filter(|_| unit.is_some()).and_then(|p| {
            records.conversion_source(p, ConversionSource { technology: id, unit, set: e.unit_set as u32 })
        });
        let (from, in_set) = source.unwrap_or((e.unit_class.unwrap_or_default(), false));
        let conversion = effects::conversion(unit.is_some(), in_set, true, id);
        // Without a player there are no levels to copy, but the units still convert.
        let queued = (!conversion.single).then(|| {
            p.map_or((None, Some(TechnologyId::of_epoch(0))), |player| {
                records.convert_levels(ClassTarget { player, unit_type: from }, to)
            })
        });

        Some(ConversionPlan { player: p, from, in_set, conversion, queued })
    }

    pub(super) fn sight(self, upgrade: Option<StatsHandle>, base: f32, values: &EeTechEffectValues) {
        if let Some(u) = self.0.fields(upgrade) {
            u.line_of_sight = effects::apply_f32(base, u.line_of_sight, values);
        }
    }

    /// `EETechCapturePlayer`.
    pub(super) fn capture_player(self, r: &mut Record, p: PlayerHandle) {
        let records = self.0;
        let id = records.player_number(p);
        Self::player_block(r, id, records.player_fields(p).as_deref());
    }

    /// Writes only to this local record. The host receives it after all borrows end.
    fn player_block(r: &mut Record, id: u32, fields: Option<&EeUnitsPlayerFields>) {
        r.i32(id as i32);
        r.i32(fields.map_or(0, |f| f.population_limit_bonus));
        r.f32(fields.map_or(0., |f| f.tribute_fee));
        r.u32(fields.map_or(0, |f| f.bb44 as u32));
    }

    /// The player-only attributes run no callbacks, so both EVAT snapshots
    /// describe exactly one edit to a single player record.
    pub(super) fn player_attribute(
        self,
        player: PlayerHandle,
        op: EeTechAttributeOp,
        values: &EeTechEffectValues,
        mut capture: Option<&mut Record>,
    ) {
        let records = self.0;
        let id = if capture.is_some() { records.player_number(player) } else { 0 };
        let mut fields = records.player_fields(player);
        if let Some(call) = capture.as_deref_mut() {
            Self::player_block(call, id, fields.as_deref());
        }
        if let Some(pf) = fields.as_deref_mut() {
            match op {
                EeTechAttributeOp::PopulationBonus => {
                    pf.population_limit_bonus = effects::population_bonus(pf.population_limit_bonus, values);
                }
                EeTechAttributeOp::TributeFee => pf.tribute_fee = values.factor,
                EeTechAttributeOp::PlayerFlag => pf.bb44 = true,
                _ => unreachable!("player attribute"),
            }
        }
        if let Some(call) = capture {
            call.u32(0);
            call.i32(0);
            Self::player_block(call, id, fields.as_deref());
        }
    }
}

/// Playback and capture share the same effect ordering.
pub trait EvHost: EventEffects {
    type Records: EventEdits + EventRoster;
    fn read_targets<R>(
        &mut self,
        read: impl FnOnce(EventTargets<'_, Self::Records>) -> R,
        sim_world: &crate::World,
    ) -> R;
    fn edit_event<R>(
        &mut self,
        edit: impl FnOnce(EventMutation<'_, Self::Records>) -> R,
        sim_world: &mut crate::World,
    ) -> R;
    /// `EESimCaptureRecord::Active()`.
    fn capturing(&mut self) -> bool;
    fn record(&self, tag: u32) -> Record;
    /// A record committed.
    fn commit(&mut self, record: &Record);
    /// EVUN: one unit of a walk (`UnitSteps::push`: dropped when not capturing).
    fn unit_step(&mut self, unit: EventUnit, applies: bool, value: i32);
    /// EVUN: the walk's record (`UnitSteps::commit`).
    fn unit_walk(&mut self, record: WalkRecord);
    /// EVHP (`capture_rescale`).
    fn rescale(&mut self, what: i32, unit: u32, value: i32, old: u32, new: i32, amount: f32);
    /// `ee_units_uu_player_units_of_type(unit_type, index)` into an empty list.
    fn units_of_type(&mut self, unit_type: ClassId, index: i32, sim_world: &crate::World) -> Vec<UnitHandle>;
}

/// Scenario edits share one borrow of the upgrade, player, class and
/// unit-set tables. Effects that invoke gameplay code finish this borrow first.
pub trait EventEdits {
    fn sound_handle(&self, index: i32) -> Option<SoundObjectHandle>;
    fn queue_sound(&mut self, sound: SoundObjectHandle);
    /// Changes the button of a technology. Answers the class it makes, as the player has it.
    fn set_button(&mut self, node: TechNodeId, player: PlayerHandle, index: u32) -> Option<ClassMedia>;
    fn set_tree_media(&mut self, player: PlayerHandle, media: i32);
    fn conversion_source(&self, player: PlayerHandle, source: ConversionSource) -> Option<(ClassId, bool)>;
    fn player_number(&self, player: PlayerHandle) -> u32;
    fn class_data(
        &mut self,
        player: PlayerHandle,
        class: Option<UnitClassHandle>,
    ) -> (EeUnitsUnitClassFields, Option<StatsHandle>);
    fn change_max_hp(&mut self, upgrade: Option<StatsHandle>, base: i32, values: &EeTechEffectValues) -> (u32, i32);
    fn player_fields(&mut self, player: PlayerHandle) -> Option<&mut EeUnitsPlayerFields>;
    fn convert_levels(&mut self, source: ClassTarget, to: ClassId) -> (Option<UnitClassHandle>, Option<TechnologyId>);
    fn advance_conversion(&mut self, walk: &mut ConversionWalk) -> Option<(UnitHandle, EventUnit)>;
    fn fields(&mut self, upgrade: Option<StatsHandle>) -> Option<&mut EeUnitsUnitClassUpgradeFields>;
    fn class_upgrade(&mut self, target: ClassTarget) -> Option<StatsHandle>;
    fn unit_types_in_set(&mut self, set: u32) -> Vec<ClassId>;
    fn set_name(&mut self, upgrade: Option<StatsHandle>, resource: f32);
    fn set_range(&mut self, upgrade: Option<StatsHandle>, value: f32);
    fn set_velocity(&mut self, upgrade: Option<StatsHandle>, value: f32);
    /// The size a player's units of a class are drawn at.
    fn set_scale(&mut self, _player: PlayerHandle, _upgrade: StatsHandle, _class: UnitClassHandle, _scale: f32) {}
}

impl ClassTarget {
    pub(in crate::scenario) fn upgrade_in(self, world: &crate::World) -> Option<StatsHandle> {
        let index = self.unit_type.index();
        if index >= world.unit_classes().len() {
            return None;
        }
        *world.player_by_handle(self.player)?.objects.upgrades.get(index)?
    }
}

impl EventEdits for crate::World {
    fn sound_handle(&self, index: i32) -> Option<SoundObjectHandle> {
        if self.native_restore {
            return None;
        }
        self.shared.sounds.handle(index as u32)
    }
    fn queue_sound(&mut self, sound: SoundObjectHandle) {
        self.scenario_sound(sound);
    }
    fn set_button(&mut self, node: TechNodeId, player: PlayerHandle, index: u32) -> Option<ClassMedia> {
        let button = i32::try_from(index).ok().and_then(|index| ButtonHandle::from_index(&self.data, index));
        self.tech_mut().fields_mut(node).button = button;
        let made = self.tech().node_data(node).expect("live node data").fields.unit_class?;
        self.class(made).map(|class| ClassMedia::read(self, player, class.into()))
    }
    fn set_tree_media(&mut self, player: PlayerHandle, media: i32) {
        let tree = self
            .player_id_of_addr(player)
            .and_then(|slot| self.player(slot))
            .and_then(|p| p.objects.technologies)
            .expect("live tech tree");
        self.tech_mut().tree_fields_mut(tree).media_id = media;
    }
    fn conversion_source(&self, player: PlayerHandle, source: ConversionSource) -> Option<(ClassId, bool)> {
        source.read(self, Some(player))
    }
    fn player_number(&self, player: PlayerHandle) -> u32 {
        self.player_by_handle(player).map_or(0, |p| p.raw_id())
    }
    fn class_data(
        &mut self,
        player: PlayerHandle,
        class: Option<UnitClassHandle>,
    ) -> (EeUnitsUnitClassFields, Option<StatsHandle>) {
        let fields = self.unit_classes().by_handle(class).map(|c| c.fields).unwrap_or_default();
        let slot =
            self.player_by_handle(player).and_then(|p| p.objects.upgrades.get(fields.unit_type.index())).copied();
        (fields, slot.flatten())
    }
    fn change_max_hp(&mut self, upgrade: Option<StatsHandle>, base: i32, values: &EeTechEffectValues) -> (u32, i32) {
        let unit_type = self
            .upgrade(upgrade)
            .and_then(|u| u.class_id())
            .and_then(|id| self.class(id))
            .map(|c| c.fields.unit_type)
            .unwrap_or_default();
        let factor = crate::units::player_civ::variant_factor(self, unit_type);
        change_max_hp(self.upgrade_mut(upgrade).map(|u| &mut u.fields), base, factor, values)
    }

    fn player_fields(&mut self, player: PlayerHandle) -> Option<&mut EeUnitsPlayerFields> {
        let id = self.player_id_of_addr(player)?;
        Some(&mut self.player_mut(id)?.fields)
    }

    /// Snapshot the source levels before touching the destination. Both slots may
    /// reference the same upgrade, and either class may be missing from an old save.
    /// The caller replaces queued technology only after releasing the world borrow.
    fn convert_levels(&mut self, source: ClassTarget, to: ClassId) -> (Option<UnitClassHandle>, Option<TechnologyId>) {
        let Some(player) = self.player_by_handle(source.player) else { return (None, Some(TechnologyId::of_epoch(0))) };
        let slot = |i: ClassId| player.objects.upgrades.get(i.index()).copied().unwrap_or_default();
        let target = slot(to);
        let origin = slot(source.unit_type);
        if let Some(levels) = self.upgrade(origin).map(|upgrade| upgrade.levels) {
            if let Some((upgrade, classes, data)) = self.upgrade_with_data_mut(target) {
                let (own, projectile) = upgrade.linked_classes(classes);
                let mut record =
                    crate::units::improvement::Record { upgrade, data, classes: (own, projectile), file: () };
                crate::units::improvement::copy_levels_to(&mut record, &levels);
            }
        }
        let class = |handle| self.upgrade(handle)?.class_id().and_then(|id| self.class(id));
        let player = self.player_by_handle(source.player);
        let technology =
            class(target).map_or(Some(TechnologyId::of_epoch(0)), |class| self.technology_of(player, class));
        (class(origin).map(crate::world::UnitClass::as_handle), technology)
    }

    fn advance_conversion(&mut self, walk: &mut ConversionWalk) -> Option<(UnitHandle, EventUnit)> {
        if let Some((source, to, mode)) = walk.start.take() {
            walk.class = prepare_conversion(self, source, to, mode);
        }
        // Restore the last replacement even if there is no next unit.
        if let Some(unit) = walk.restore.take() {
            crate::units::uc_body::UnitEdit::RestoreBehavior.apply_in(self, unit);
        }
        walk.units.next().map(|u| (u, EventUnit::read(self, u)))
    }

    fn fields(&mut self, upgrade: Option<StatsHandle>) -> Option<&mut EeUnitsUnitClassUpgradeFields> {
        Some(&mut self.upgrade_mut(upgrade?)?.fields)
    }
    fn class_upgrade(&mut self, target: ClassTarget) -> Option<StatsHandle> {
        let handle = target.upgrade_in(self)?;
        self.upgrade(handle)?;
        Some(handle)
    }
    fn unit_types_in_set(&mut self, set: u32) -> Vec<ClassId> {
        crate::app::unit_sets::unit_types_in(self, set as usize)
    }
    fn set_name(&mut self, upgrade: Option<StatsHandle>, resource: f32) {
        let id = ee_base::random::float_to_long(resource) as u16;
        // The immutable string table is local. A missing resource reuses
        // the last successful lookup, including one for a missing upgrade.
        if let Some(text) = ee_base::util::strings::resource_string_for_get(id) {
            self.scenario_ev_text = text;
        }
        let name = self.scenario_ev_text.clone();
        if let Some(upgrade) = self.upgrade_mut(upgrade) {
            upgrade.name_mut().assign_bytes(&name);
        }
    }
    fn set_range(&mut self, upgrade: Option<StatsHandle>, value: f32) {
        let Some((u, classes)) = self.upgrade_and_class_table_mut(upgrade) else { return };
        let Some(own) = u.class_id().and_then(|id| classes.get(id)) else { return };
        let projectile = own.links.projectile_class.and_then(|id| classes.get(id));
        crate::units::improve::set_range(&mut u.fields, &own.fields, projectile.map(|p| &p.fields), value);
    }
    fn set_velocity(&mut self, upgrade: Option<StatsHandle>, value: f32) {
        let Some((u, classes)) = self.upgrade_and_class_table_mut(upgrade) else { return };
        let Some(own) = u.class_id().and_then(|id| classes.get(id)) else { return };
        crate::units::stats::set_max_velocity(&mut u.fields, &own.fields, value);
    }
    fn set_scale(&mut self, player: PlayerHandle, upgrade: StatsHandle, class: UnitClassHandle, scale: f32) {
        if let Some(u) = self.upgrade_mut(upgrade) {
            u.fields.scale = scale;
        }
        for unit in self.unit_handles(player) {
            let state = EventUnit::read(self, unit);
            if state.class != Some(class) {
                continue;
            }
            // (as `UnitStep::grow` draws a unit that is not full grown)
            let complex = self.units().id_of_handle(state.complex);
            if let Some(u) = complex.and_then(|id| self.units_mut().get_mut(id)) {
                let growth = u.complex.growth;
                u.physical_model.scale = if growth < 1. { scale * growth } else { scale };
            }
        }
    }
}
