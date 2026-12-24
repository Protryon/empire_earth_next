//! The computer players' trace lines beyond the decisions (EECPTrace.cpp before; lane A, round 3; docs/Ai/AI_RESEARCH.md
//! §5): the stats lines every 30 game s, the losses' counters and the unit.death line, the income and the TEST ONLY
//! spending, the real-time profile, the sim hash line every 10 game s, the computer players' share of the
//! out-of-synch checksum and its TEST ONLY dump. A child module of `next_game`.

use super::*;
use crate::ai::trace_stats::{counters, with_stats, MAX_TRACED};
use crate::game_ids::ResourceType;
use crate::unit_ids::EEUnitActionID;
use crate::unit_ids::EEUnitGoalKind;
use crate::unit_ids::{Domains, EEUnitCategory};
use ee_data::known;

/// `EECPIsBuildingCategory`
fn building_category(c: EEUnitCategory) -> bool {
    matches!(
        c,
        EEUnitCategory::kUnitCategoryBuilding
            | EEUnitCategory::kUnitCategoryNavalBuilding
            | EEUnitCategory::kUnitCategoryMiningBuilding
            | EEUnitCategory::kUnitCategoryGate
            | EEUnitCategory::kUnitCategoryFortress
            | EEUnitCategory::kUnitCategoryBuildingPriest
            | EEUnitCategory::kUnitCategorySpaceBuilding
    )
}

fn unit_goal_name(world: &crate::World, c: &UnitView<'_>) -> &'static str {
    match c.active_goal_in(world) {
        None => "none",
        Some((k, _)) => match k {
            Some(EEUnitGoalKind::kGoalLocation) => "move",
            Some(EEUnitGoalKind::kGoalAttackUnit) => "attack",
            Some(EEUnitGoalKind::kGoalAttackGround) => "attack_ground",
            Some(EEUnitGoalKind::kGoalPatrol) => "patrol",
            Some(EEUnitGoalKind::kGoalExplore) => "explore",
            Some(EEUnitGoalKind::kGoalGather) => "gather",
            Some(EEUnitGoalKind::kGoalLoadGarrison) => "garrison",
            _ => "other",
        },
    }
}

/// `(long)sqrt((double)(dx * dx + dy * dy))` (the squares in `long`)
fn tiles(ax: i32, ay: i32, bx: i32, by: i32) -> i32 {
    let (dx, dy) = (ax.wrapping_sub(bx), ay.wrapping_sub(by));
    (dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy)) as f64).sqrt() as i32
}

enum LossKind {
    Citizen,
    Building,
    Unit,
}

/// Keep the output owned, so file and debugger writes occur after the
/// unit removal has released its borrow of the player's script memory.
pub(crate) struct DeathTrace {
    sample: crate::ai::trace_line::TraceSample,
    text: String,
    kind: LossKind,
}

impl DeathTrace {
    pub(crate) fn write(self) {
        let (manager, event) = match self.kind {
            LossKind::Citizen => (NEXT, "next.death"),
            LossKind::Building => (Some("cp"), "building.lost"),
            LossKind::Unit => (Some("cp"), "unit.death"),
        };
        self.sample.write(manager, event.as_bytes(), cstr(self.text.as_bytes()).as_bytes());
    }
}

fn distance_from_town(town: Option<(i32, i32)>, x: i32, y: i32) -> i32 {
    town.filter(|_| x != NO_TILE).map_or(-1, |(tx, ty)| tiles(x, y, tx, ty))
}

