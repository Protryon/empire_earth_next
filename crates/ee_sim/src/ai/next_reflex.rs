//! The computer player's reflexes (EECPReflexes.cpp before; lane A, round 3; docs/Ai/AI_LUA_VERBS.md §5): the citizen
//! militia, the danger zones and the gatherers' flight from them, the naval flight. They act on the damage events
//! (EEComputerPlayer::DamageTaken); ai.reflex turns them off and on for a seat. A child module of `next_game` (its
//! host and its reads). The danger zones stay the computer player's member (`mDangerZones`), read and written
//! in their owning World. Orders use the simulation's goal constructors.

use super::*;
use crate::cp::player_game::Cp;
use crate::unit_ids::EEUnitCategory;
use crate::unit_ids::EEUnitGoalKind;
use crate::units::player::PlayerMutation;
use crate::units::uu_tiles::{wrapping_distance_squared, Tile};
use ee_data::known;

/// `kFleeRange`, `kDangerRange`, `kHomeRange`, `kMaxRaiders`, `kDefendRange`, `kDefenders`
const FLEE_RANGE: i32 = 8;
pub(super) const DANGER_RANGE: i32 = 10;
const HOME_RANGE: i32 = 12;
const MAX_RAIDERS: i32 = 2;
const DEFEND_RANGE: i32 = 30;
const DEFENDERS: usize = 4;
/// `kMilitiaRange`, `kMilitiaTowerRange`, `kMilitiaOdds`, `kMilitiaMs`
const MILITIA_RANGE: i32 = 10;
const MILITIA_TOWER_RANGE: i32 = 12;
const MILITIA_ODDS: f32 = 1.5;
const MILITIA_MS: u32 = 4000;
/// `kNavalFleeRange`, `kNavalFleeMs`
const NAVAL_FLEE_RANGE: i32 = 12;
const NAVAL_FLEE_MS: u32 = 4000;

/// Mark retreats after orders, since each order can reenter the game.
struct Retreat {
    me: CpHandle,
    tile: [i32; 2],
    published_time: Option<u32>,
}
impl PlayerMutation for Retreat {
    type Output = ();
    fn apply_in(self, world: &mut crate::World) {
        let time = self.published_time.unwrap_or_else(|| world.saved_physics().game_time as u32);
        self.me.report_danger(world, self.tile, time, DANGER_RANGE);
    }
}

/// An installed roster is usable only after standalone admission. Staged
/// players in a game still wait for publication, even when slots exist.
pub(crate) fn enemy(
    world: &crate::World,
    me: CpHandle,
    attacker: i32,
) -> Option<(crate::world::view::WorldPublication, bool)> {
    use crate::ai::next_scan::Roster;
    let owner = world.player_by_handle(me.0)?;
    let roster = Roster::current(world)?;
    if attacker <= 0 || attacker as u64 >= roster.num_players() {
        return None;
    }
    let publication = crate::world::view::WorldPublication::for_player(Some(PlayerView::from_player(owner)));
    match roster {
        Roster::Published(_) => {
            publication.view_in(world)?;
        }
        Roster::Installed(_) => {
            // A micro-only installation may omit the computer's danger lists.
            if owner.computer()?.fields.lists.is_none() || roster.player(owner.player_id().index())?.key() != me.0 {
                return None;
            }
        }
    }
    let other = roster.player(attacker as usize)?;
    if other.key() == me.0 || PlayerView::from_player(owner).enemy(other.id() as usize) == 0 {
        return None;
    }
    Some((publication, other.player().is_human()))
}

#[derive(Clone, Copy)]
struct Fighter {
    handle: Option<UnitHandle>,
    id: u32,
    point: (i32, i32),
    health: f32,
    attack: f32,
}
impl Fighter {
    fn sample(world: &crate::World, u: &UnitView<'_>) -> Self {
        Self { handle: u.complex_key_in(world), id: u.id(), point: xy(u), health: hp(u) as f32, attack: attack_f(u) }
    }
}

struct CitizenHit<'t> {
    t: &'t WorldRead<'t>,
    me: CpHandle,
    citizen: UnitHandle,
    attacker: u32,
    militia: bool,
}

enum Response {
    Militia(Militia),
    Defend { raider: Fighter, near: Vec<(i32, UnitHandle)> },
}

