//! Technology and epoch costs. Snapshot the node, roster and producing class together
//! and release the World before recording prices or following prerequisites.
use crate::game_ids::ResourceType;
use crate::ids::ClassId;
use crate::ids::TechNodeId;
use crate::ids::TechnologyId;
use crate::tech::capture_rec::{tag, Bytes};
use crate::tech::store;
use crate::tech::tree::epoch_cost_scale;
use crate::tech::tree::{node_cost, EeTechCostInput};
use crate::tech_tree_ids::EETechKind;
use ee_data::known;
use ee_data::mod_events::{ScriptValue, SimEvent};
use ee_data::world_constants::EEWorldConstant as W;

fn class_has_rally_point(world: &crate::World, class: ClassId) -> bool {
    use crate::unit_ids::EEUnitCategory;
    let Some(view) = crate::world::ClassView::from_world(world, class) else { return false };
    let f = &view.unit_class().fields;
    (crate::units::player_views::land_building(&view) && f.can_set_rally_point)
        || ((f.category == EEUnitCategory::kUnitCategoryNavalBuilding
            || f.category == EEUnitCategory::kUnitCategorySpaceBuilding)
            && f.air_traffic_type != 0)
        || f.unit_type == known::unit::CP_MISSILE_BASE
}

/// The producing class as the traces and the mods have it: 0, which no row of the table has, for none.
pub(crate) fn producer_number(unit_class: Option<ClassId>) -> i32 {
    unit_class.unwrap_or_default().raw().into()
}

/// Fields needed to price one technology for a given producing class.
/// A class-specific cost table replaces all seven default entries.
struct CostSource {
    costs: [i32; 7],
    technology: TechnologyId,
    unit_class: Option<ClassId>,
    product: Option<ClassId>,
    wonder_epoch: Option<i32>,
    owner: Option<crate::ids::PlayerHandle>,
    player_index: i32,
    current_epoch: i32,
    epochs_advanced: Option<u32>,
}

impl CostSource {
    fn read(store: &store::TechStore, node: TechNodeId, unit_class: Option<ClassId>) -> Self {
        let n = store.node(node).expect("a live tech node");
        let tree = store.tree_fields(n.fields.tree.expect("a live tech tree"));
        let d = store.node_data(node).expect("a loaded tech node's data");
        Self {
            costs: *unit_class.and_then(|class| d.class_costs(class)).unwrap_or(&d.fields.costs),
            technology: d.fields.id,
            unit_class,
            product: d.fields.unit_class.filter(|_| d.fields.makes_unit),
            wonder_epoch: (d.fields.kind() == Some(EETechKind::kTechKindWonder) && n.fields.epoch != 0)
                .then_some(n.fields.epoch),
            owner: tree.player,
            player_index: tree.player_index,
            current_epoch: tree.current_epoch,
            epochs_advanced: n.is_epoch().then(|| tree.current_epoch.wrapping_sub(tree.start_epoch) as u32),
        }
    }