fn soldier_lost(
    world: &crate::World,
    session: &Session,
    town: Option<(i32, i32)>,
    u: &UnitView<'_>,
    c: &UnitView<'_>,
    killer: Option<UnitView<'_>>,
) -> String {
    let (x, y) = xy(u);
    let from_town = distance_from_town(town, x, y);
    let goal = unit_goal_name(world, c);
    let (mut kp, mut kc, mut kd, mut kind) = (-1 as i32, -1 as i32, -1 as i32, '-');
    let (mut kgoal, mut ktarget) = ("-", '-');
    if let Some((k, kclass)) = killer.as_ref().and_then(|k| Some((k, k.class_in(world)?))) {
        kp = k.player_in(world).map_or(-1, |p| p.id() as i32);
        kc = kclass.unit_type().raw() as i32;
        let (kx, ky) = xy(k);
        if kx != NO_TILE && x != NO_TILE {
            kd = tiles(kx, ky, x, y);
        }
        kind = if kp == 0 {
            'a'
        } else if is_building(&kclass) {
            if is_tower(&kclass) {
                't'
            } else {
                'b'
            }
        } else if kclass.category() == EEUnitCategory::kUnitCategoryLandCitizen {
            'c'
        } else if domains(&kclass).has(Domains::SEA) {
            'n'
        } else {
            's'
        };
    }
    if let Some((k, (gk, _))) = killer.as_ref().and_then(|k| Some((k, k.active_goal_in(world)?))) {
        kgoal = match gk {
            Some(EEUnitGoalKind::kGoalAttackUnit) => "attack",
            Some(EEUnitGoalKind::kGoalLocation) => "move",
            _ => "other",
        };
        if gk == Some(EEUnitGoalKind::kGoalAttackUnit) {
            if let Some(tc) = crate::ai::next_scan::citizen_target(world, k).and_then(|t| t.class_in(world)) {
                ktarget = if is_building(&tc) {
                    'b'
                } else if tc.category() == EEUnitCategory::kUnitCategoryLandCitizen {
                    'c'
                } else if domains(&tc).has(Domains::SEA) {
                    'n'
                } else {
                    's'
                };
            }
        }
    }
    let name = u.class_in(world).map_or(Vec::new(), |k| class_name(session, k.unit_type().raw() as i32));
    let kname = if kc >= 0 { String::from_utf8_lossy(&class_name(session, kc)).into_owned() } else { "-".to_string() };
    // A crowded tile can contain several identical soldiers dying on the
    // same tick. Match the combat hit by both IDs before crediting a raid.
    let last = killer.as_ref().map_or(0, |a| a.id());
    format!(
        "unit={} x={x} y={y} d={from_town} goal={goal} killer={kp}:{kname}:{kind} kd={kd} kgoal={kgoal}:{ktarget} \
             sub=-1:-1:-1:-1:-1 grp=-1:-1 id={} last={last}",
        String::from_utf8_lossy(&name),
        u.id()
    )
}

/// Observe the same unit and goal generation as the taken notification.
pub(crate) fn unit_lost(world: &crate::World, me: CpHandle, unit: crate::ids::UnitHandle) -> Option<DeathTrace> {
    let (player, objects) = me.select_in(world)?;
    let view = PlayerView::from_player(player);
    let roster = WorldView::from_world(world)?;
    let time = roster.game_time() as u32;
    let session = player.ai_session();
    let id = view.id();
    if id as usize >= MAX_TRACED || !trace_on(session) {
        return None;
    }
    let u = UnitView::from_world_handle(world, unit)?;
    let k = u.class_in(world)?;
    let c = u.complex_unit_in(world)?;
    let category = k.category();
    let killer = c.last_attacker_id().and_then(|id| UnitView::from_world_id(world, id));
    let town = objects.placement.as_ref().and_then(|place| {
        let [x, y] = place.town_tile();
        (x != NO_TILE).then_some((x, y))
    });
    if category == EEUnitCategory::kUnitCategoryLandCitizen || category == EEUnitCategory::kUnitCategoryNavalCitizen {
        let by = match killer {
            None => 2,
            Some(k) if k.player_in(world).is_some_and(|p| p.id() != 0) => 0,
            Some(_) => 1,
        };
        let near = town.map(|(tx, ty)| {
            let (x, y) = xy(&u);
            let (dx, dy) = (x.wrapping_sub(tx), y.wrapping_sub(ty));
            let sq = dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy));
            if sq < 225 {
                0
            } else if sq < 900 {
                1
            } else {
                2
            }
        });
        counters(world, id, |n| {
            n.lost[0] += 1;
            n.lost_by[by] += 1;
            if let Some(k) = near {
                n.lost_near[k] += 1;
            }
        });
        if objects.has_strategy() {
            let epoch = view.epoch_in(world).unwrap_or(-1);
            let text = citizen_death(
                world,
                roster,
                view,
                &u,
                &c,
                category == EEUnitCategory::kUnitCategoryNavalCitizen,
                epoch,
            );
            return Some(DeathTrace {
                sample: crate::ai::trace_line::TraceSample::from_player(world, time, Some(view)),
                text,
                kind: LossKind::Citizen,
            });
        }
    } else if building_category(category) {
        counters(world, id, |n| n.lost[1] += 1);
        // A departure can also be a capture or a removal. Keep the last
        // attacker separate from evidence of damage in the combat log.
        let (x, y) = xy(&u);
        let cls = k.unit_type().raw();
        let name = class_name(session, cls.into());
        let last = killer.as_ref().map_or(0, |a| a.id());
        let last_owner = killer.as_ref().and_then(|a| a.player_in(world)).map_or(-1, |p| p.id() as i32);
        let text = format!(
            "unit={} id={} cls={cls} x={x} y={y} d={} built={} hp={} amount={} last={last} last_owner={last_owner}",
            String::from_utf8_lossy(&name),
            u.id(),
            distance_from_town(town, x, y),
            i32::from(c.is_built()),
            u.hit_points(),
            u.resource_amount()
        );
        return Some(DeathTrace {
            sample: crate::ai::trace_line::TraceSample::from_player(world, time, Some(view)),
            text,
            kind: LossKind::Building,
        });
    } else if category == EEUnitCategory::kUnitCategoryProjectile {
        return None;
    } else {
        counters(world, id, |n| n.lost[2] += 1);
    }
    Some(DeathTrace {
        kind: LossKind::Unit,
        sample: crate::ai::trace_line::TraceSample::from_player(world, time, Some(view)),
        text: soldier_lost(world, session, town, &u, &c, killer),
    })
}