impl PlayerMutation for CitizenHit<'_> {
    type Output = Option<Response>;
    fn apply_in(self, world: &mut crate::World) -> Self::Output {
        let Self { t, me, citizen: handle, attacker, militia } = self;
        let g = &G::for_seat(t, me, world)?;
        if attacker == 0 || attacker as u64 >= g.players(world) {
            return None;
        }
        let settings = g.session.switches_for(world.data().clone());
        let militia = settings.militia_on(g.id()) && militia;
        let foe = g.player_in(world, u64::from(attacker))?;
        let citizen = UnitView::from_world_handle(world, handle)?;
        if militia {
            let mut enemies = Scan::new(&foe);
            let now = g.game_time_in(world);
            if LiveNext::for_player(world, me).1.apply(|s| s.reflexes.too_soon(true, now, MILITIA_MS)) {
                return None;
            }
            let g = &G::for_seat(t, me, world)?;
            let citizen = UnitView::from_world_handle(world, handle)?;
            return militia_in(world, g, &citizen, &mut enemies).map(Response::Militia);
        }
        if !g.human_controller(&foe) && !settings.experiment(g.id(), "flee") {
            return None;
        }
        let (cx, cy) = xy(&citizen);
        {
            let mut enemies = Scan::new(&foe);
            let mut raiders = 0;
            for u in enemies.select_in(world)? {
                let Some(k) = u.class_in(world) else {
                    continue;
                };
                if u.complex_key_in(world).is_none()
                    || hp(&u) <= 0
                    || !armed(&u)
                    || is_land_building(&k)
                    || matches!(
                        k.category(),
                        EEUnitCategory::kUnitCategoryLandCitizen
                            | EEUnitCategory::kUnitCategoryNavalCitizen
                            | EEUnitCategory::kUnitCategoryAmbient
                            | EEUnitCategory::kUnitCategoryResource
                            | EEUnitCategory::kUnitCategoryProjectile
                    )
                {
                    continue;
                }
                if rm_near(&u, [cx, cy], DANGER_RANGE) {
                    raiders += 1;
                    if raiders > MAX_RAIDERS {
                        return None;
                    }
                }
            }
            if g.town_tile()
                .is_some_and(|(tx, ty)| wrapping_distance_squared([cx, cy], [tx, ty]) < HOME_RANGE * HOME_RANGE)
            {
                return None;
            }
        }
        let now = g.game_time_in(world);
        if !me.report_danger(world, [cx, cy], now, DANGER_RANGE) {
            return None;
        }
        let g = &G::for_seat(t, me, world)?;
        let attacker =
            UnitView::from_world_handle(world, handle)?.complex_unit_in(world)?.complex_fields().last_attacker?;
        let raider = UnitView::from_world_id(world, attacker)?;
        if hp(&raider) <= 0 {
            return None;
        }
        let (rx, ry) = xy(&raider);
        let mut near = Vec::new();
        let mut own = Scan::new(&g.me);
        for u in own.select_in(world)? {
            let Some(c) = u.complex_unit_in(world) else {
                continue;
            };
            if !rm_soldier(world, &u)
                || disabled(&c)
                || detached(&c)
                || c.active_goal_in(world).is_some_and(|(kind, _)| kind == Some(EEUnitGoalKind::kGoalAttackUnit))
            {
                continue;
            }
            let (ux, uy) = xy(&u);
            let distance = wrapping_distance_squared([ux, uy], [rx, ry]);
            if distance <= DEFEND_RANGE * DEFEND_RANGE {
                near.extend(c.complex_key_in(world).map(|c| (distance, c)));
            }
        }
        Some(Response::Defend { raider: Fighter::sample(world, &raider), near })
    }
}

/// `EECPRMNear` (in `long`)
fn rm_near(u: &UnitView<'_>, tile: Tile, range: i32) -> bool {
    wrapping_distance_squared(u.rts_fields().tile_or_far(), tile) <= range * range
}

/// `EECPRMIsSoldier`: a living land soldier that is not a land building
fn rm_soldier(world: &crate::World, u: &UnitView<'_>) -> bool {
    let Some(k) = u.class_in(world) else { return false };
    if u.complex_key_in(world).is_none() || hp(u) <= 0 || !armed(u) || is_land_building(&k) {
        return false;
    }
    matches!(k.category(), EEUnitCategory::kUnitCategoryLand | EEUnitCategory::kUnitCategoryLandMilitaryHero)
}

