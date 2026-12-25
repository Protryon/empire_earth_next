//! Resource drop sites, in the order the player's buildings are
//! visited. Food can also go to granaries.

use super::next_scan::living;
use super::next_state::{distance_squared, near};
use crate::game_ids::ResourceType;
use crate::ids::ClassId;
use crate::units::uu_tiles::Tile;
use crate::world::PlayerView;
use ee_data::known::unit;

const DROP_REACH: i32 = 3;

fn stores(class: ClassId) -> Option<ResourceType> {
    match class {
        unit::B_CAPITOL | unit::B_TOWN_CENTER | unit::B_SETTLEMENT => Some(ResourceType::ANY),
        unit::B_GRANARY => Some(ResourceType::FOOD),
        _ => None,
    }
}

pub(super) struct DropSite {
    pub(super) center: Tile,
    half: i32,
    stores: ResourceType,
}

impl DropSite {
    fn new([x, y]: Tile, size: i32, stores: ResourceType) -> Self {
        let half = size / 2;
        Self { center: [x.wrapping_add(half), y.wrapping_add(half)], half, stores }
    }

    pub(super) fn reach(&self, slack: i32) -> i32 {
        DROP_REACH + slack + self.half
    }

    fn accepts(&self, resource: ResourceType) -> bool {
        self.stores == ResourceType::ANY || self.stores == resource
    }
}

#[derive(Default)]
pub(super) struct DropSites(Vec<DropSite>);

impl DropSites {
    /// The roster includes sites under construction.
    pub(super) fn record(&mut self, class: ClassId, tile: Tile, size: i32) {
        if let Some(resource) = stores(class) {
            self.0.push(DropSite::new(tile, size, resource));
        }
    }

    /// A worker can deliver to a finished building on the map.
    pub(super) fn ready(world: &crate::World, me: PlayerView<'_>) -> Self {
        let mut sites = Vec::new();
        for (u, complex) in living(world, me) {
            let Some(class) = u.class_in(world) else { continue };
            let Some(stores) = stores(class.unit_type()) else { continue };
            if complex.is_built() && u.tile_in(world).is_some() {
                sites.push(DropSite::new(u.rts_fields().tile_or_far(), class.tile_size() as i32, stores));
            }
        }
        Self(sites)
    }

    pub(super) fn reaches(&self, resource: ResourceType, tile: Tile, slack: i32) -> bool {
        self.0.iter().any(|site| site.accepts(resource) && near(tile, site.center, site.reach(slack)))
    }

    pub(super) fn wood_by_distance(mut self, town: Tile) -> Vec<DropSite> {
        self.0.retain(|site| site.accepts(ResourceType::WOOD));
        // The first usable site wins. Equal distances keep the player's list order.
        self.0.sort_by_key(|site| distance_squared(site.center, town));
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_food_uses_a_granary_and_the_last_tile_in_range_counts() {
        assert_eq!(stores(unit::B_CAPITOL), Some(ResourceType::ANY));
        assert_eq!(stores(unit::B_SETTLEMENT), Some(ResourceType::ANY));
        assert_eq!(stores(unit::B_TOWN_CENTER), Some(ResourceType::ANY));
        assert_eq!(stores(unit::RES_FORAGE_BUSH), None);
        let site = DropSite::new([5, 20], 3, stores(unit::B_GRANARY).unwrap());
        assert_eq!(site.center, [6, 21]);
        let sites = DropSites(vec![site]);
        for resource in ResourceType::STOCKED {
            assert_eq!(sites.reaches(resource, [9, 25], 1), resource == ResourceType::FOOD);
            assert!(!sites.reaches(resource, [9, 26], 1));
        }
        assert!(!sites.reaches(ResourceType::FOOD, [9, 25], 0));
    }

    #[test]
    fn a_roster_counts_a_settlement_for_every_stock_and_skips_unrelated_classes() {
        let mut sites = DropSites::default();
        sites.record(unit::RES_FORAGE_BUSH, [0, 0], 2);
        sites.record(unit::B_SETTLEMENT, [i32::MAX, 22], 3);
        assert_eq!(sites.0.len(), 1);
        assert_eq!(sites.0[0].center, [i32::MIN, 23]);
        for resource in ResourceType::STOCKED {
            assert!(sites.reaches(resource, [i32::MIN, 23], 0));
        }
    }

    #[test]
    fn an_equidistant_wood_site_keeps_priority_across_a_granary() {
        let any = ResourceType::ANY;
        let sites = DropSites(vec![
            DropSite::new([4, 7], 2, any),
            DropSite::new([8, 11], 2, any),
            DropSite::new([9, 9], 2, ResourceType::FOOD),
            DropSite::new([6, 9], 2, any),
        ]);
        let order: Vec<_> = sites.wood_by_distance([9, 10]).into_iter().map(|site| site.center).collect();
        assert_eq!(order, [[9, 12], [7, 10], [5, 8]]);
    }
}