fn act_slot(act: EEUnitActionID) -> usize {
    match act {
        EEUnitActionID::kActionGatherResource => 0,
        EEUnitActionID::kActionDropoffResource => 1,
        EEUnitActionID::kActionMoveToResource => 2,
        EEUnitActionID::kActionMoveToStorage => 3,
        EEUnitActionID::kActionMoveToWaitingArea => 4,
        EEUnitActionID::kActionIdle | EEUnitActionID::kActionInvalid => 5,
        _ => 6,
    }
}

fn food_slot(k: &ClassView<'_>) -> usize {
    let t = k.unit_type();
    let f = k.family();
    if t == known::unit::RES_FORAGE_BUSH {
        0
    } else if f == known::family::ANIMAL {
        1
    } else if f == known::family::FISH || t == known::unit::RES_FISH {
        2
    } else if t == known::unit::B_FARM || t == known::unit::B_ROBOTIC_FARM {
        3
    } else {
        4
    }
}

fn five(v: &[i32]) -> String {
    format!("{}/{}/{}/{}/{}", v[0], v[1], v[2], v[3], v[4])
}

/// All list and goal lookups in a report use one roster. Only numeric
/// observations survive the read, so logging and economy capture run later.
pub(super) struct Activity {
    trace_spending: bool,
    id: u32,
    cap: i32,
    limit: i32,
    epoch: i32,
    citizens: i32,
    idle: i32,
    free: usize,
    gatherers: [i32; ResourceType::IRON.index() + 1],
    buildings: i32,
    unfinished: i32,
    other: i32,
    sites: [u32; ResourceType::IRON.index() + 1],
    mining: i32,
    centres: usize,
    mean: [i32; ResourceType::IRON.index() + 1],
    trips: [i32; ResourceType::IRON.index() + 1],
    far: [i32; ResourceType::IRON.index() + 1],
    dropoff: i32,
    drop_sites: [i32; 3],
    no_drop: [i32; ResourceType::IRON.index() + 1],
    acts: [i32; 7],
    top_other: i32,
    food: [i32; 5],
    goals: [i32; 16],
    builders: [i32; 6],
    build_class: i32,
    other_action: i32,
    other_health: i32,
}