fn attack_f(u: &UnitView<'_>) -> f32 {
    attack(u).unwrap_or(0.0)
}

fn disabled(c: &UnitView<'_>) -> bool {
    c.complex_fields().is_disabled
}

fn detached(c: &UnitView<'_>) -> bool {
    c.complex_fields().is_detached_from_ai
}

fn format_f2(v: f32) -> String {
    format!("{:.2}", v as f64)
}

/// `EECPRMMilitia`: the town's answer to an attack group on its citizens when no army does it
struct Militia {
    tile: [i32; 2],
    raiders: Vec<Fighter>,
    citizens: Vec<Fighter>,
    soldiers: Vec<Fighter>,
    raider_hp: f32,
    raider_attack: f32,
    strength: f32,
    tower: bool,
    fight: bool,
    home: Option<(i32, i32)>,
}

/// Compare both forces under the same borrow as the cooldown reservation.
/// Keep the original unit order, including ties, until orders can run.
fn militia_in<'t>(world: &crate::World, g: &G<'t>, citizen: &UnitView<'_>, attacking: &mut Scan) -> Option<Militia> {
    let me = g.me_handle;
    let (x, y) = xy(citizen);
    let mut raiders = Vec::new();
    let (mut raider_hp, mut raider_attack) = (0.0f32, 0.0f32);
    let (mut citizens, mut soldiers) = (Vec::new(), Vec::new());
    let (mut hp_sum, mut attack_sum) = (0.0f32, 0.0f32);
    let mut defending = Scan::new(&g.me);
    let mut tower = None;
    let count_towers = g.session.switches_for(world.data().clone()).militia_towers_on(g.id());
    let (fight, home) = (attacking, &mut defending)
        .read_in(world, |world, (enemies, own)| {
            for u in enemies {
                if rm_soldier(world, &u) && rm_near(&u, [x, y], MILITIA_RANGE) {
                    raiders.push(Fighter::sample(world, &u));
                    raider_hp += hp(&u) as f32;
                    raider_attack += attack_f(&u);
                }
            }
            if raiders.is_empty() {
                return (false, None);
            }
            for u in own {
                let Some(c) = u.complex_unit_in(world) else { continue };
                let category = u.class_in(world).map(|k| k.category());
                if hp(&u) <= 0
                    || disabled(&c)
                    || (detached(&c)
                        && !(category == Some(EEUnitCategory::kUnitCategoryLandCitizen)
                            && me.held_for_reflex(world, c.id() as i32)))
                    || world.units().key_of_opt(c.container_id()).is_some()
                {
                    continue;
                }
                if category == Some(EEUnitCategory::kUnitCategoryLandCitizen)
                    && rm_near(&u, [x, y], MILITIA_RANGE)
                    && c.complex_fields().citizen_build_queue.is_empty()
                {
                    citizens.push(Fighter::sample(world, &c));
                    hp_sum += hp(&u) as f32;
                    attack_sum += attack_f(&u);
                } else if rm_soldier(world, &u)
                    && rm_near(&u, [x, y], DEFEND_RANGE)
                    && c.active_goal_in(world).is_none_or(|(kind, _)| kind != Some(EEUnitGoalKind::kGoalAttackUnit))
                {
                    soldiers.push(Fighter::sample(world, &c));
                    hp_sum += hp(&u) as f32;
                    attack_sum += attack_f(&u);
                }
            }
            // military.militia_towers: the own built towers within kMilitiaTowerRange count in the defence, and a raid the
            // town cannot fight sends the citizens to the nearest tower within kDefendRange instead of the far drop site
            if count_towers {
                let mut best: i32 = -1;
                for (u, c) in living(world, g.me) {
                    if !u.class_in(world).is_some_and(|class| is_tower(&class)) || !c.is_built() || !armed(&u) {
                        continue;
                    }
                    if rm_near(&u, [x, y], MILITIA_TOWER_RANGE) {
                        hp_sum += hp(&u) as f32;
                        attack_sum += attack_f(&u);
                    }
                    let (ux, uy) = xy(&u);
                    let distance = wrapping_distance_squared([ux, uy], [x, y]);
                    if distance <= DEFEND_RANGE * DEFEND_RANGE && (best < 0 || distance < best) {
                        best = distance;
                        tower = Some(xy(&u));
                    }
                }
            }
            let fight = hp_sum * attack_sum >= MILITIA_ODDS * raider_hp * raider_attack;
            if fight {
                return (true, None);
            }
            let town = g.town_tile();
            let mut home = None;
            if let Some(t) = tower.filter(|&(tx, ty)| wrapping_distance_squared([tx, ty], [x, y]) > 9) {
                home = Some(t);
            } else if let Some((tx, ty)) = town.filter(|&(tx, ty)| !rm_near(citizen, [tx, ty], HOME_RANGE)) {
                home = Some((tx, ty));
            } else {
                // the attack is at the town centre: to the drop site farthest from it
                let mut refuge: Option<UnitView<'_>> = None;
                let mut farthest: i32 = -1;
                for center in me.centers(world) {
                    let Some(u) = UnitView::from_world_handle(world, center.main) else { continue };
                    if !u.class_in(world).is_some_and(|c| is_land_building(&c)) || hp(&u) <= 0 {
                        continue;
                    }
                    let (ux, uy) = xy(&u);
                    let distance = wrapping_distance_squared([ux, uy], [x, y]);
                    if distance > farthest {
                        farthest = distance;
                        refuge = Some(u);
                    }
                }
                if let Some(r) = refuge.filter(|_| farthest > MILITIA_RANGE * MILITIA_RANGE) {
                    home = Some(xy(&r));
                }
            }
            (false, home)
        })
        .expect("both roster walks are available");
    if raiders.is_empty() {
        return None;
    }
    Some(Militia {
        tile: [x, y],
        raiders,
        citizens,
        soldiers,
        raider_hp,
        raider_attack,
        strength: hp_sum * attack_sum,
        tower: tower.is_some(),
        fight,
        home,
    })
}

