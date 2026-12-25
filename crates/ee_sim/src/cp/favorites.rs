//! Choose the four favourite classes in domain order, pausing only
//! for the two random draws needed to choose a line and then a type.
use super::events::FavoriteChoice;
use super::player_ops::{self as ops, Domain};
use crate::ids::ClassId;
use crate::ids::PlayerHandle;
use crate::unit_ids::AiKind;
use crate::units::player::PlayerMutation;
use ee_data::known;
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Lines(BTreeMap<AiKind, Vec<ClassId>>);
impl Lines {
    fn add(&mut self, line: AiKind, unit: ClassId) {
        if line != AiKind::NONE {
            self.0.entry(line).or_default().push(unit);
        }
    }
    pub(super) fn draw(self, world: &mut crate::World) -> ClassId {
        let index = world.draw_int(0, self.0.len() as i32 - 1);
        let line = self.0.into_values().nth(index as usize).expect("selected line");
        let at = world.draw_int(0, line.len() as i32 - 1);
        line[at as usize]
    }
}

/// Check class and builder technologies in class order. A unit excluded
/// by the unit sets still triggers the builder's PLCE count.
fn screen(w: &crate::World, player: &crate::world::Player, wanted: Domain) -> Lines {
    let mut lines = Lines::default();
    let Some(tree) = player.objects.technologies else { return lines };
    let tech = w.tech();
    let epoch = tech.tree(tree).map_or(0, |t| t.current_epoch);
    let epoch = if (0..tech.epoch_count()).contains(&epoch) { epoch } else { 0 };
    let mut owned = None;
    for (_, class) in w.classes() {
        let f = &class.fields;
        if !f.is_enabled {
            continue;
        }
        let facts = ops::FavoriteClass {
            epoch: f.epoch,
            max_velocity: f.max_velocity,
            attack: f.attack,
            category: f.category,
            domains: f.domains,
            ai_kind: f.ai_kind,
            calamity_powers: f.has_calamity_powers,
            conversion_rate: f.conversion_rate,
            priest: f.is_priest(),
            ammo_type: f.ammo_type,
            medic: f.is_medic,
            transport: f.is_transport(),
            family: f.family,
            flies_over: crate::units::cls_dispatch::flies_over(f.category, f.domains),
            unit_type: f.unit_type,
        };
        if !ops::screen_class(&facts, epoch, 0) {
            continue;
        }
        let domain = ops::domain(&facts);
        if domain != wanted {
            continue;
        }
        let node = w.technology_of(Some(player), class).and_then(|id| tech.tree_get(tree, id));
        let Some(node) = node else { continue };
        let first = tech.node_data(node).map_or(Some(ClassId::default()), |data| data.unit_class(0));
        let builder = first
            .and_then(|first| w.class(first))
            .and_then(|b| tech.tree_get(tree, w.technology_of(Some(player), b)?))
            .map(|id| tech.is_obsolete(id) || tech.fields(id).scen_editor_obsoleted);
        let eligible = ops::is_favorite(&facts, domain, |set| {
            let set = set as i32 as usize;
            (!crate::app::unit_sets::is_empty_in(w, set))
                .then(|| crate::app::unit_sets::contains_in(w, set, facts.unit_type))
        });

        if tech.is_obsolete(node) || tech.fields(node).scen_editor_obsoleted {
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
                super::place_capture::PlacementCall::CountOwn,
            );
            let placements = owned.get_or_insert_with(|| super::place_world::owned_placements_in(w, player));
            let count = first.map_or(0, |first| super::placement::count_living(placements, first));
            if let Some(mut note) = scope {
                note.word(ClassId::to_record(first) as u32);
                note.word(count as u32);
                note.finish_placement(w);
            }
            if count <= 0 {
                continue;
            }
        }
        if eligible {
            lines.add(f.ai_kind, f.unit_type);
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
        mut selected: Option<ClassId>,
    ) -> Option<Lines> {
        use Domain::{Air, Land, Sea, Space};
        let order = if self.restore { [Air, Land, Sea, Space] } else { [Land, Sea, Air, Space] };
        while let Some(&domain) = order.get(self.index) {
            let owner = world.player_by_handle(player).expect("registered player");
            let fields = &owner.computer().expect("computer player").fields;
            let (current, default) = match domain {
                Land => (fields.favorite_land_type, known::unit::INF01_CLUBMAN),
                Sea => (fields.favorite_sea_type, known::unit::S02_STONE_FRIGATE_WAR_RAFT),
                Air => (fields.favorite_air_type, known::unit::A_FIGHTER10_SOPWITH_CAMEL_F_1),
                Space => (fields.favorite_space_type, known::unit::SP15_CAPITAL_SHIP),
            };
            if selected.is_none() {
                if self.restore && world.class(current).is_some() {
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
            if self.restore && world.class(choice.unwrap_or(current)).is_none() {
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
            lines.add(AiKind::new(kind), ClassId::new(unit));
        }
        assert_eq!(
            lines.0,
            BTreeMap::from([
                (AiKind::new(2), vec![ClassId::new(41)]),
                (AiKind::new(5), [40, 42].map(ClassId::new).to_vec())
            ])
        );
        let mut world = crate::World::new();
        let mut expected = ee_base::random::LcgRandom { seed: 31, ..Default::default() };
        world.restore_gameplay_seed(31);
        let index = expected.generate_int(0, 1);
        let at = expected.generate_int(0, index);
        assert_eq!(lines.draw(&mut world), ClassId::new(if index == 0 { 41 } else { 40 + 2 * at as u16 }));
        assert_eq!(world.gameplay_seed(), expected.seed);
    }

    #[test]
    fn resuming_an_epoch_commits_the_draw_before_the_remaining_empty_domains() {
        let mut world = crate::World::new();
        let mut owner = Box::new(crate::world::Player::new_computer());
        let f = &mut owner.computer_mut().unwrap().fields;
        f.lists = Some(Box::default());
        f.favorite_air_type = ClassId::new(10);
        f.favorite_land_type = ClassId::new(11);
        f.favorite_sea_type = ClassId::new(12);
        f.favorite_space_type = ClassId::new(13);
        let player = world.register_unplaced_player(owner);
        let mut pass = Favorites::new(false);
        assert!(pass.advance(&mut world, player, Some(ClassId::new(25))).is_none());
        assert!(pass.advance(&mut world, player, None).is_none());
        let f = &world.player_by_handle(player).unwrap().computer().unwrap().fields;
        assert_eq!(f.lists().history, [25, 12, 10, 13].map(|unit| (ClassId::new(unit), 0)));
        assert_eq!(f.favorite_land_type, ClassId::new(25));
    }

    #[test]
    fn restore_only_replaces_missing_classes_and_records_before_defaults() {
        let mut world = crate::World::new();
        let mut owner = Box::new(crate::world::Player::new_computer());
        let f = &mut owner.computer_mut().unwrap().fields;
        f.lists = Some(Box::default());
        f.favorite_air_type = ClassId::new(10);
        f.favorite_land_type = ClassId::new(11);
        f.favorite_sea_type = ClassId::new(12);
        f.favorite_space_type = ClassId::new(13);
        let player = world.register_unplaced_player(owner);
        world.unit_classes_mut().insert(crate::ids::ClassId::new(12), crate::world::UnitClass::new());
        assert!(Favorites::new(true).advance(&mut world, player, None).is_none());
        let f = &world.player_by_handle(player).unwrap().computer().unwrap().fields;
        assert_eq!(f.lists().history, [10, 11, 13].map(|unit| (ClassId::new(unit), 0)));
        assert_eq!(
            [f.favorite_land_type, f.favorite_sea_type, f.favorite_air_type, f.favorite_space_type],
            [20, 12, 72, 730].map(ClassId::new)
        );
    }
}