impl Activity {
    fn read(world: &crate::World, player: PlayerView<'_>, me: CpHandle) -> Self {
        let (mut citizens, mut buildings, mut other, mut unfinished, mut idle) = (0 as i32, 0, 0, 0, 0);
        let mut gatherers = [0 as i32; ResourceType::IRON.index() + 1];
        let mut food = [0 as i32; 5];
        let mut goals = [0 as i32; 16];
        let mut builders = [0 as i32; 6];
        let (mut build_class, mut other_action, mut other_health) = (-1 as i32, -1 as i32, -1 as i32);
        let mut gathered: Vec<UnitView<'_>> = Vec::new();
        let mut other_acts: BTreeMap<i32, i32> = BTreeMap::new();
        let mut acts = [0 as i32; 7];
        let mut stores: Vec<UnitView<'_>> = Vec::new();
        let mut drop_sites = [0 as i32; 3];
        let mut free = 0usize;
        for (unit, c) in living(world, player) {
            let Some(k) = unit.class_in(world) else { continue };
            let category = k.category();
            if category == EEUnitCategory::kUnitCategoryLandCitizen
                || category == EEUnitCategory::kUnitCategoryNavalCitizen
            {
                citizens += 1;
                let goal = c.active_goal_in(world);
                if category == EEUnitCategory::kUnitCategoryLandCitizen
                    && xy(&c).0 != NO_TILE
                    && goal.is_none_or(|(gk, _)| gk == Some(EEUnitGoalKind::kGoalGather))
                {
                    free += 1;
                }
                goals[match goal {
                    None => 0,
                    Some((gk, _)) => gk.map_or(0, |gk| gk as usize),
                }] += 1;
                if goal.is_some_and(|(gk, _)| gk == Some(EEUnitGoalKind::kGoalBuildRepair)) {
                    let target = crate::units::build::active_target_in(world, &c);
                    let built = target.as_ref().and_then(|t| t.complex_unit_in(world)).is_some_and(|tc| tc.is_built());
                    builders[built as usize] += 1;
                    if !built && build_class < 0 {
                        if let Some(tk) = target.as_ref().and_then(|t| t.class_in(world)) {
                            build_class = tk.unit_type().raw() as i32;
                        }
                    }
                    let action = c.command_type();
                    builders[match action {
                        EEUnitActionID::kActionBuildBuilding => 2,
                        EEUnitActionID::kActionRepairBuilding => 3,
                        EEUnitActionID::kActionMoveToRepairSite => 4,
                        _ => 5,
                    }] += 1;
                    if !matches!(
                        action,
                        EEUnitActionID::kActionBuildBuilding
                            | EEUnitActionID::kActionRepairBuilding
                            | EEUnitActionID::kActionMoveToRepairSite
                    ) && other_action < 0
                    {
                        if let Some(t) = &target {
                            other_action = action as i32;
                            other_health = um::lrintf(hp(t) as f32) as i32;
                        }
                    }
                }
                match goal {
                    None => idle += 1,
                    Some((Some(EEUnitGoalKind::kGoalGather), _)) => {
                        let resource = crate::ai::next_scan::citizen_target(world, &c);
                        let rtype = resource.as_ref().map_or(ResourceType::NONE, |r| r.resource_type());
                        let in_range = (ResourceType::FOOD..=ResourceType::IRON).contains(&rtype);
                        gatherers[if in_range { rtype.index() } else { 0 }] += 1;
                        if let Some(r) = resource.filter(|_| in_range) {
                            gathered.push(r);
                        }
                        let act = c.command_type();
                        acts[act_slot(act)] += 1;
                        if act_slot(act) == 6 {
                            *other_acts.entry(act as i32).or_default() += 1;
                        }
                        if rtype == ResourceType::FOOD {
                            if let Some(rk) = resource.and_then(|r| r.class_in(world)) {
                                food[food_slot(&rk)] += 1;
                            }
                        }
                    }
                    Some((Some(EEUnitGoalKind::kGoalAttackUnit), _)) => food[1] += 1, // a citizen attacking: hunting
                    Some(_) => {}
                }
            } else if building_category(category) {
                buildings += 1;
                let ut = k.unit_type();
                if c.is_built() && is_drop_site(&k) {
                    stores.push(c);
                }
                if c.is_built() {
                    if ut == known::unit::B_SETTLEMENT {
                        drop_sites[0] += 1;
                    } else if ut == known::unit::B_TOWN_CENTER || ut == known::unit::B_CAPITOL {
                        drop_sites[1] += 1;
                    } else if ut == known::unit::B_GRANARY {
                        drop_sites[2] += 1;
                    }
                }
                if !c.is_built() {
                    unfinished += 1;
                }
            } else {
                other += 1;
            }
        }
        let epoch = player.tech_tree_in(world).map_or(-1, |t| t.current_epoch() as i32);
        // the resource units the player's resource centres hold, by resource
        let (ready_drops, centres, sites) = {
            let mut sites = [0u32; ResourceType::IRON.index() + 1];
            let (drops, centers) = resources_in(world, player, me);
            let count = centers.len();
            for center in centers {
                for u in center.units.into_iter().filter_map(|h| UnitView::from_world_handle(world, h)) {
                    let r = u.resource_type();
                    if (ResourceType::FOOD..=ResourceType::IRON).contains(&r) && hp(&u) > 0 {
                        sites[r.index()] += 1;
                    }
                }
            }
            (drops, count, sites)
        };
        let mining: i32 = player.player().fields.mining_limit;
        // the mean distance from each gatherer's resource to the nearest built drop site that takes it, by resource
        let mut trip = [0.0f64; ResourceType::IRON.index() + 1];
        let mut trips = [0 as i32; ResourceType::IRON.index() + 1];
        let mut far = [0 as i32; ResourceType::IRON.index() + 1];
        let mut no_drop = [0 as i32; ResourceType::IRON.index() + 1];
        let dropoff = player.computer_fields().get().drop_off_distance;
        // No orders are issued during this report. Read each store and
        // resource position once instead of resolving every pair of handles.
        let stores: Vec<_> = stores
            .into_iter()
            .map(|store| {
                let takes = store.class_in(world).map_or(ResourceType::NONE, |class| class_resource(&class));
                let [x, y, _] = store.location();
                (takes, [x, y])
            })
            .collect();
        for r in &gathered {
            let rtype = r.resource_type();
            let to = match r.complex_unit_in(world) {
                Some(complex) => {
                    let [x, y, _] = complex.location();
                    [x, y]
                }
                None => {
                    let (x, y) = r.tile_xy();
                    [x as i32 as f32, y as i32 as f32]
                }
            };
            let mut best = -1.0f32;
            for &(takes, from) in &stores {
                if takes != ResourceType::ANY && takes != rtype {
                    continue;
                }
                let d = crate::units::unit_geom::distance_squared_y_first(from, to);
                if best < 0.0 || d < best {
                    best = d;
                }
            }
            if best < 0.0 {
                continue;
            }
            let k = r.class_in(world);
            let t = k.as_ref().map(|k| k.unit_type());
            let f = k.as_ref().map(|k| k.family());
            if f != Some(known::family::ANIMAL)
                && f != Some(known::family::FISH)
                && !matches!(t, Some(known::unit::RES_FISH | known::unit::B_FARM | known::unit::B_ROBOTIC_FARM))
            {
                let (x, y) = xy(r);
                let ready = if rtype == ResourceType::WOOD {
                    drop_in(&ready_drops.regular, x, y, WOOD_SLACK)
                } else {
                    let sites = if rtype == ResourceType::FOOD { &ready_drops.food } else { &ready_drops.regular };
                    r.tile_in(world).is_some() && drop_in(sites, x, y, DROP_SLACK)
                };
                if !ready {
                    no_drop[rtype.index()] += 1;
                }
            }
            let length = (best as f64).sqrt();
            let rtype = rtype.index();
            trip[rtype] += length;
            trips[rtype] += 1;
            if length > dropoff as f64 {
                far[rtype] += 1;
            }
        }
        let mut mean = [0 as i32; ResourceType::IRON.index() + 1];
        for r in 0..mean.len() {
            mean[r] = if trips[r] > 0 { (trip[r] / trips[r] as f64 + 0.5) as i32 } else { -1 };
        }
        let (mut top_other, mut top_count) = (-1 as i32, 0 as i32);
        for (&a, &n) in &other_acts {
            if n > top_count {
                top_count = n;
                top_other = a;
            }
        }
        Self {
            id: player.id(),
            trace_spending: player
                .player()
                .ai_session()
                .switches_for(world.data().clone())
                .experiment(u64::from(player.id()), "spending"),
            cap: player.computer_fields().get().population_cap,
            limit: crate::units::player_econ::base_population_limit(world, player.player()),
            epoch,
            citizens,
            idle,
            free,
            gatherers,
            buildings,
            unfinished,
            other,
            sites,
            mining,
            centres,
            mean,
            trips,
            far,
            dropoff,
            drop_sites,
            no_drop,
            acts,
            top_other,
            food,
            goals,
            builders,
            build_class,
            other_action,
            other_health,
        }
    }
}