fn militia(cp: &Cp<'_>, t: &WorldRead<'_>, me: CpHandle, plan: Militia, sim_world: &mut crate::World) {
    let Militia {
        tile: [x, y],
        raiders,
        mut citizens,
        soldiers,
        raider_hp,
        raider_attack,
        strength,
        tower,
        fight,
        home,
    } = plan;
    if fight {
        // the soldiers first, then only as many of the nearest citizens as the odds need
        let mut all = soldiers.clone();
        let (mut need_hp, mut need_attack) = (0.0f32, 0.0f32);
        for s in &soldiers {
            need_hp += s.health;
            need_attack += s.attack;
        }
        let mut by_distance: Vec<(i32, Fighter)> = citizens
            .iter()
            .map(|c| {
                let (cx, cy) = c.point;
                (wrapping_distance_squared([cx, cy], [x, y]), *c)
            })
            .collect();
        by_distance.sort_by_key(|e| e.0); // stable
        citizens.clear();
        for &(_, c) in &by_distance {
            if need_hp * need_attack >= MILITIA_ODDS * raider_hp * raider_attack {
                break;
            }
            citizens.push(c);
            all.push(c);
            need_hp += c.health;
            need_attack += c.attack;
        }
        for u in &all {
            let (ux, uy) = u.point;
            let mut target: Option<&Fighter> = None;
            let mut best: i32 = 0;
            for r in &raiders {
                let (rx, ry) = r.point;
                let distance = wrapping_distance_squared([rx, ry], [ux, uy]);
                if target.is_none() || distance < best {
                    target = Some(r);
                    best = distance;
                }
            }
            if let Some(unit) = u.handle {
                next_host::order_attack(cp.owner, unit, target.and_then(|t| t.handle), true, sim_world);
            }
        }
    } else {
        match home {
            None => citizens.clear(), // nowhere to run: they keep working
            Some((hx, hy)) => {
                for c in citizens.iter().filter_map(|c| c.handle) {
                    next_host::order_move(cp.owner, c, [hx, hy], sim_world);
                }
            }
        }
        if !citizens.is_empty() {
            cp.notify(
                Retreat { me, tile: [x, y], published_time: t.view_in(sim_world).map(|view| view.game_time() as u32) },
                sim_world,
            );
        }
    }
    if trace_on(cp.session()) {
        let odds = if raider_hp * raider_attack > 0.0 { strength / (raider_hp * raider_attack) } else { 0.0 };
        trace_line(
            TraceSample::capture(sim_world, me),
            None,
            "militia",
            format!(
                "{} citizens={} soldiers={} raiders={} odds={} tower={}",
                if fight { "fight" } else { "run" },
                citizens.len(),
                soldiers.len(),
                raiders.len(),
                format_f2(odds),
                tower as i32
            )
            .as_bytes(),
        );
    }
}

