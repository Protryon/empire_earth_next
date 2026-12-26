//! Standalone projectile section. All identities are unit save IDs, active
//! graphic table indices and logical effect handles. Records are newest first.
//! The saved definition already identifies square and circular icons. Their
//! pending count lives on the complex unit, so they have no flight payload.
//! Projectile-only checkpoints retain their original format.
use super::*;
use crate::ids::SavedUnitId;
use ee_base::fs::{Error, FsFile, FsWrite, MemoryBuffer, Result};
use ee_data::tables::EeDataGraphicEffectFields;
use std::collections::BTreeSet;

const MAGIC: u32 = u32::from_le_bytes(*b"PRJ1");
// PRJ2 adds the saved keep-unit flag and attachment-only lifetimes.
const ATTACHED: u32 = u32::from_le_bytes(*b"PRJ2");
// PRJ3 keeps the generated geometry and the last pose installed on the unit.
const FIELDS: u32 = u32::from_le_bytes(*b"PRJ3");
// PRJ4 records the optional healer of each emitter. Its patient is
// already retained by the attachment. The healer owns no extra unit hold.
const HEALING: u32 = u32::from_le_bytes(*b"PRJ4");
const NONE: u32 = u32::MAX;

struct UnitKeys(BTreeMap<SavedUnitId, Option<UnitId>>);

impl UnitKeys {
    fn new(units: &Units) -> Self {
        // Retained dying units need not appear in the active player buckets.
        let mut ids = BTreeMap::new();
        for (key, u) in units.iter() {
            if u.rts.unit_id != NONE {
                ids.entry(SavedUnitId::new(u.rts.unit_id)).and_modify(|slot| *slot = None).or_insert(Some(key));
            }
        }
        Self(ids)
    }
    fn resolve(&self, units: &Units, raw: u32) -> Result<UnitId> {
        let saved = SavedUnitId::new(raw);
        let id = self.0.get(&saved).copied().flatten().ok_or(Error::Failed)?;
        let entry = units.entry(id).ok_or(Error::Failed)?;
        if units.id_by_saved(saved).is_some_and(|key| key != id) || entry.saved_id.is_some_and(|key| key != saved) {
            return Err(Error::Failed);
        }
        Ok(id)
    }
    fn save(&self, units: &Units, id: UnitId) -> Result<u32> {
        let raw = units.get(id).ok_or(Error::Failed)?.rts.unit_id;
        if self.resolve(units, raw)? != id {
            return Err(Error::Failed);
        }
        Ok(raw)
    }
}

struct Definition {
    graphic: GraphicEffectId,
    fields: EeDataGraphicEffectFields,
    linked: Option<GraphicEffectId>,
    signature: [u32; 9],
}

impl Definition {
    fn read(table: &crate::world::graphic_effects::GraphicEffects, index: u32) -> Result<Self> {
        let graphic = table.id(index).ok_or(Error::Failed)?;
        let (fields, linked) = table.read(graphic, |row| (row.fields, row.linked_id(0))).ok_or(Error::Failed)?;
        let (child, id) = if let Some(linked) = linked {
            let child = table.index_of(linked);
            let id = table.fields(child).ok_or(Error::Failed)?.id;
            (child, id)
        } else {
            (NONE, NONE)
        };
        let signature = [
            fields.id,
            fields.kind as u32,
            fields.duration,
            u32::from(fields.flag1),
            fields.param5.to_bits(),
            fields.param7.to_bits(),
            child,
            id,
            fields.detail_level as u32,
        ];
        Ok(Self { graphic, fields, linked, signature })
    }
}

/// A heal action can later cancel the emitter it started on its target.
/// Check the live goal and graphic before associating the two records.
fn check_healer(world: &crate::World, healer: UnitId, patient: UnitId, graphic: GraphicEffectId) -> Result<()> {
    let unit = world.units().get(healer).ok_or(Error::Failed)?;
    let command = crate::units::script::registered_command(world, unit.complex.command);
    let Some(crate::world::GoalKind::Heal(goal)) = world.goals().kind_state(unit.complex.goal_state) else {
        return Err(Error::Failed);
    };
    let effect = unit.unit.unit_class.and_then(|id| world.class(id)).and_then(|class| class.links.heal_effect);
    if command != Some(crate::unit_ids::EEUnitActionID::kActionHealUnit)
        || effect != Some(graphic)
        || world.units().id_of_handle(goal.target) != Some(patient)
    {
        return Err(Error::Failed);
    }
    Ok(())
}

