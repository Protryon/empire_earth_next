//! Choose the four favourite classes in domain order, pausing only
//! for the two random draws needed to choose a line and then a type.
use super::events::{
    names::CP_AI_KIND_NONE, FavoriteChoice, EE_CP_FAVORITE_AIR as AIR, EE_CP_FAVORITE_LAND as LAND,
    EE_CP_FAVORITE_SEA as SEA, EE_CP_FAVORITE_SPACE as SPACE,
};
use super::{player_ops as ops, Selection};
use crate::ids::PlayerHandle;
use crate::units::player::PlayerMutation;
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Lines(BTreeMap<i32, Vec<i32>>);
impl Lines {
    fn add(&mut self, line: i32, unit: i32) {
        if line != CP_AI_KIND_NONE {
            self.0.entry(line).or_default().push(unit);
        }
    }
    pub(super) fn draw(self, world: &mut crate::World) -> u32 {
        let index = world.draw_int(0, self.0.len() as i32 - 1);
        let line = self.0.into_values().nth(index as usize).expect("selected line");
        let at = world.draw_int(0, line.len() as i32 - 1);
        line[at as usize] as u32
    }
}

/// Check class and builder technologies in class order. A unit excluded
/// by the unit sets still triggers the builder's PLCE count.
fn screen(w: &crate::World, player: &crate::world::Player, domain_kind: i32) -> Lines {
    let mut lines = Lines::default();
    let Some(tree) = player.objects.mTechnologies else { return lines };
    let tech = w.tech();
    let epoch = tech.tree(tree).map_or(0, |t| t.mCurrentEpoch);
    let epoch = if (0..tech.epoch_count()).contains(&epoch) { epoch } else { 0 };
    let mut owned = None;
    for (_, class) in w.classes() {
        let f = &class.fields;
        if !f.mIsEnabled {
            continue;
        }
        let facts = ops::FavoriteClass {
            epoch: f.mEpoch,
            max_velocity: f.mMaxVelocity,
            attack: f.mAttack,
            category: f.mCategory,
            domains: f.mDomains,
            ai_kind: f.mAIKind,
            calamity_powers: f.mHasCalamityPowers,
            conversion_rate: f.mConversionRate,
            priest: f.is_priest(),
            ammo_type: f.mAmmoType,
            medic: f.mIsMedic,
            transport: f.is_transport(),
            family: f.mFamily,
            flies_over: crate::units::cls_dispatch::flies_over(f.mCategory as usize, f.mDomains),
            unit_type: f.mUnitType,
        };
        if !ops::screen_class(&facts, epoch, 0) {
            continue;
        }
        let domain = ops::domain(&facts);
        let kind = match domain {
            ops::Domain::Air => AIR,
            ops::Domain::Sea => SEA,
            ops::Domain::Space => SPACE,
            ops::Domain::Land => LAND,
        };
        if domain_kind != kind {
            continue;
        }
        let Some(node) = tech.tree_get(tree, w.technology_of(Some(player), class)) else { continue };
        let first = tech.node_data(node).map_or(0, |data| data.unit_class(0));
        let builder = usize::try_from(first)
            .ok()
            .and_then(|index| w.unit_classes().at(index))
            .and_then(|b| tech.tree_get(tree, w.technology_of(Some(player), b)))
            .map(|id| tech.is_obsolete(id) || tech.fields(id).mScenEditorObsoleted);
        let eligible = ops::is_favorite(&facts, domain, |set| {
            let set = set as i32 as usize;
            (!crate::app::unit_sets::is_empty_in(w, set))
                .then(|| crate::app::unit_sets::contains_in(w, set, facts.unit_type))
        });

        if tech.is_obsolete(node) || tech.fields(node).mScenEditorObsoleted {
            continue;
        }
        let Some(obsolete) = builder else {
            continue;
        };
        if obsolete {
            let scope = super::place_capture::placement_in(
                w,
                &player.ai_session().recording,
                player.handle(),
                ops::plce::COUNT_OWN,
            );
            let placements = owned.get_or_insert_with(|| super::place_world::owned_placements_in(w, player));
            let count = super::placement::count_living(placements, first);
            if let Some(mut note) = scope {
                note.word(first as u32);
                note.word(count as u32);
                note.finish_placement(w);
            }
            if count <= 0 {
                continue;
            }
        }
        if eligible {
            lines.add(f.mAIKind as i32, f.mUnitType as i32);
        }
    }
    lines
}

pub(super) struct Favorites {
    restore: bool,
    index: usize,
}