/// `EECPRMNoteDanger`: a citizen hit by a player's unit: the militia or a danger zone and its defenders.
pub(crate) fn next_note_danger(
    cp: &Cp<'_>,
    t: &WorldRead<'_>,
    me: CpHandle,
    citizen: UnitHandle,
    attacker: u32,
    militia_enabled: bool,
    sim_world: &mut crate::World,
) {
    let (raider, mut near) =
        match cp.notify(CitizenHit { t, me, citizen, attacker, militia: militia_enabled }, sim_world) {
            None => return,
            Some(Response::Militia(plan)) => return militia(cp, t, me, plan, sim_world),
            Some(Response::Defend { raider, near }) => (raider, near),
        };
    near.sort_by_key(|e| e.0); // stable
    let sent = near.len().min(DEFENDERS);
    for (_, c) in &near[..sent] {
        next_host::order_attack(cp.owner, *c, raider.handle, false, sim_world);
    }
    trace(
        TraceSample::capture(sim_world, me),
        None,
        "raid.defend",
        &format!("sent={sent} near={} raider={}", near.len(), raider.id),
    );
}

pub(crate) struct NavalFlight {
    origin: (i32, i32),
    docks: Option<DockSearch>,
}

struct DockSearch {
    capture: crate::units::uu_ffi::PlayerUnits,
    refuge: Option<(i32, i32)>,
}

/// Only a living warship consumes the cooldown. Pick the farthest built
/// dock in the hit's roster order, keeping the first one on a tie.
pub(crate) fn naval_flight_in(
    world: &mut crate::World,
    me: CpHandle,
    victim: UnitHandle,
    complex: UnitHandle,
) -> Option<NavalFlight> {
    let id = world.player_by_handle(me.0)?.player_id();
    let time = crate::ai::next_scan::Roster::current(world)?.time() as u32;
    let victim = UnitView::from_world_handle(world, victim)?;
    let origin = xy(&victim);
    let boat = victim.class_in(world).is_some_and(|k| k.category() == EEUnitCategory::kUnitCategoryNavalCitizen);
    let last = UnitView::from_world_handle(world, complex)?.last_attacker_id()?;
    let attacker = UnitView::from_world_id(world, last)?;
    if hp(&attacker) <= 0 || attacker.class_in(world)?.category() != EEUnitCategory::kUnitCategoryNaval {
        return None;
    }
    let (ax, ay) = xy(&attacker);
    if LiveNext::for_player(world, me).1.apply(|s| s.reflexes.too_soon(false, time, NAVAL_FLEE_MS)) {
        return None;
    }
    let docks = boat.then(|| {
        let mut handles = Vec::new();
        let capture =
            crate::units::uu_ffi::PlayerUnits::collect(world, known::unit::B_DOCK, id.raw().into(), &mut handles);
        let mut best = -1;
        let mut refuge = None;
        for d in handles.into_iter().filter_map(|h| UnitView::from_world_handle(world, h)) {
            if !d.complex_unit_in(world).is_some_and(|c| c.is_built()) || hp(&d) <= 0 {
                continue;
            }
            let (dx, dy) = xy(&d);
            let distance = wrapping_distance_squared([dx, dy], [ax, ay]);
            if distance > best {
                best = distance;
                refuge = Some((dx, dy));
            }
        }
        DockSearch { capture, refuge }
    });
    Some(NavalFlight { origin, docks })
}

/// Resume at the prefetched successor after each order. If no more
/// units can flee, report the danger in the same borrow as the last scan.
struct NavalRetreat<'s> {
    cursor: &'s mut Scan,
    me: CpHandle,
    time: Option<u32>,
    origin: (i32, i32),
    boat: bool,
    moved: bool,
}