struct Restored {
    binding: Binding,
    handle: u32,
    attachment: UnitId,
    target: Option<UnitId>,
    graphic: GraphicEffectId,
    projectile: Option<Projectile>,
}

impl crate::World {
    /// Checkpoint after a complete standalone turn, with outputs drained.
    /// Save the session clock, random stream and unit records separately.
    pub fn checkpoint_projectiles(&self) -> Result<Vec<u8>> {
        let session = self.offline_projectiles.as_ref().ok_or(Error::Failed)?;
        let store = &session.store;
        let last = store.last_handle();
        if self.has_outputs() || store.count() != session.holders.len() || store.count() != store.list_len() {
            return Err(Error::Failed);
        }
        let units = self.units();
        let ids = UnitKeys::new(units);
        let table = &self.shared.graphic_effects;
        let mut file = MemoryBuffer::new(256, true, 1);
        let extended = session.holders.values().any(|h| h.binding.keeps_unit || h.binding.attachment.is_some());
        let fields = session.holders.values().any(|h| matches!(h.binding.attachment, Some(Attachment::Farm(Some(_)))));
        let mut healers = BTreeMap::new();
        for (id, unit) in units.iter() {
            let handle = unit.complex.heal_effect.value;
            if !matches!(handle, 0 | NONE) && healers.insert(handle, id).is_some() {
                return Err(Error::Failed);
            }
        }
        let healing = !healers.is_empty();
        file.write_u32(if healing {
            HEALING
        } else if fields {
            FIELDS
        } else if extended {
            ATTACHED
        } else {
            MAGIC
        })?;
        file.write_u32(last)?;
        file.write_u32(u32::try_from(store.count()).map_err(|_| Error::Failed)?)?;
        let mut walk = store.head();
        while let Some(key) = walk {
            let held = session.holders.get(&key).ok_or(Error::Failed)?;
            let (handle, projectile) = match (store.projectile(key), store.list.get(&key).and_then(|l| l.icon.as_ref()))
            {
                (Some((handle, flight)), None) => (*handle, Some(flight)),
                (None, Some(icon)) if icon.attachment == Some(held.attachment) && held.target.is_none() => {
                    (icon.handle, None)
                }
                (None, None) if held.binding.attachment.is_some() && held.target.is_none() => (held.handle, None),
                _ => return Err(Error::Failed),
            };
            if handle == 0 || handle > last || store.find(handle) != Some(key) || held.released_once {
                return Err(Error::Failed);
            }
            let index = table.index_of(held.graphic);
            let definition = Definition::read(table, index)?;
            file.write_u32(handle)?;
            file.write_u32(index)?;
            for word in definition.signature {
                file.write_u32(word)?;
            }
            file.write_u32(ids.save(units, held.attachment)?)?;
            file.write_u32(held.target.map(|id| ids.save(units, id)).transpose()?.unwrap_or(NONE))?;
            if extended {
                file.write_bool(held.binding.keeps_unit)?;
            }
            match (projectile, &held.binding.attachment, definition.fields.kind) {
                (Some(flight), None, _) => flight.write_flight(&mut file, &definition.fields, definition.linked)?,
                (None, None, kind) if GraphicKind(kind).is_area_icon() => (),
                (None, Some(Attachment::Glow), 0xd) => (),
                (None, Some(Attachment::Farm(field)), 0x29) => {
                    if fields || healing {
                        file.write_bool(field.is_some())?;
                        if let Some(field) = field {
                            file.write_bool(field.installed_on(self, held.attachment).is_some())?;
                            field.write(&mut file)?;
                        }
                    }
                }
                (None, Some(Attachment::Emitter { time }), 0x3a) => {
                    file.write_f32(*time)?;
                    file.write_bool(definition.fields.flag2)?;
                    file.write_bool(definition.fields.ends_with_unit_or_duration)?;
                    if healing {
                        let owner = match healers.remove(&handle) {
                            Some(healer) if !held.binding.keeps_unit => {
                                check_healer(self, healer, held.attachment, held.graphic)?;
                                ids.save(units, healer)?
                            }
                            Some(_) => return Err(Error::Failed),
                            None => NONE,
                        };
                        file.write_u32(owner)?;
                    }
                }
                (None, Some(Attachment::Damage { finished, children }), 0x3e) => {
                    file.write_f32(definition.fields.param2)?;
                    file.write_bool(*finished)?;
                    file.write_bool(!children.secondary.is_empty())?;
                    file.write_u32(u32::try_from(children.primary.len()).map_err(|_| Error::Failed)?)?;
                    for (index, &handle) in children.primary.iter().enumerate() {
                        file.write_u32(handle)?;
                        if let Some(&secondary) = children.secondary.get(index) {
                            file.write_u32(secondary)?;
                        }
                    }
                }
                (None, Some(Attachment::Particle { age, last_time, duration }), 0x2e)
                    if definition.fields.duration == *duration =>
                {
                    file.write_f32(*age)?;
                    file.write_f32(*last_time)?;
                }
                _ => return Err(Error::Failed),
            }
            walk = store.next(key);
        }
        if !healers.is_empty() {
            return Err(Error::Failed);
        }
        file.write_u32(u32::try_from(store.destroyed_len()).map_err(|_| Error::Failed)?)?;
        for &handle in &store.destroyed {
            file.write_u32(handle)?;
        }
        Ok(file.contents().to_vec())
    }

