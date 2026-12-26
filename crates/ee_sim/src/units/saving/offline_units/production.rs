//! Queue insertion has already charged the seat. The roster owns that debit
//! and any hero reservation. Rebind by technology ID, checking the refund
//! price against installed definitions without emitting a gameplay cost event.
use super::UnitArchive;
use crate::ids::TechnologyId;
use crate::tech_tree_ids::EETechKind;
use crate::unit_ids::EEUnitCategory;
use crate::{
    ids::{ClassId, PlayerId, TechNodeId},
    tech::pricing::PreparedCost,
    world::{unit_fields::EeUnitsProductionEntry, Unit},
    World,
};
use ee_base::fs::{self, Error, FsFile, FsWrite, MemoryBuffer};
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Production {
    balance: [i32; 5],
    heroes: i32,
    current: Option<(Job, Permission)>,
    queue: Vec<(Job, i32)>,
}

// A site already paid for can still be under construction after its
// technology stops accepting new orders. The player's tree owns the bit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
enum Permission {
    Normal = 1,
    ExistingSite = 2,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Job {
    technology: TechnologyId,
    product: Option<ClassId>,
    kind: i32,
    duration: i32,
    scale: u32,
    costs: [i32; 5],
    flags: u8,
    epoch: Option<EpochProgress>,
}

// Advancing the age depends on the paying tree's progress, even with
// matching prices. The destination installs its technology tree separately.
#[derive(Clone, Debug, PartialEq, Eq)]
struct EpochProgress {
    current: i32,
    required: i32,
    earned: i32,
    counting: bool,
}

impl Job {
    fn resolve(
        world: &World,
        owner: PlayerId,
        producer: ClassId,
        technology: TechnologyId,
    ) -> Result<(TechNodeId, Self), &'static str> {
        let player = world.player(owner).ok_or("missing producer seat")?;
        let tree = player.objects.technologies.ok_or("missing production tree")?;
        let tech = world.tech();
        let id = tech.tree_get(tree, technology).ok_or("unknown production technology")?;
        let node = tech.node(id).ok_or("missing production node")?;
        let definition = tech.node_data(id).ok_or("missing production data")?;
        let data = &definition.fields;
        if data.id != technology
            || node.fields.tree != Some(tree)
            || technology.raw() <= 0
            || (data.cost_resource != 0 && data.required_statistic_value != 0)
        {
            return Err("unsupported production technology");
        }
        // Unit production uses the producer's own seat. Only research
        // dispatches a tree event, which must reach the paying player.
        // Check the explicit owner first, just as the running tree does.
        if !data.makes_unit {
            let fields = tech.tree_fields(tree);
            let matches = if fields.player.is_none() {
                fields.player_index == i32::from(owner.raw())
            } else {
                fields.player == player.key()
            };
            if !matches {
                return Err("production owner mismatch");
            }
        }
        let product = data.unit_class;
        let class = product.filter(|&id| world.class(id).is_some());
        let scale = if data.makes_unit {
            let class = class.ok_or("missing product class")?;
            let stats = player
                .objects
                .upgrades
                .get(class.index())
                .and_then(|&h| world.upgrade(h))
                .filter(|stats| stats.links.unit_class == Some(class))
                .ok_or("missing product stats")?;
            stats.fields.build_time_scale.to_bits()
        } else {
            1f32.to_bits()
        };
        let epoch = if node.is_epoch() {
            let tree = tech.tree_fields(tree);
            if data.makes_unit || tree.epoch(i64::from(technology.raw())) != Some(id) {
                return Err("invalid production epoch");
            }
            Some(EpochProgress {
                current: tree.current_epoch,
                required: node.fields.required_sol,
                earned: node.fields.current_sol,
                counting: node.fields.is_counting_sol,
            })
        } else {
            None
        };
        let costs = PreparedCost::in_world(world, id, Some(producer))
            .reservation_costs(world)
            .map(|cost| player.computer().map_or(cost, |cp| cp.fields.scale_cost(cost)));
        let flags = u8::from(data.makes_unit)
            | u8::from(node.fields.is_available) << 1
            | u8::from(node.fields.is_researched) << 2
            | u8::from(node.fields.is_obsolete) << 3
            | u8::from(class.is_none() && data.kind() != Some(EETechKind::kTechKindRepeatable)) << 4
            | u8::from(!definition.unit_classes().is_empty()) << 5
            | u8::from(world.tech_available(id)) << 6;
        Ok((id, Self { technology, product, kind: data.kind, duration: data.build_time, scale, costs, flags, epoch }))
    }