impl PlayerMutation for NavalRetreat<'_> {
    type Output = Option<UnitHandle>;

    fn apply_in(self, world: &mut crate::World) -> Self::Output {
        let Self { cursor, me, time, origin: (x, y), boat, moved } = self;
        let next = cursor.select_in(world)?.find_map(|u| {
            let c = u.complex_unit_in(world)?;
            if hp(&u) <= 0
                || disabled(&c)
                || detached(&c)
                || world.units().key_of_opt(c.container_id()).is_some()
                || !rm_near(&u, [x, y], NAVAL_FLEE_RANGE)
            {
                return None;
            }
            let category = u.class_in(world).map(|k| k.category());
            let leaves = if boat {
                category == Some(EEUnitCategory::kUnitCategoryNavalCitizen)
            } else {
                // the land units that cannot answer a ship: citizens and melee soldiers
                category == Some(EEUnitCategory::kUnitCategoryLandCitizen)
                    || (matches!(
                        category,
                        Some(EEUnitCategory::kUnitCategoryLand | EEUnitCategory::kUnitCategoryLandMilitaryHero)
                    ) && u.stats().is_some_and(|s| s.range() < 3.0))
            };
            leaves.then(|| c.complex_key_in(world)).flatten()
        });
        if next.is_none() && moved {
            let time = time.unwrap_or_else(|| world.saved_physics().game_time as u32);
            me.report_danger(world, [x, y], time, DANGER_RANGE);
        }
        next
    }
}

/// Emit the dock search even when it found no refuge. Once movement
/// starts, resume each roster scan after the preceding order's callbacks.
pub(crate) fn next_naval_flee(
    cp: &Cp<'_>,
    t: &WorldRead<'_>,
    me: CpHandle,
    flight: NavalFlight,
    sim_world: &mut crate::World,
) {
    let Some(g) = G::for_seat(t, me, sim_world) else { return };
    let NavalFlight { origin: (x, y), docks } = flight;
    let boat = docks.is_some();
    let refuge = if let Some(search) = docks {
        search.capture.record(sim_world);
        let Some(tile) = search.refuge else { return };
        tile
    } else {
        let Some(t) = g.town_tile() else { return };
        t
    };
    let mut count = 0usize;
    let mut cursor = Scan::new(&g.me);
    if !cursor.exhausted() {
        while let Some(c) = cp.notify(
            NavalRetreat {
                cursor: &mut cursor,
                me,
                time: t.view_in(sim_world).map(|v| v.game_time() as u32),
                origin: (x, y),
                boat,
                moved: count != 0,
            },
            sim_world,
        ) {
            next_host::order_move(cp.owner, c, [refuge.0, refuge.1], sim_world);
            count += 1;
        }
    }
    trace(
        TraceSample::capture(sim_world, me),
        None,
        "navalflee",
        &format!("{} units={count}", if boat { "boats" } else { "land" }),
    );
}

/// Gather the whole response before issuing the first movement order.
pub(super) struct Flight {
    home: (i32, i32),
    zones: usize,
    run: Vec<UnitHandle>,
}

pub(super) fn flight_in<'t>(world: &crate::World, g: &G<'t>, zones: usize) -> Option<Flight> {
    if zones == 0 {
        return None;
    }
    let me = g.me_handle;
    let home = g.town_tile()?;
    let mut cursor = Scan::new(&g.me);
    let mut run = Vec::new();
    for u in (&mut cursor).select_in(world)? {
        let Some(c) = u.complex_unit_in(world) else { continue };
        if c.class_in(world).map(|k| k.category()) != Some(EEUnitCategory::kUnitCategoryLandCitizen)
            || disabled(&c)
            || hp(&u) <= 0
            || c.active_goal_in(world).is_none_or(|(kind, _)| kind != Some(EEUnitGoalKind::kGoalGather))
            || (detached(&c) && !me.held_for_reflex(world, c.id() as i32))
        {
            continue;
        }
        let (ux, uy) = xy(&c);
        if me.in_danger_range(world, [ux, uy], FLEE_RANGE) {
            run.extend(c.complex_key_in(world));
        }
    }
    (!run.is_empty()).then_some(Flight { home, zones, run })
}

impl Flight {
    pub(super) fn issue(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        me: CpHandle,
        sim_world: &mut crate::World,
    ) {
        let Self { home: (hx, hy), zones, run } = self;
        for c in &run {
            next_host::order_move(owner, *c, [hx, hy], sim_world);
        }
        trace(TraceSample::capture(sim_world, me), None, "flee", &format!("n={} zones={zones}", run.len()));
    }
}