impl Favorites {
    pub(super) fn new(restore: bool) -> Self {
        Self { restore, index: 0 }
    }
    pub(super) fn advance(
        &mut self,
        world: &mut crate::World,
        player: PlayerHandle,
        mut selected: Option<u32>,
    ) -> Option<Lines> {
        let order = if self.restore { [AIR, LAND, SEA, SPACE] } else { [LAND, SEA, AIR, SPACE] };
        while let Some(&domain) = order.get(self.index) {
            let owner = world.player_by_handle(player).expect("registered player");
            let fields = &owner.computer().expect("computer player").fields;
            let (current, default) = match domain {
                LAND => (fields.mFavoriteLandType, ee_data::known::unit::INF01_CLUBMAN as _),
                SEA => (fields.mFavoriteSeaType, ee_data::known::unit::S02_STONE_FRIGATE_WAR_RAFT as _),
                AIR => (fields.mFavoriteAirType, ee_data::known::unit::A_FIGHTER10_SOPWITH_CAMEL_F_1 as _),
                _ => (fields.mFavoriteSpaceType, ee_data::known::unit::SP15_CAPITAL_SHIP as _),
            };
            if selected.is_none() {
                if self.restore && super::place_world::SiteClass(current as i32).select_in(world).is_some() {
                    self.index += 1;
                    continue;
                }
                let lines = screen(world, owner, domain);
                if !lines.0.is_empty() {
                    return Some(lines);
                }
            }
            let choice = selected.take();
            FavoriteChoice { player, domain, selected: choice }.apply_in(world);
            // The original history records the choice before load fallback.
            if self.restore
                && super::place_world::SiteClass(choice.unwrap_or(current) as i32).select_in(world).is_none()
            {
                let p = world.player_by_handle_mut(player).expect("registered player");
                let fields = &mut p.computer_mut().expect("computer player").fields;
                super::events::apply_favorite(fields, domain, Some(default));
            }
            self.index += 1;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn favorite_by_line() {
        let mut lines = Lines::default();
        for (kind, unit) in [(5, 40), (2, 41), (5, 42), (0, 43)] {
            lines.add(kind, unit);
        }
        assert_eq!(lines.0, BTreeMap::from([(2, vec![41]), (5, vec![40, 42])]));
        let mut world = crate::World::new();
        let mut expected = ee_base::random::LcgRandom { seed: 31, ..Default::default() };
        world.restore_gameplay_seed(31);
        let index = expected.generate_int(0, 1);
        let at = expected.generate_int(0, index);
        assert_eq!(lines.draw(&mut world), if index == 0 { 41 } else { 40 + 2 * at as u32 });
        assert_eq!(world.gameplay_seed(), expected.seed);
    }

    #[test]
    fn resuming_an_epoch_commits_the_draw_before_the_remaining_empty_domains() {
        let mut world = crate::World::new();
        let mut owner = Box::new(crate::world::Player::new_computer());
        let f = &mut owner.computer_mut().unwrap().fields;
        f.mLists = Some(Box::default());
        f.mFavoriteAirType = 10;
        f.mFavoriteLandType = 11;
        f.mFavoriteSeaType = 12;
        f.mFavoriteSpaceType = 13;
        let player = crate::ids::PlayerHandle::from_u64(world.register_unplaced_player(owner)).unwrap();
        let mut pass = Favorites::new(false);
        assert!(pass.advance(&mut world, player, Some(25)).is_none());
        assert!(pass.advance(&mut world, player, None).is_none());
        let f = &world.player_by_handle(player).unwrap().computer().unwrap().fields;
        assert_eq!(f.lists().history, [(25, 0), (12, 0), (10, 0), (13, 0)]);
        assert_eq!(f.mFavoriteLandType, 25);
    }

    #[test]
    fn restore_only_replaces_missing_classes_and_records_before_defaults() {
        let mut world = crate::World::new();
        let mut owner = Box::new(crate::world::Player::new_computer());
        let f = &mut owner.computer_mut().unwrap().fields;
        f.mLists = Some(Box::default());
        f.mFavoriteAirType = 10;
        f.mFavoriteLandType = 11;
        f.mFavoriteSeaType = 12;
        f.mFavoriteSpaceType = 13;
        let player = crate::ids::PlayerHandle::from_u64(world.register_unplaced_player(owner)).unwrap();
        world.unit_classes_mut().insert(crate::ids::ClassId::new(12), crate::world::UnitClass::new());
        assert!(Favorites::new(true).advance(&mut world, player, None).is_none());
        let f = &world.player_by_handle(player).unwrap().computer().unwrap().fields;
        assert_eq!(f.lists().history, [(10, 0), (11, 0), (13, 0)]);
        assert_eq!(
            (f.mFavoriteLandType, f.mFavoriteSeaType, f.mFavoriteAirType, f.mFavoriteSpaceType),
            (20, 12, 72, 730)
        );
    }
}
