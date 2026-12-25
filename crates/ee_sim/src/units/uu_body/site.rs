//! A building's site: what is read of it, and what is changed.

use super::*;
use crate::units::player_stats::Statistic;

/// Unit facts for one creation or replacement decision. Only values can
/// leave this borrow, so a copy or payment callback always gets fresh inputs.
pub trait SiteData {
    type SavedGroup;
    fn membership(&self, slot: usize, member: SavedMember) -> Option<Self::SavedGroup>;
    fn live_unit(&self, id: u32) -> Option<UnitHandle>;
    fn calamity_cast(&self, unit: Option<UnitHandle>) -> Option<Cast>;
    fn target_site(&self, unit: Option<UnitHandle>) -> TargetSite;
    fn part_left_out(&self, unit: Option<UnitHandle>) -> bool;
    fn tech_available(&self, player: Option<PlayerHandle>, technology: TechnologyId) -> bool;
    fn attack_goal(&self, unit: Option<UnitHandle>) -> Option<GoalId>;
    fn attack_target(&self, goal: Option<GoalId>) -> Option<UnitHandle>;
    fn conversion_source(
        &self,
        unit: Option<UnitHandle>,
        index: i64,
    ) -> (Option<PlayerHandle>, Purchases, ClassSummary);
    fn purchases(&self, player: Option<PlayerHandle>) -> Purchases;
    fn adaptation_source(&self, unit: Option<UnitHandle>) -> Option<AdaptationSource>;
    fn utility_input(&self, unit: Option<UnitHandle>) -> UtilityInput;
    fn class_summary(&self, handle: Option<UnitClassHandle>) -> ClassSummary;
    fn visibility(&self, unit: Option<UnitHandle>, player: Option<PlayerHandle>) -> u32;

    fn health(&self, unit: Option<UnitHandle>) -> Health;
    fn placement(&self, unit: Option<UnitHandle>) -> Placement;
    fn player_id(&self, player: Option<PlayerHandle>) -> u32;
    fn unit_class(&self, unit: Option<UnitHandle>) -> ClassSummary;
    fn class_at(&self, unit_type: ClassId) -> ClassSummary;
}

impl SiteData for crate::World {
    type SavedGroup = crate::ids::GroupId;
    fn membership(&self, slot: usize, member: SavedMember) -> Option<Self::SavedGroup> {
        use super::super::group_obj::{contains, GroupRecords};
        let group = self.saved_group_at(member.player, slot as i64)?;
        contains(self, group, member.unit).then_some(group)
    }

    fn live_unit(&self, id: u32) -> Option<UnitHandle> {
        super::super::ffi::UnitLookup::Live.resolve_in(self, id)
    }
    fn calamity_cast(&self, unit: Option<UnitHandle>) -> Option<Cast> {
        let goal = super::super::unit_queries::UnitQueries { unit, class: None }.resolve(self).current_goal();
        let (target, technology) = match goal.record.map(|record| &record.state) {
            Some(crate::world::GoalKind::Calamity(cast)) if goal.is_kind(EEUnitGoalKind::kGoalCastCalamity) => {
                (cast.goal_location_in(self), cast.technology())
            }
            _ => ([0.; 3], TechnologyId::of_epoch(0)),
        };
        let caster = super::super::tech_cases::Caster::read_in(self, unit?, technology)?;
        Some(Cast { target, origin: caster.origin, range: caster.class.map_or(0, |row| row.range as u32) })
    }
    fn part_left_out(&self, unit: Option<UnitHandle>) -> bool {
        let class = super::super::rec::unit_class_handle_in(self, unit);
        super::super::uck_dispatch::part_left_out_in(self, class, unit)
    }
    fn target_site(&self, unit: Option<UnitHandle>) -> TargetSite {
        TargetSite::read(self, unit)
    }
    fn tech_available(&self, player: Option<PlayerHandle>, technology: TechnologyId) -> bool {
        crate::units::tech_cases::technology_available(self, player, technology)
    }
    fn attack_goal(&self, unit: Option<UnitHandle>) -> Option<GoalId> {
        let goal = self.units().get_by_handle(unit)?.complex.active_goal?;
        let kind = crate::units::goal_obj::goal_kind_at_in(self, goal);
        (kind == Some(EEUnitGoalKind::kGoalAttackUnit)).then_some(goal)
    }
    fn attack_target(&self, goal: Option<GoalId>) -> Option<UnitHandle> {
        let Some(crate::world::goal::GoalKind::AttackUnit(attack)) = self.goals().kind_state(goal) else { return None };
        crate::units::rec::complex_of(self, attack.target)
    }
    fn conversion_source(
        &self,
        unit: Option<UnitHandle>,
        index: i64,
    ) -> (Option<PlayerHandle>, Purchases, ClassSummary) {
        use crate::units::player::PlayerQuery;
        let target = crate::ids::PlayerId::from_index(index as usize)
            .and_then(|slot| super::super::rec::order_player(self, slot))
            .map(|p| p.key());
        let (player, purchases, class) = ConversionSource(unit).read(self, target);
        (player, purchases.unwrap_or_default(), class)
    }
    fn purchases(&self, player: Option<PlayerHandle>) -> Purchases {
        crate::units::player::with_player_in(self, player, |p| Purchases::copy_from(self, &p.civilization))
            .unwrap_or_default()
    }
    fn adaptation_source(&self, unit: Option<UnitHandle>) -> Option<AdaptationSource> {
        let owner = self.units().get_by_handle(unit)?.rts.player?;
        let player = self.player(owner)?;
        let tables = &self.tech().civ;
        Some(AdaptationSource {
            purchases: Purchases::copy_from(self, &player.civilization),
            power_count: tables.powers.len() as u32,
            category: tables.powers_category,
        })
    }
    fn utility_input(&self, unit: Option<UnitHandle>) -> UtilityInput {
        UtilityInput { id: crate::units::uu_note::unit_id_in(self, unit) }
    }
    fn class_summary(&self, handle: Option<UnitClassHandle>) -> ClassSummary {
        ClassSummary::in_world(self, handle)
    }
    fn visibility(&self, unit: Option<UnitHandle>, player: Option<PlayerHandle>) -> u32 {
        use crate::units::player::PlayerQuery;
        crate::units::uu_cases::Visibility(unit).query_in(self, player)
    }