    // Non-repeatable research without a unit class takes a lock at payment.
    fn locked(&self) -> bool {
        self.flags & 16 != 0
    }

    fn building(&self, world: &World) -> bool {
        self.flags & 1 != 0
            && !self.locked()
            && self
                .product
                .and_then(|id| world.class(id))
                .is_some_and(|unit| unit.fields.category == EEUnitCategory::kUnitCategoryBuilding)
    }

    fn write(&self, file: &mut MemoryBuffer) -> fs::Result<()> {
        for value in [self.technology.raw(), ClassId::to_record(self.product), self.kind, self.duration] {
            file.write_i32(value)?;
        }
        file.write_u32(self.scale)?;
        for cost in self.costs {
            file.write_i32(cost)?;
        }
        file.write_u8(self.flags | (u8::from(self.epoch.is_some()) << 7))?;
        if let Some(entry) = &self.epoch {
            file.write_i32(entry.current)?;
            file.write_i32(entry.required)?;
            file.write_i32(entry.earned)?;
            file.write_u8(entry.counting.into())?;
        }
        Ok(())
    }

    fn read(file: &mut MemoryBuffer) -> fs::Result<Self> {
        let technology = TechnologyId::from_record(file.read_i32()?).filter(|id| id.raw() > 0).ok_or(Error::Failed)?;
        let product = ClassId::from_record(file.read_i32()?);
        let kind = file.read_i32()?;
        let duration = file.read_i32()?;
        let scale = file.read_u32()?;
        let mut costs = [0; 5];
        for value in &mut costs {
            *value = file.read_i32()?;
        }
        let flags = file.read_u8()?;
        let epoch = if flags & 128 != 0 {
            if flags & 1 != 0 {
                return Err(Error::Failed);
            }
            Some(EpochProgress {
                current: file.read_i32()?,
                required: file.read_i32()?,
                earned: file.read_i32()?,
                counting: match file.read_u8()? {
                    0 => false,
                    1 => true,
                    _ => return Err(Error::Failed),
                },
            })
        } else {
            None
        };
        Ok(Self { technology, product, kind, duration, scale, costs, flags: flags & 127, epoch })
    }
}

impl Production {
    pub(super) fn accepts_producer(&self, category: EEUnitCategory) -> bool {
        use crate::unit_ids::EEUnitCategory;
        // A citizen constructing a paid building carries its technology
        // in current_research. Its placement queue is stored separately.
        match category {
            EEUnitCategory::kUnitCategoryBuilding => !matches!(self.current, Some((_, Permission::ExistingSite))),
            EEUnitCategory::kUnitCategoryLandCitizen => {
                self.queue.is_empty()
                    && self.current.as_ref().is_some_and(|(job, _)| job.flags & 1 != 0 && !job.locked())
            }
            _ => false,
        }
    }

    fn jobs(&self) -> impl Iterator<Item = (&Job, Permission)> {
        self.current
            .iter()
            .map(|(job, permission)| (job, *permission))
            .chain(self.queue.iter().map(|(job, _)| (job, Permission::Normal)))
    }