    /// Rebind after loading the unit arena and installing the same graphics
    /// definitions, before the first server step. The fresh arena must not
    /// already include these holders. Validate everything before publishing.
    pub fn restore_projectiles(&mut self, bytes: &[u8]) -> Result<()> {
        if self.offline_projectiles.is_some() || self.has_outputs() {
            return Err(Error::AlreadyExists);
        }
        let mut file = MemoryBuffer::over(bytes.into(), 256, true);
        let format = file.read_u32()?;
        let extended = match format {
            MAGIC => false,
            ATTACHED | FIELDS | HEALING => true,
            _ => return Err(Error::Failed),
        };
        let last = file.read_u32()?;
        let current = self.shared.effect_handles.0.load(std::sync::atomic::Ordering::Relaxed);
        if current != 0 && current != last {
            return Err(Error::AlreadyExists);
        }
        let units = self.units();
        let ids = UnitKeys::new(units);
        let table = self.shared.graphic_effects.clone();
        let mut pending = Vec::new();
        let mut handles = BTreeSet::new();
        let mut farms = BTreeMap::new();
        let mut healers = BTreeMap::new();
        let mut counts = BTreeMap::new();
        let mut resolve = |raw| {
            let key = ids.resolve(units, raw)?;
            let count = counts.entry(key).or_insert(units.holders(key).ok_or(Error::Failed)?);
            *count = count.checked_add(1).ok_or(Error::Failed)?;
            Ok::<_, Error>(key)
        };
        for _ in 0..file.read_u32()? {
            let handle = file.read_u32()?;
            if handle == 0 || handle > last || !handles.insert(handle) {
                return Err(Error::Failed);
            }
            let definition = Definition::read(&table, file.read_u32()?)?;
            for word in definition.signature {
                if file.read_u32()? != word {
                    return Err(Error::Failed);
                }
            }
            let attachment = resolve(file.read_u32()?)?;
            let target = match file.read_u32()? {
                NONE => None,
                id => Some(resolve(id)?),
            };
            let keeps_unit = extended && file.read_bool()?;
            let visual = match definition.fields.kind {
                0xd if extended => Some(Attachment::Glow),
                0x29 if extended => {
                    let field = if matches!(format, FIELDS | HEALING) && file.read_bool()? {
                        if file.read_bool()? {
                            let owner = units.get(attachment).and_then(|u| u.unit.complex_unit).ok_or(Error::Failed)?;
                            let pm = &units.get(owner).ok_or(Error::Failed)?.physical_model;
                            if pm.built.is_some() || pm.model.is_some() || farms.insert(owner, handle).is_some() {
                                return Err(Error::Failed);
                            }
                        }
                        Some(farm::Field::read(&mut file, self, attachment, definition.graphic)?)
                    } else {
                        None
                    };
                    Some(Attachment::Farm(field))
                }
                0x3a if extended => {
                    let time = file.read_f32()?;
                    if !time.is_finite()
                        || file.read_bool()? != definition.fields.flag2
                        || file.read_bool()? != definition.fields.ends_with_unit_or_duration
                    {
                        return Err(Error::Failed);
                    }
                    if format == HEALING {
                        let raw = file.read_u32()?;
                        if raw != NONE {
                            // Resolve without charging another projectile hold.
                            let healer = ids.resolve(units, raw)?;
                            if keeps_unit
                                || handle == NONE
                                || units.get(healer).is_none_or(|u| u.complex.heal_effect.value != 0)
                                || healers.insert(healer, handle).is_some()
                            {
                                return Err(Error::Failed);
                            }
                            check_healer(self, healer, attachment, definition.graphic)?;
                        }
                    }
                    Some(Attachment::Emitter { time })
                }
                0x3e if extended => {
                    if file.read_u32()? != definition.fields.param2.to_bits() {
                        return Err(Error::Failed);
                    }
                    let finished = file.read_bool()?;
                    let paired = file.read_bool()?;
                    let mut children = crate::world::effect_store::damage::Children::default();
                    for _ in 0..file.read_u32()? {
                        children.primary.push(file.read_u32()?);
                        if paired {
                            children.secondary.push(file.read_u32()?);
                        }
                    }
                    Some(Attachment::Damage { finished, children })
                }
                0x2e if extended => {
                    let age = file.read_f32()?;
                    let last_time = file.read_f32()?;
                    if !age.is_finite() || !last_time.is_finite() {
                        return Err(Error::Failed);
                    }
                    Some(Attachment::Particle { age, last_time, duration: definition.fields.duration })
                }
                _ => None,
            };
            let binding = Binding { keeps_unit, attachment: visual };
            let projectile = if binding.attachment.is_some() || GraphicKind(definition.fields.kind).is_area_icon() {
                if target.is_some() {
                    return Err(Error::Failed);
                }
                None
            } else {
                Some(Projectile::read_flight(&mut file, &definition.fields, definition.linked, attachment, target)?)
            };
            pending.push(Restored { binding, handle, attachment, target, graphic: definition.graphic, projectile });
        }
        let mut session = Projectiles::default();
        for _ in 0..file.read_u32()? {
            session.store.queue_destroy(file.read_u32()?);
        }
        if file.position() as usize != bytes.len() || (format == HEALING && healers.is_empty()) {
            return Err(Error::Failed);
        }
        // Admission prepends, so build the list from its oldest record.
        for r in pending.into_iter().rev() {
            self.units_mut().add_holder(r.attachment).expect("validated attachment");
            if let Some(target) = r.target {
                self.units_mut().add_holder(target).expect("validated target");
            }
            if let Some(Attachment::Farm(Some(field))) = &r.binding.attachment {
                let owner = self.units().get(r.attachment).and_then(|u| u.unit.complex_unit);
                if owner.and_then(|id| farms.get(&id)) == Some(&r.handle) {
                    field.install(self, r.attachment);
                }
            }
            session.admit(
                Holders {
                    handle: r.handle,
                    binding: r.binding,
                    attachment: r.attachment,
                    target: r.target,
                    graphic: r.graphic,
                    released_once: false,
                },
                Some(EffectHandle(r.handle)),
                r.projectile,
            );
        }
        for (healer, handle) in healers {
            self.units_mut().get_mut(healer).expect("validated healer").complex.heal_effect.value = handle;
        }
        session.store.set_last_handle(last);
        session.store.activate(&self.shared.effect_handles);
        self.offline_projectiles = Some(Box::new(session));
        Ok(())
    }
}