    fn prepare(self, world: &crate::World) -> PreparedCost {
        let view = crate::world::WorldView::from_world(world);
        let variant = (self.product.is_some() || self.epochs_advanced.is_some()).then(|| {
            let variant = crate::world::view::game_variant(world);
            if view.is_some() {
                return variant.expect("active world game variant");
            }
            variant.unwrap_or(ee_data::tables::EeDataGameVariantFields {
                epoch_cost_factor: 1.0,
                first_epoch_cost_factor: 1.0,
                second_epoch_cost_factor: 1.0,
                cost_set_factor: 1.0,
                cost_set: -1,
                ..Default::default()
            })
        });
        let mut input = EeTechCostInput::default();
        let epoch = self.epochs_advanced.map(|advanced| {
            let variant = variant.as_ref().expect("variant for product or epoch");
            EpochFactors {
                advanced,
                later: variant.epoch_cost_factor,
                second: variant.second_epoch_cost_factor,
                first: variant.first_epoch_cost_factor,
            }
        });
        if let Some(product) = self.product {
            input.makes_unit = true;
            let roster = view.as_ref().map(|v| *v.rts().get());
            let owner = self.owner.or_else(|| match &roster {
                Some(roster) => *roster.players.get(self.player_index as usize)?,
                None => world.player_key(crate::ids::PlayerId::from_index(self.player_index as usize)?),
            });
            let player = world.player_by_handle(owner);
            let stats = player.and_then(|p| p.objects.upgrades.get(product.index())).copied().flatten();
            if let Some(epoch) = self.wonder_epoch {
                input.wonder_epoch_scaled = true;
                input.epochs_since = self.current_epoch - epoch;
                // gWorldTable.GetFloatValue(kWorldUnitEpochCostFactor)
                input.epoch_cost_factor = world.data.entry(W::kWorldUnitEpochCostFactor as u32).float_value;
            }
            let variant = variant.as_ref().expect("variant for product or epoch");
            // gUnitSetManager.GetSet(cost set) != NULL && ...->Contains(class)
            input.in_cost_set = usize::try_from(variant.cost_set)
                .is_ok_and(|set| crate::app::unit_sets::contains_in(world, set, product));
            if input.in_cost_set {
                input.cost_set_factor = variant.cost_set_factor;
            }
            input.has_upgrade = stats.is_some();
            if stats.is_some() {
                input.cost_scale = world.upgrade(stats).map_or(0.0, |s| s.fields.cost_scale);
            }
            let in_roster = match &roster {
                Some(roster) => roster.players.iter().take(roster.num_players as usize).any(|&slot| slot == owner),
                None => world.players().any(|(_, p)| Some(p.handle()) == owner),
            };
            input.jit = player.is_some_and(|p| p.fields.jit_manufacturing)
                && in_roster
                && self.unit_class.is_some_and(|class| class_has_rally_point(world, class));
            if input.jit {
                // a deathmatch's (resources 4) or the other games' factor
                let deathmatch = match view {
                    Some(view) => view.game_options().get().resources == 4,
                    None => world.standalone_options.as_ref().map_or_else(
                        || world.population_rules.is_some_and(|rules| rules.deathmatch),
                        |options| options.resources == 4,
                    ),
                };
                let row = if deathmatch {
                    W::kWorldJitManufacturingCostFactorDeathmatch
                } else {
                    W::kWorldJitManufacturingCostFactor
                };
                input.jit_factor = world.data.entry(row as u32).float_value;
            }
        }
        PreparedCost {
            recording: world.shared.recording.active().then(|| world.shared.recording.clone()),
            input,
            epoch,
            costs: self.costs,
            technology: self.technology,
            player_index: self.player_index,
            current_epoch: self.current_epoch,
            unit_class: self.unit_class,
        }
    }
}

#[derive(Debug, PartialEq)]
struct EpochFactors {
    advanced: u32,
    later: f32,
    second: f32,
    first: f32,
}

#[derive(Debug)]
pub struct PreparedCost {
    recording: Option<std::sync::Arc<crate::app::capture::Recording>>,
    input: EeTechCostInput,
    epoch: Option<EpochFactors>,
    costs: [i32; 7],
    technology: TechnologyId,
    player_index: i32,
    current_epoch: i32,
    unit_class: Option<ClassId>,
}

impl PreparedCost {
    pub fn in_world(world: &crate::World, node: TechNodeId, unit_class: Option<ClassId>) -> Self {
        CostSource::read(world.tech(), node, unit_class).prepare(world)
    }

    /// Preserve GetCost's multiplication order and TCST's inner-node then
    /// outer-epoch records, including their distinct scales.
    fn calculate(&self, resource: ResourceType, scale: f32, mut record: impl FnMut(i32, f32, i32)) -> i32 {
        let inner_scale = self
            .epoch
            .as_ref()
            .map_or(scale, |e| epoch_cost_scale(e.advanced, e.later, e.later, e.second, e.first, scale));
        let cost = node_cost(&EeTechCostInput { cost: self.costs[resource.index()], scale: inner_scale, ..self.input });
        record(0, inner_scale, cost);
        if self.epoch.is_some() {
            record(1, scale, cost);
        }
        cost
    }

    /// Snapshot a paid order's refund basis without generating extra TCST rows.
    pub(crate) fn reservation_costs(&self, world: &crate::World) -> [i32; 5] {
        ResourceType::STOCKED
            .map(|resource| self.after_mods(world, resource, self.calculate(resource, 1., |_, _, _| {})))
    }