    pub(super) fn collect_locks(
        &self,
        owner: PlayerId,
        locks: &mut BTreeSet<(PlayerId, TechnologyId)>,
    ) -> Result<(), &'static str> {
        for (job, _) in self.jobs().filter(|(job, _)| job.locked()) {
            if !locks.insert((owner, job.technology)) {
                return Err("duplicate exclusive research");
            }
        }
        Ok(())
    }

    pub(super) fn capture(world: &World, unit: &Unit) -> Result<Option<Box<Self>>, &'static str> {
        let cx = &unit.complex;
        let current = cx.current_research.filter(|technology| technology.raw() != 0);
        if current.is_none() && cx.build_queue.is_empty() {
            return Ok(None);
        }
        let owner = unit.rts.player.ok_or("unowned producer")?;
        let seat = world.player(owner).ok_or("missing producer")?;
        let kind =
            world.class(unit.unit.unit_class.ok_or("classless producer")?).ok_or("unknown producer")?.fields.unit_type;
        let resolve = |technology| {
            let (node, job) = Job::resolve(world, owner, kind, technology)?;
            let permission = if world.tech().fields(node).is_allowed != job.locked() {
                Permission::Normal
            } else if job.building(world) {
                Permission::ExistingSite
            } else {
                return Err("invalid paid production permission");
            };
            Ok((job, permission))
        };
        let current = current.map(resolve).transpose()?;
        let mut queue = Vec::new();
        for entry in &cx.build_queue {
            if !matches!(entry.flag, 0 | 1) {
                return Err("invalid production flag");
            }
            let (job, Permission::Normal) = resolve(entry.technology)? else {
                return Err("unavailable queued building");
            };
            queue.push((job, entry.flag));
        }
        Ok(Some(Box::new(Self {
            balance: std::array::from_fn(|i| seat.saved.resource_caps[i + 2]),
            heroes: seat.fields.num_heroes_in_production,
            current,
            queue,
        })))
    }
    pub(super) fn apply(&self, fields: &mut crate::world::unit_fields::EeUnitsComplexUnitFields) {
        if let Some((job, _)) = &self.current {
            fields.current_research = Some(job.technology);
        }
        fields.build_queue = self
            .queue
            .iter()
            .map(|(job, flag)| EeUnitsProductionEntry { technology: job.technology, flag: *flag })
            .collect();
    }
    pub(super) fn write(&self, file: &mut MemoryBuffer) -> fs::Result<()> {
        for value in self.balance {
            file.write_i32(value)?;
        }
        file.write_i32(self.heroes)?;
        if let Some((job, permission)) = &self.current {
            file.write_u8(*permission as u8)?;
            job.write(file)?;
        } else {
            file.write_u8(0)?;
        }
        file.write_u32(self.queue.len().try_into().map_err(|_| Error::Failed)?)?;
        for (job, flag) in &self.queue {
            job.write(file)?;
            file.write_u8(*flag as u8)?;
        }
        Ok(())
    }
    pub(super) fn read(file: &mut MemoryBuffer, cleared: bool) -> fs::Result<Self> {
        let mut balance = [0; 5];
        for value in &mut balance {
            *value = file.read_i32()?;
        }
        let heroes = file.read_i32()?;
        let current = match file.read_u8()? {
            0 => None,
            1 if !cleared => Some((Job::read(file)?, Permission::Normal)),
            2 if !cleared => Some((Job::read(file)?, Permission::ExistingSite)),
            _ => return Err(Error::Failed),
        };
        let mut queue = Vec::new();
        for _ in 0..file.read_u32()? {
            let job = Job::read(file)?;
            let flag = file.read_u8()?;
            if flag > 1 {
                return Err(Error::Failed);
            }
            queue.push((job, i32::from(flag)));
        }
        if current.is_none() && queue.is_empty() {
            return Err(Error::Failed);
        }
        Ok(Self { balance, heroes, current, queue })
    }
}

impl UnitArchive {
    pub(super) fn production_locks(&self, world: &World) -> Result<BTreeSet<TechNodeId>, &'static str> {
        let mut locks = BTreeSet::new();
        for row in self.rows.values() {
            let Some(jobs) = row.idle.as_ref().and_then(|cx| cx.jobs.as_ref()) else {
                continue;
            };
            let owner = row.binding.owner;
            let seat = world.player(owner).ok_or("missing producer seat")?;
            let kind = row.binding.class.as_ref().ok_or("missing producer class")?.kind;
            if jobs.balance != seat.saved.resource_caps[2..] || jobs.heroes != seat.fields.num_heroes_in_production {
                return Err("production ledger mismatch");
            }
            for (saved, permission) in jobs.jobs() {
                let (node, live) = Job::resolve(world, owner, kind, saved.technology)?;
                if &live != saved {
                    return Err("production definition mismatch");
                }
                if saved.locked() {
                    if !locks.insert(node) {
                        return Err("shared production tree between seats");
                    }
                } else {
                    let allowed = world.tech().fields(node).is_allowed;
                    match permission {
                        Permission::Normal if allowed => {}
                        Permission::ExistingSite if !allowed && live.building(world) => {}
                        _ => return Err("production permission mismatch"),
                    }
                }
            }
        }
        Ok(locks)
    }
}