    fn health(&self, unit: Option<UnitHandle>) -> Health {
        Health::read(self, unit)
    }
    fn placement(&self, unit: Option<UnitHandle>) -> Placement {
        Placement::read(self, unit)
    }
    fn player_id(&self, player: Option<PlayerHandle>) -> u32 {
        self.player_by_handle(player).map_or(0, crate::world::Player::raw_id)
    }
    fn unit_class(&self, unit: Option<UnitHandle>) -> ClassSummary {
        crate::units::rec::unit_in(self, unit)
            .and_then(|u| self.class(u.unit.unit_class?))
            .map(ClassSummary::read)
            .unwrap_or_default()
    }
    fn class_at(&self, unit_type: ClassId) -> ClassSummary {
        ClassSummary::in_world(self, crate::units::rec::ClassRef::Slot(unit_type))
    }
}

/// Edits that do not call out to placement, selection or unit release.
pub trait SiteEdit: SiteData {
    type Refresh;
    fn set_hit_points(&mut self, unit: Option<UnitHandle>, value: i32) -> Option<Self::Refresh>;
    fn raise_stat(&mut self, player: Option<PlayerHandle>, series: Statistic);
    fn lower_death_stat(&mut self, unit: Option<UnitHandle>) -> Option<Statistic>;
    fn replant(&mut self, unit: Option<UnitHandle>);
    fn clear_garrison(&mut self, unit: Option<UnitHandle>);
}

impl SiteEdit for crate::World {
    type Refresh = crate::world::ui_posts::IconRefresh;
    fn set_hit_points(&mut self, unit: Option<UnitHandle>, value: i32) -> Option<Self::Refresh> {
        super::super::eu_body::set_points_in(self, unit, i64::from(value))
    }
    fn raise_stat(&mut self, player: Option<PlayerHandle>, series: Statistic) {
        crate::units::player_stats::series(player, series).raise_in(self, 1);
    }
    fn lower_death_stat(&mut self, unit: Option<UnitHandle>) -> Option<Statistic> {
        let series = crate::units::player_rest::death_series(self, unit?)?;
        crate::units::player_stats::series(self.placement(unit).player, series).lower_in(self, 1);
        Some(series)
    }
    fn replant(&mut self, unit: Option<UnitHandle>) {
        let unit_id = crate::units::rec::unit_in(self, unit).expect("live farm").rts.unit_id;
        self.request_replant(unit_id);
    }
    fn clear_garrison(&mut self, unit: Option<UnitHandle>) {
        use crate::units::cu_records::{Change, Field};
        crate::units::step::UnitStep::for_tick(self, unit).change(Change::Field(Field::ClearGarrison));
    }
}