    /// The rules' cost of a resource, then the mods' word on it.
    pub fn resource(&self, world: &crate::World, resource: ResourceType, scale: f32) -> i32 {
        let cost = self.calculate(resource, scale, |kind, scale, cost| {
            if let Some(owner) = &self.recording {
                let mut r = Bytes::default();
                r.i32(kind.into())
                    .i32(self.player_index.into())
                    .i32(self.technology.raw().into())
                    .i32(self.current_epoch.into());
                r.i32(resource.raw().into()).i32(producer_number(self.unit_class).into()).f32(scale).i32(cost.into());
                owner.commit(tag(b"TCST"), &r.0);
            }
        });
        self.after_mods(world, resource, cost)
    }

    fn after_mods(&self, world: &crate::World, resource: ResourceType, cost: i32) -> i32 {
        if !world.hears(SimEvent::TechCost) || !ResourceType::STOCKED.contains(&resource) {
            return cost;
        }
        let args = [self.player_index, self.technology.raw(), resource.raw()].map(|n| ScriptValue::Whole(n.into()));
        match world.inquire_mods(SimEvent::TechCost, &args, ScriptValue::Whole(cost.into())) {
            ScriptValue::Whole(cost) => cost as i32,
            _ => cost,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn class_costs_and_fallback_are_owned_before_pricing() {
        let mut store = store::TechStore::default();
        let tree = store.new_tree();
        let n = store.new_node(false);
        let d = store.new_data();
        store.fields_mut(n).tree = Some(tree);
        store.fields_mut(n).data = Some(d);
        let data = store.data_mut(d).unwrap();
        data.fields.id = TechnologyId::new(1042);
        data.fields.costs = [0, 0, 10, 20, 30, 40, 50];
        data.classes.costs.push((ClassId::new(7), [0, 0, 3, 4, 5, 6, 7]));
        let special = CostSource::read(&store, n, Some(ClassId::new(7)));
        let default = CostSource::read(&store, n, Some(ClassId::new(8)));
        drop(store);
        let world = crate::World::new();
        let special = special.prepare(&world);
        let default = default.prepare(&world);
        for resource in ResourceType::STOCKED {
            let number = resource.raw();
            let mut observed = Vec::new();
            assert_eq!(special.calculate(resource, 1.0, |k, s, c| observed.push((k, s, c))), number + 1);
            assert_eq!(observed, [(0, 1.0, number + 1)]);
            assert_eq!(default.calculate(resource, 1.0, |_, _, _| {}), (number - 1) * 10);
        }
    }

    #[test]
    fn jit_price_uses_installed_resource_mode_until_a_live_header_takes_over() {
        let source = || CostSource {
            costs: [100; 7],
            technology: TechnologyId::new(120),
            unit_class: Some(ClassId::new(2)),
            product: Some(ClassId::new(1)),
            wonder_epoch: None,
            owner: None,
            player_index: 1,
            current_epoch: 0,
            epochs_advanced: None,
        };
        let mut world = crate::World::new();
        let mut data = ee_data::tables::SimulationData::default();
        data.variants.push(Default::default());
        let normal = W::kWorldJitManufacturingCostFactor as usize;
        let deathmatch = W::kWorldJitManufacturingCostFactorDeathmatch as usize;
        data.world_entries.resize(normal.max(deathmatch) + 1, Default::default());
        data.world_entries[normal].float_value = 1.25;
        data.world_entries[deathmatch].float_value = 1.5;
        world.install_data(data.into());
        let mut producer = crate::world::UnitClass::new();
        producer.fields.unit_type = known::unit::CP_MISSILE_BASE;
        world.unit_classes_mut().insert(crate::ids::ClassId::new(2), producer);
        let mut player = Box::new(crate::world::Player::new());
        player.rts.player_id = crate::ids::PlayerId::new(1).unwrap();
        player.fields.jit_manufacturing = true;
        let mut header = crate::world::view_tests::FakeWorld::default();
        header.rts.num_players = 2;
        header.rts.players[1] = Some(world.name_player(&mut player));
        world.set_player(crate::ids::PlayerId::new(1).unwrap(), player);
        world.population_rules = Some(crate::units::player_econ::PopulationRules {
            deathmatch: true,
            player_limit: 50,
            lobby_difficulty: 0,
            wonders_to_win: 1,
        });
        assert_eq!(source().prepare(&world).resource(&world, ResourceType::WOOD, 1.), 150);
        world.standalone_options = Some(Default::default());
        assert_eq!(source().prepare(&world).resource(&world, ResourceType::WOOD, 1.), 125);
        world.standalone_options.as_mut().unwrap().resources = 4;
        let installed = source().prepare(&world);
        crate::world::game_hooks::GameSession::publish(
            &mut world,
            crate::world::WorldView::fixture(&header).fixture_records(),
        );
        let mut records = Vec::new();
        assert_eq!(installed.calculate(ResourceType::WOOD, 1., |k, scale, cost| records.push((k, scale, cost))), 150);
        assert_eq!(records, [(0, 1., 150)]);
        assert_eq!(source().prepare(&world).resource(&world, ResourceType::WOOD, 1.), 125);
    }

    #[test]
    fn epoch_prices_snapshot_the_world_variant_and_keep_the_detached_fallback() {
        let source = || CostSource {
            costs: [100; 7],
            technology: TechnologyId::new(1),
            unit_class: Some(ClassId::new(2)),
            product: None,
            wonder_epoch: None,
            owner: None,
            player_index: 0,
            current_epoch: 2,
            epochs_advanced: Some(1),
        };
        let mut world = crate::World::new();
        let fallback = source().prepare(&world);
        let mut data = ee_data::tables::SimulationData::default();
        data.variants.push(ee_data::tables::EeDataGameVariantFields {
            epoch_cost_factor: 2.0,
            first_epoch_cost_factor: 0.25,
            second_epoch_cost_factor: 0.75,
            ..Default::default()
        });
        data.variants.push(ee_data::tables::EeDataGameVariantFields {
            epoch_cost_factor: 4.0,
            first_epoch_cost_factor: 0.5,
            second_epoch_cost_factor: 1.25,
            ..Default::default()
        });
        world.install_data(std::sync::Arc::new(data));
        let configured = source().prepare(&world);
        world.set_game_variant(1);
        let standalone = source().prepare(&world);
        let header = crate::world::view_tests::FakeWorld::default();
        crate::world::game_hooks::GameSession::publish(
            &mut world,
            crate::world::WorldView::fixture(&header).fixture_records(),
        );
        let published = source().prepare(&world);
        assert_eq!(published.epoch, configured.epoch);
        assert_eq!(
            (published.resource(&world, ResourceType::FOOD, 0.5), standalone.resource(&world, ResourceType::FOOD, 0.5)),
            (75, 250)
        );
        assert_eq!(standalone.epoch, Some(EpochFactors { advanced: 1, later: 4.0, first: 0.5, second: 1.25 }));
        assert_eq!(fallback.epoch, Some(EpochFactors { advanced: 1, later: 1.0, first: 1.0, second: 1.0 }));
        assert_eq!(configured.epoch, Some(EpochFactors { advanced: 1, later: 2.0, first: 0.25, second: 0.75 }));
    }

    #[test]
    fn epoch_capture_records_the_adjusted_node_before_the_epoch() {
        let cost = PreparedCost {
            recording: None,
            input: EeTechCostInput::default(),
            costs: [0, 0, 100, 0, 0, 0, 0],
            epoch: Some(EpochFactors { advanced: 1, later: 2.0, second: 0.75, first: 0.25 }),
            technology: TechnologyId::new(2),
            player_index: 1,
            current_epoch: 1,
            unit_class: Some(ClassId::new(35)),
        };
        let mut calls = Vec::new();
        assert_eq!(cost.calculate(ResourceType::FOOD, 0.5, |k, s, c| calls.push((k, s, c))), 75);
        assert_eq!(calls, [(0, 0.75, 75), (1, 0.5, 75)]);
    }

    #[test]
    fn the_cost_input_defaults_to_no_unit_factors() {
        let input = EeTechCostInput { cost: 50, scale: 1.0, ..EeTechCostInput::default() };
        assert!(!input.makes_unit && !input.jit && !input.in_cost_set);
        assert_eq!(input.epochs_since, 0);
    }
}