/// `EECPTraceStats`: the stats lines per player every 30 game s (trace on).
impl Activity {
    pub(super) fn sample(world: &crate::World, player: &crate::world::Player, time: u32) -> Option<Self> {
        let player = PlayerView::from_player(player);
        crate::world::view::WorldPublication::for_player(Some(player)).view_in(world)?;
        let id = player.id();
        if id as usize >= MAX_TRACED {
            return None;
        }
        let due = counters(world, id, |c| {
            if c.next_stats > time.wrapping_add(30000) {
                c.next_stats = 0; // a new game in the same process
            }
            if time < c.next_stats {
                return false;
            }
            c.next_stats = time.wrapping_add(30000);
            true
        });
        due.then(|| Self::read(world, player, CpHandle(player.key())))
    }

    pub(super) fn write_losses(&self, host: &dyn TickHost, me: CpHandle) {
        let id = self.id;
        let (lost, lost_near, lost_by) = host.edit(|world| {
            counters(world, id, |n| {
                let v = (n.lost, n.lost_near, n.lost_by);
                n.lost = [0; 3];
                n.lost_near = [0; 3];
                n.lost_by = [0; 3];
                v
            })
        });
        trace_line(
            sample(host, me),
            None,
            "losses",
            format!(
                "citizens={} buildings={} other={} citizens_by_distance={}/{}/{} citizens_by_killer={}/{}/{}",
                lost[0], lost[1], lost[2], lost_near[0], lost_near[1], lost_near[2], lost_by[0], lost_by[1], lost_by[2]
            )
            .as_bytes(),
        );
    }
    pub(super) fn write(self, host: &dyn TickHost, me: CpHandle, population: i64) {
        let Activity {
            trace_spending,
            id,
            cap,
            limit,
            epoch,
            citizens,
            idle,
            free,
            gatherers,
            buildings,
            unfinished,
            other,
            sites,
            mining,
            centres,
            mean,
            trips,
            far,
            dropoff,
            drop_sites,
            no_drop,
            acts,
            top_other,
            food,
            goals,
            builders,
            build_class,
            other_action,
            other_health,
        } = self;
        trace_line(
            sample(host, me),
            None,
            "stats",
            format!(
                "epoch={epoch} pop={} cap={} limit={} citizens={citizens} idle={idle} free={free} gather={}/{} \
             buildings={buildings} unfinished={unfinished} other={other}",
                population,
                cap,
                limit,
                five(&gatherers[2..7]),
                gatherers[0]
            )
            .as_bytes(),
        );
        trace_line(
            sample(host, me),
            None,
            "sites",
            format!(
                "units={}/{}/{}/{}/{} limit={mining} centers={centres}",
                sites[2], sites[3], sites[4], sites[5], sites[6]
            )
            .as_bytes(),
        );
        trace_line(
            sample(host, me),
            None,
            "trips",
            format!(
                "mean={} n={} far={} dropoff={dropoff} settlements={} towncenters={} granaries={} nodrop={}",
                five(&mean[2..7]),
                five(&trips[2..7]),
                five(&far[2..7]),
                drop_sites[0],
                drop_sites[1],
                drop_sites[2],
                five(&no_drop[2..7])
            )
            .as_bytes(),
        );
        trace_line(
            sample(host, me),
            None,
            "gatheract",
            format!(
                "gather={} dropoff={} to_resource={} to_storage={} waiting={} idle={} other={} top_other={top_other}",
                acts[0], acts[1], acts[2], acts[3], acts[4], acts[5], acts[6]
            )
            .as_bytes(),
        );
        let income = host.edit(|world| counters(world, id, |n| n.income));
        trace_line(
            sample(host, me),
            None,
            "income",
            format!("got={} gatherers={}", five(&income[2..7]), five(&trips[2..7])).as_bytes(),
        );
        if trace_spending {
            // TEST ONLY: what was bought since the last line
            const KINDS: [&str; 8] =
                ["citizens", "soldiers", "buildings", "techs", "epochs", "boats", "improve", "other"];
            let spend = host.edit(|world| counters(world, id, |n| std::mem::take(&mut n.spend)));
            let mut line = String::new();
            for k in 0..8 {
                if line.len() >= 900 {
                    break;
                }
                line.push_str(&format!("{}{}={}", if k > 0 { " " } else { "" }, KINDS[k], five(&spend[k])));
            }
            truncate(&mut line, 1023);
            trace_line(sample(host, me), None, "spend", line.as_bytes());
        }
        host.edit(|world| counters(world, id, |n| n.income = [0; ResourceType::IRON.index() + 1]));
        trace_line(
            sample(host, me),
            None,
            "food",
            format!(
            "bush={} hunt={} fish={} farm={} other={} goals gather={} build={} move={} attack={} garrison={} none={}",
            food[0], food[1], food[2], food[3], food[4], goals[6], goals[4], goals[1], goals[2], goals[12], goals[0]
        )
            .as_bytes(),
        );
        trace_line(
            sample(host, me),
            None,
            "builders",
            format!(
                "unbuilt={} built={} act build={} repair={} move={} other={} cls={build_class} \
             other_action={other_action} other_hp={other_health}",
                builders[0], builders[1], builders[2], builders[3], builders[4], builders[5]
            )
            .as_bytes(),
        );
    }
}

