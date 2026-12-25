//! The hit points that an upgrade or a wonder gives.

use super::*;

/// Adjust the upgrade first. The ratio uses its unrounded value, even when
/// the stored maximum is rounded and clamped to one hit point.
pub(in crate::units) fn raise_max_hp(base: i32, max: &mut i32, factor: f32) -> Option<f32> {
    if base <= 0 {
        return None;
    }
    let bonus = base as f32 * factor;
    let ratio = (bonus + *max as f32) / *max as f32;
    // Research adds whole points. Loading may apply it before a civilization
    // bonus bought earlier. Rounding the combined total would let the parity
    // of those points change a half-point bonus on replay.
    *max = max.saturating_add(ee_base::math::um::lrintf(bonus)).max(1);
    Some(ratio)
}

pub(in crate::units) struct WonderHealth {
    pub set: i32,
    pub next: usize,
}

impl super::super::player::PlayerQuery for &mut WonderHealth {
    type Output = Option<(Option<crate::ids::StatsHandle>, ClassId, f32)>;
    fn read(self, world: &crate::World, player: Option<crate::ids::PlayerHandle>) -> Self::Output {
        use super::super::player::WonderFactors;
        use super::super::player_upgrades::{UpgradeAt, UpgradeLink};
        use super::super::player_views::InSet;
        while let Some(kind) = UpgradeAt(self.next).read(world, player) {
            let slot = self.next;
            self.next += 1;
            if let Some(ty) = kind.filter(|&ty| InSet(self.set, ty).read(world, player)) {
                let (factor, bonus) = WonderFactors(ty).read(world, player);
                let (up, kind) = UpgradeLink(slot).read(world, player);
                return Some((up, kind.unwrap_or_default(), (factor + 1.) * bonus));
            }
        }
        None
    }
}

/// Read the next applicable upgrade only after the previous roster walk
/// and any selected-unit notifications it generated have finished.
enum HealthBatch {
    Initial {
        player: Option<PlayerHandle>,
        next: usize,
    },
    #[cfg(not(test))]
    Wonder {
        player: Option<PlayerHandle>,
        scan: WonderHealth,
        add: bool,
    },
    Finished,
}

impl HealthBatch {
    pub(super) fn advance(&mut self, world: &mut crate::World) -> Option<HealthUpgrade> {
        loop {
            let (player, upgrade, unit_type, factor) = match self {
                Self::Initial { player, next } => {
                    let item = super::super::player_upgrades::next_upgrade(world, *player, *next)?;
                    *next = item.index + 1;
                    (*player, Some(item.upgrade), item.unit_type, item.factor)
                }
                #[cfg(not(test))]
                Self::Wonder { player, scan, add } => {
                    use super::super::player::PlayerQuery;
                    let (upgrade, unit_type, amount) = scan.read(world, *player)?;
                    (*player, upgrade, unit_type, if *add { amount } else { -amount })
                }
                Self::Finished => return None,
            };
            if let Some(post) = HealthUpgrade::begin(world, upgrade, unit_type, factor, player) {
                return Some(post);
            }
        }
    }

    pub(super) fn run(
        mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        mut post: Option<HealthUpgrade>,
        sim_world: &mut crate::World,
    ) {
        use super::super::eu_more::{Game, UnitRecords};
        let mut records = Game::for_owner(owner);
        loop {
            let pending = post.map(|post| {
                post.ui.deliver(sim_world);
                post.walk
            });
            post = records.records(
                |world| pending.and_then(|walk| walk.advance(world)).or_else(|| self.advance(world)),
                sim_world,
            );
            if post.is_none() {
                return;
            }
        }
    }
}

pub fn initialize_hit_points(
    owner: &dyn crate::world::game_hooks::GameWorld,
    player: Option<PlayerHandle>,
    sim_world: &mut crate::World,
) {
    HealthBatch::Initial { player, next: 0 }.run(owner, None, sim_world)
}

#[cfg(not(test))]
impl WonderHealth {
    pub(in crate::units) fn apply(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        player: Option<PlayerHandle>,
        add: bool,
        sim_world: &mut crate::World,
    ) {
        HealthBatch::Wonder { player, scan: self, add }.run(owner, None, sim_world)
    }
}

/// The cursor records the last live handle or next pending index. Resolve
/// the next entry only after an intervening UI post has completed.
pub(super) struct HealthWalk {
    pub(super) player: PlayerHandle,
    pub(super) unit_type: ClassId,
    pub(super) ratio: f32,
    pub(super) previous: Option<UnitHandle>,
    pub(super) pending: Option<usize>,
}

pub(crate) struct HealthUpgrade {
    pub(super) walk: HealthWalk,
    pub(super) ui: crate::world::ui_posts::IconRefresh,
}

impl HealthUpgrade {
    pub(crate) fn begin(
        world: &mut crate::World,
        upgrade: impl crate::ids::HandleKey<crate::ids::StatsHandle>,
        unit_type: ClassId,
        factor: f32,
        player: Option<PlayerHandle>,
    ) -> Option<Self> {
        let ratio = world.upgrade_max_hp(upgrade, factor)?;
        let player = player?;
        HealthWalk { player, unit_type, ratio, previous: None, pending: None }.advance(world)
    }

    pub(crate) fn apply(self, owner: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) {
        HealthBatch::Finished.run(owner, Some(self), sim_world);
    }
}

impl HealthWalk {
    pub(super) fn next(&mut self, w: &crate::World) -> Option<UnitHandle> {
        use crate::units::player_units::{next_pending, next_unit_in};
        if self.pending.is_none() {
            if let Some(unit) = next_unit_in(w, self.player, self.previous) {
                self.previous = Some(unit);
                return Some(unit);
            }
        }
        let index = self.pending.get_or_insert(0);
        next_pending(w.player_by_handle(self.player)?, index)
    }

    pub(super) fn linked_unit(w: &crate::World, unit: UnitHandle) -> Option<&crate::world::Unit> {
        w.units().get(w.units().get_by_handle(unit)?.unit.complex_unit?)
    }

    pub(super) fn advance(mut self, w: &mut crate::World) -> Option<HealthUpgrade> {
        while let Some(unit) = self.next(w) {
            let Some(complex) = Self::linked_unit(w, unit) else { continue };
            let kind =
                complex.unit.unit_class.and_then(|id| w.class(id)).map(|c| c.fields.unit_type).unwrap_or_default();
            let foundation = complex.rts.object_kind.is_complex() && complex.complex.is_foundation;
            let hp = complex.unit.hit_points;
            if kind != self.unit_type || hp <= 0 || foundation {
                continue;
            }
            let handle = complex.key();
            let scaled = ee_base::math::um::lrintf(hp as f32 * self.ratio).max(1);
            if let Some(ui) = crate::units::eu_body::set_points_in(w, handle, i64::from(scaled)) {
                return Some(HealthUpgrade { walk: self, ui });
            }
        }
        None
    }
}