/// `EECPTraceProfile`: the AI's real time per player: every 60 game s the sum and the largest single update.
pub(crate) fn trace_profile(world: &crate::World, player: u32, time: u32, microseconds: i64) {
    if !trace_on(&world.ai_session) || player as usize >= MAX_TRACED {
        return;
    }
    let line = counters(world, player, |c| {
        c.profile_sum = c.profile_sum.wrapping_add(microseconds);
        c.profile_count = c.profile_count.wrapping_add(1);
        if microseconds > c.profile_max {
            c.profile_max = microseconds;
        }
        if c.next_profile > time.wrapping_add(60000) {
            c.next_profile = 0; // a new game in the same process
        }
        if time < c.next_profile {
            return None;
        }
        c.next_profile = time.wrapping_add(60000);
        let line = format!(
            "EE-AIPROF {time} p{player} updates={} sum_us={} max_us={}\n",
            c.profile_count, c.profile_sum, c.profile_max
        );
        c.profile_sum = 0;
        c.profile_max = 0;
        c.profile_count = 0;
        Some(line)
    });
    if let Some(line) = line {
        let c = cstr(line.as_bytes());
        debug_out(&c);
    }
}

/// Unit checksums precede physics counters and AI checksum. Only the
/// formatted line crosses the borrow boundary to the debugger.
pub(super) fn tick_line(world: &crate::World, time: u32, inputs: &i32) -> Option<String> {
    if !trace_on(&world.ai_session) || !with_stats(world, |s| s.hash_due(time)) {
        return None;
    }
    let (count, units) = crate::units::us_check::chain_hash(world);
    let published = WorldView::from_world(world);
    let installed = published.is_none() && world.ai_schedule.installed;
    let current = if installed {
        world.saved_physics().current_tick
    } else {
        published.and_then(|view| view.physics()).map_or(0, |r| r.current_tick as u32)
    };
    let hash = crate::ai::next_sync::TraceHash {
        time,
        units: [current, count, units],
        seed: world.gameplay_seed(),
        inputs: *inputs,
    };
    let checksum = if installed { crate::ai::installed_checksum(world) } else { crate::ai::checksum(world) };
    Some(hash.line(checksum))
}

/// Per-player checksum inputs for EE-SIM's state dump.
pub fn out_of_synch_dump(world: &crate::World) -> Vec<u8> {
    let mut text = next_host::areas_line(world);
    if let Some(view) = WorldView::from_world(world) {
        let players = view.published_players().map(|player| player.key());
        crate::ai::next_sync::sync_state_in(world, players, Some(&mut text));
    } else if world.ai_schedule.installed {
        crate::ai::next_sync::sync_installed(world, Some(&mut text));
    }
    text
}
