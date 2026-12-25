//! Ownership of the area effects and templates. The store files each effect under a key it
//! issues once. Immutable template definitions are shared by their holders. The links
//! inside a record are typed handles, never followed by the store.

#[path = "area_checkpoint.rs"]
mod checkpoint;
use crate::world::graphic_effects::GraphicEffectId;
pub use checkpoint::{AreaCheckpoint, AreaCheckpointError};
use ee_data::known;

use crate::astar::cm_query::PathRegion;
use crate::ids::{AreaEffectHandle, AreaEffectId, GraphicObjectHandle, UnitHandle};
use crate::tech::area_effect::{
    self as ae, AreaModify, EeAreaEffectFields, EeAreaEffectTemplateFields, PlayerRelation, UnitEffectList,
};
use crate::tech_consts::EEAreaEffectKind;
use crate::tech_tree_ids::EETechKind;
use crate::units::rec;
use crate::world::heads::{AreaEffectHead, AreaEffectTemplateHead, AreaTemplate};
use std::collections::BTreeMap;

/// Preserve the selected template and morale bonus across callbacks. Other
/// effects can still be constructed before the variant table is installed.
#[cfg_attr(test, derive(Default))]
pub struct AreaVariant {
    template: Option<AreaTemplate>,
    morale: Option<i32>,
}

impl AreaVariant {
    pub fn capture(world: &crate::World, id: AreaEffectId) -> Self {
        Self {
            template: world.area_template(id).cloned(),
            morale: crate::world::view::game_variant(world).map(|variant| variant.morale_bonus),
        }
    }

    pub(crate) fn morale_bonus(&self) -> i32 {
        self.morale.expect("active world game variant")
    }
}

/// A modifier walk pauses for each graphic. On resume the caller resolves
/// the same unit and borrows its current affecting list, not a saved copy.
#[derive(Clone, Copy)]
pub(crate) struct ModifierPass {
    index: usize,
    what: AreaModify,
    original: i32,
    pub(crate) value: i32,
}

pub(crate) struct ModifierGraphic {
    graphic: GraphicEffectId,
    unit: Option<UnitHandle>,
}

impl ModifierGraphic {
    pub(crate) fn show(self, owner: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) {
        use crate::world::effects::{EffectPlace, EffectRequest};
        crate::world::outputs::MediaRequest::effect(EffectRequest {
            graphic_effect: Some(self.graphic),
            place: EffectPlace::Unit { unit: self.unit, keeps_unit: false, tag_point: 0, goal_index: 0 },
        })
        .submit(owner, sim_world);
    }
}

impl ModifierPass {
    pub(crate) fn damage(hit: i32) -> Self {
        Self { index: 0, what: AreaModify::Damage, original: hit, value: hit }
    }

    pub(crate) fn cloak() -> Self {
        Self { index: 0, what: AreaModify::Cloak, original: 0, value: 0 }
    }

    pub(crate) fn advance(&mut self, world: &crate::World, unit: &crate::world::Unit) -> Option<ModifierGraphic> {
        let records = &world.area_effects;
        for &effect in unit.complex.affecting_area_effects.items.iter().skip(self.index) {
            self.index += 1;
            let AreaSnapshot { fields: e, template, graphic } = records.snapshot(effect);
            let mut source = ModifierOwner { world, owner: e.unit };
            if let Some(modified) = ae::modify(&mut source, &e, &template, self.what, self.original) {
                self.value = modified;
                if let Some(graphic) = graphic {
                    return Some(ModifierGraphic { graphic, unit: unit.key() });
                }
            }
        }
        None
    }

    pub(crate) fn has_cloak(&self, world: &crate::World, unit: &crate::world::Unit) -> bool {
        self.index != 0
            || unit.complex.affecting_area_effects.items.iter().any(|&effect| {
                world.area_effects.affecting_template(effect).0 == Some(EEAreaEffectKind::kAreaEffectCloaking)
            })
    }
}

/// Values used together for one calculation. No table guard or retained
/// definition survives a media or unit callback.
pub struct AreaSnapshot {
    pub fields: EeAreaEffectFields,
    pub template: EeAreaEffectTemplateFields,
    graphic: Option<GraphicEffectId>,
}

impl AreaSnapshot {
    pub fn strength_in(&self, world: &crate::World) -> u32 {
        ae::strength(&mut self.modifier_owner(world), &self.fields, &self.template) as u32
    }

    /// Use the same owner inputs for strength, scale and modifiers during capture.
    pub fn modifier_owner<'a>(&self, world: &'a crate::World) -> impl ae::AreaEffectHost + 'a {
        ModifierOwner { world, owner: self.fields.unit }
    }
}

struct ModifierOwner<'a> {
    world: &'a crate::World,
    owner: Option<UnitHandle>,
}
impl ae::AreaEffectHost for ModifierOwner<'_> {
    fn call(&mut self, call: &ae::EeAreaEffectCall) -> ae::EeAreaEffectReply {
        let mut reply = ae::EeAreaEffectReply::default();
        if call.op == ae::EeAreaEffectOp::Continent {
            return Regions(self.world).call(call);
        }
        if call.op == ae::EeAreaEffectOp::OwnerScale {
            if let Some(scale) = owner_scale(self.world, self.owner) {
                reply.ok = true;
                reply.x = scale;
            }
            return reply;
        }
        let Some(unit) = self.owner.and_then(|owner| rec::unit_in(self.world, owner)) else {
            return reply;
        };
        match call.op {
            ae::EeAreaEffectOp::OwnerHitPoints => reply.value = unit.unit.hit_points,
            ae::EeAreaEffectOp::OwnerLeadership => {
                reply.x = unit.unit.stats.and_then(|s| self.world.upgrade(s)).map_or(0., |s| s.fields.leadership)
            }
            ae::EeAreaEffectOp::OwnerGarrisonBonus => {
                reply.x =
                    unit.unit.unit_class.and_then(|id| self.world.class(id)).map_or(0., |c| c.fields.garrison_bonus);
            }
            _ => unreachable!("unexpected modifier or strength owner query"),
        }
        reply
    }
}

/// Shared media resources only. The session owns all live effects.
#[derive(Debug, Default)]
pub struct AreaRecords {
    pub(crate) graphics: std::sync::Arc<crate::geom::graphic_store::GraphicLibrary>,
    pub(crate) graphic_effects: std::sync::Arc<crate::world::graphic_effects::GraphicEffects>,
    pub(crate) sounds: std::sync::Arc<crate::units::audio::Sounds>,
}

/// Live effects are owned by the same arena as the units that hold them.
#[derive(Default, Debug)]
pub struct AreaEffects {
    pub effects: EffectRecords,
}

/// Each record keeps its key until its final owner releases it.
#[derive(Debug, Default)]
pub struct EffectRecords {
    objects: BTreeMap<AreaEffectHandle, AreaEffectHead>,
    pub(crate) keys: crate::ids::KeyIssuer<AreaEffectHandle>,
}

impl EffectRecords {
    pub fn insert(&mut self, object: AreaEffectHead) -> AreaEffectHandle {
        let id = self.keys.issue();
        self.objects.insert(id, object);
        id
    }

    /// Drop every record. The next game's keys continue after this one's.
    pub(crate) fn clear(&mut self) {
        self.objects.clear();
    }

    /// Copy values before yielding to a callback.
    pub fn read<R>(&self, id: AreaEffectHandle, read: impl FnOnce(&AreaEffectHead) -> R) -> R {
        let objects = &self.objects;
        read(objects.get(&id).expect("live area record"))
    }

    /// Do not call a host or reenter the effect table during an update.
    pub fn update<R>(&mut self, id: AreaEffectHandle, update: impl FnOnce(&mut AreaEffectHead) -> R) -> R {
        let objects = &mut self.objects;
        update(objects.get_mut(&id).expect("live area record"))
    }

    fn add_reference(record: &mut AreaEffectHead) {
        let count = &mut record.count.reference_count;
        assert_ne!(*count, 0, "retaining a destroyed area record");
        *count = count.checked_add(1).expect("area reference overflow");
    }

    pub fn retain(&mut self, id: AreaEffectHandle) {
        self.update(id, Self::add_reference);
    }

    /// Reserve the entire replacement before releasing even its first
    /// predecessor. A destructor can change the counts of later entries.
    pub(super) fn transfer<'a>(
        &mut self,
        keep: &[AreaEffectHandle],
        previous: &'a [AreaEffectHandle],
    ) -> &'a [AreaEffectHandle] {
        if keep.is_empty() && previous.is_empty() {
            return &[];
        }
        let objects = &mut self.objects;
        for handle in keep {
            Self::add_reference(objects.get_mut(handle).expect("live winner"));
        }
        for (index, handle) in previous.iter().enumerate() {
            let record = objects.get_mut(handle).expect("live area record");
            let count = &mut record.count.reference_count;
            if *count <= 1 {
                return &previous[index..];
            }
            *count -= 1;
        }
        &[]
    }

    /// The owner to let go of when this was the last reference.
    fn begin_release(&mut self, id: AreaEffectHandle) -> Option<Option<UnitHandle>> {
        let record = self.objects.get_mut(&id).expect("live area record");
        let count = &mut record.count.reference_count;
        *count = count.checked_sub(1).expect("area reference underflow");
        if *count != 0 {
            return None;
        }
        drop(record.template.as_mut().expect("live area template").take());
        Some(record.fields.unit)
    }

    fn finish_release(&mut self, id: AreaEffectHandle) {
        let record = self.objects.remove(&id).expect("last area reference");
        assert_eq!(record.count.reference_count, 0);
    }
}

/// The active callback can inspect the dying record or change later counts.
/// Retain all winners first and resume releases only after each callback.
struct Releases<'a> {
    keep: &'a [AreaEffectHandle],
    items: &'a [AreaEffectHandle],
    dying: Option<AreaEffectHandle>,
}

impl Releases<'_> {
    fn advance(&mut self, effects: &mut EffectRecords) -> Option<Option<UnitHandle>> {
        if let Some(handle) = self.dying.take() {
            effects.finish_release(handle);
        }
        let (&next, rest) = effects.transfer(std::mem::take(&mut self.keep), self.items).split_first()?;
        self.items = rest;
        self.dying = Some(next);
        Some(effects.begin_release(next).expect("last area reference"))
    }
}

/// Reverse the player test only for immunity searches.
#[derive(Clone, Copy)]
pub enum Search {
    Effect(EEAreaEffectKind),
    Immunity(EEAreaEffectKind),
}

/// Owned search inputs in manager order. Test continents against the caller's
/// map only after releasing the effect records, preserving CNTQ order.
#[derive(Default)]
pub struct AreaSearch(Vec<Candidate>);

struct Candidate {
    handle: AreaEffectHandle,
    template: EeAreaEffectTemplateFields,
    location: ee_base::math::types::Ge2DPoint,
    scale: f32,
}

impl Candidate {
    fn contains(&self, world: &crate::World, at: ee_base::math::types::Ge2DPoint) -> bool {
        ae::is_within(&mut Regions(world), &self.template, at, self.location, self.scale, false)
    }
}

impl AreaSearch {
    pub fn find_in(&self, world: &crate::World, at: ee_base::math::types::Ge2DPoint) -> Option<AreaEffectHandle> {
        self.0.iter().find(|candidate| candidate.contains(world, at)).map(|candidate| candidate.handle)
    }
}

pub(crate) struct SpawnCloak {
    at: ee_base::math::types::Ge2DPoint,
    checks: Vec<(Candidate, Option<CoverageCheck>)>,
}

impl SpawnCloak {
    pub(crate) fn covered_in(self, world: &crate::World) -> bool {
        // Stop at the first area in range even if its owner cannot cloak this unit.
        self.checks
            .into_iter()
            .find(|(area, _)| area.contains(world, self.at))
            .and_then(|(_, check)| check)
            .is_some_and(|check| check.covers_in(world))
    }
}

struct Relations<'a>(&'a crate::World);

impl ae::AreaEffectHost for Relations<'_> {
    fn call(&mut self, call: &ae::EeAreaEffectCall) -> ae::EeAreaEffectReply {
        debug_assert_eq!(call.op, ae::EeAreaEffectOp::Relation);
        ae::EeAreaEffectReply { relation: relation_in(self.0, call.a, call.b), ..Default::default() }
    }
}

fn relation_in(world: &crate::World, player: i32, other: i32) -> PlayerRelation {
    let at = |i: i32| super::area_manager::player_at(world, i as usize);
    let p = at(player);
    let q = at(other);
    let a = p.map(|v| v.key());
    let b = q.map(|v| v.key());
    let same = a == b;
    let pair = world.player_by_handle(a).zip(world.player_by_handle(b));
    PlayerRelation {
        same,
        allied: same || pair.is_some_and(|(p, q)| p.is_allied_with(q)),
        at_war: p.zip(q).is_some_and(|(p, q)| p.enemy(q.id() as usize) != 0),
    }
}

/// The containing path region is a property of this map. Read it at the
/// exact point where the area test requests it, after geometric rejection.
struct Regions<'a>(&'a crate::World);

impl ae::AreaEffectHost for Regions<'_> {
    fn call(&mut self, call: &ae::EeAreaEffectCall) -> ae::EeAreaEffectReply {
        debug_assert_eq!(call.op, ae::EeAreaEffectOp::Continent);
        let manager = crate::astar::world_view::search_terrain(self.0).expect("area effects require installed terrain");
        let tile = crate::astar::continent_grid::TilePoint { x: call.a, y: call.b };
        let region = manager.region_id_in(self.0, tile, PathRegion::Surface);
        ae::EeAreaEffectReply { value: i32::from(region), ..Default::default() }
    }
}

fn owner_scale(world: &crate::World, source: Option<UnitHandle>) -> Option<f32> {
    source.map(|owner| {
        rec::unit_in(world, owner)
            .and_then(|u| u.unit.stats)
            .and_then(|s| world.upgrade(s))
            .map_or(0., |s| s.fields.area_effect_scale)
    })
}

/// Snapshot of effect and target properties. Local effects can additionally
/// query the supplied world's region grid and emit CNTQ records.
pub struct CoverageCheck {
    target: Coverage,
    effect: EeAreaEffectFields,
    template: EeAreaEffectTemplateFields,
    player: i32,
    other: i32,
    point: ee_base::math::types::Ge2DPoint,
}
impl CoverageCheck {
    pub fn covers_in(self, world: &crate::World) -> bool {
        ae::covers(
            &mut CoverageView { target: &self.target, world },
            &self.effect,
            &self.template,
            self.player,
            self.other,
            self.point,
        )
    }
    pub(crate) fn covers_global(self, world: &crate::World) -> bool {
        assert!(self.template.radius <= 0.);
        self.covers_in(world)
    }
}

struct Coverage {
    relation: PlayerRelation,
    scale: Option<f32>,
    in_set: bool,
    built: bool,
    repairable: bool,
    position: [f32; 3],
    planet: Option<i32>,
    tech_kind4: bool,
}

struct CoverageView<'a> {
    world: &'a crate::World,
    target: &'a Coverage,
}

impl ae::AreaEffectHost for CoverageView<'_> {
    fn call(&mut self, call: &ae::EeAreaEffectCall) -> ae::EeAreaEffectReply {
        use ae::EeAreaEffectOp::*;
        let mut r = ae::EeAreaEffectReply::default();
        match call.op {
            TargetInSet => r.ok = self.target.in_set,
            TargetBuilt => r.ok = self.target.built,
            TargetRepairable => r.ok = self.target.repairable,
            TargetPosition => {
                r.x = self.target.position[0];
                r.y = self.target.position[1];
            }
            TargetCarrierPlanet => {
                r.ok = self.target.planet.is_some();
                r.value = self.target.planet.unwrap_or_default();
            }
            TargetTechKind4 => r.ok = self.target.tech_kind4,
            Relation => r.relation = self.target.relation,
            OwnerScale => {
                r.ok = self.target.scale.is_some();
                r.x = self.target.scale.unwrap_or_default();
            }
            Continent => return Regions(self.world).call(call),
            _ => unreachable!("not a coverage query"),
        }
        r
    }
}

impl ae::EeAreaEffectData {
    /// The game resolves this optional media row before handing the template
    /// to the simulation. Empty slots never request media.
    pub fn media_index(&self) -> Option<u32> {
        (self.id > 0 && self.media > 0).then_some(self.media as u32)
    }
}

impl crate::World {
    pub fn area_template(&self, id: AreaEffectId) -> Option<&AreaTemplate> {
        self.area_templates.get(usize::try_from(id.raw()).ok()?)?.as_ref()
    }

    /// The radius of the area effect that a unit type names. A unit type may name none (0 or -1) or one that the data
    /// does not have: the effect of an event or a mod sets any number, and a save keeps it.
    pub fn area_radius(&self, id: AreaEffectId) -> Option<f32> {
        Some(self.area_template(id)?.fields.radius)
    }

    /// The template references own only graphic records. Actual effects
    /// retain their own templates until the effect destructor runs.
    pub fn release_area_templates(&mut self) {
        // Drop in slot order before the active list begins destruction.
        self.area_templates.drain(..).for_each(drop);
    }
}

impl AreaRecords {
    /// Each database record occupies one slot, even when its ID is absent.
    /// Build the complete template before publishing the manager's reference.
    pub fn make_template(
        &self,
        data: &ae::EeAreaEffectData,
        media: Option<GraphicObjectHandle>,
    ) -> Option<AreaTemplate> {
        (data.id > 0).then(|| {
            let mut fields = ae::template_reset();
            ae::template_init(&mut fields, data);
            let graphic = |index: i32| {
                if index <= 0 {
                    return None;
                }
                self.graphic_effects.id(index as u32)
            };
            let links = ae::EeAreaEffectTemplateLinks {
                graphic_effect: graphic(data.graphic_effect),
                graphic_effect18: graphic(data.graphic_effect18),
                media: data.media_index().and(media),
            };
            self.template_from_parts(fields, links)
        })
    }

    pub fn template_from_parts(
        &self,
        fields: EeAreaEffectTemplateFields,
        links: ae::EeAreaEffectTemplateLinks,
    ) -> AreaTemplate {
        std::sync::Arc::new(AreaEffectTemplateHead { fields, links })
    }

    pub fn capture_template(&self, template: &AreaTemplate) -> (EeAreaEffectTemplateFields, [i32; 2], usize) {
        let links = template.links;
        let indices = [links.graphic_effect, links.graphic_effect18]
            .map(|effect| effect.map_or(-1, |e| self.graphic_effects.index_of(e) as i32));
        (template.fields, indices, crate::ids::GraphicObjectHandle::opt_raw(links.media))
    }
}
impl AreaEffects {
    /// Resolve the manager, excluded unit, protected owners and diplomacy
    /// against the same arena. Only interval tests need a later map query.
    pub fn search_in(
        &self,
        world: &crate::World,
        search: Search,
        player: u32,
        exclude: Option<UnitHandle>,
    ) -> AreaSearch {
        let excluded = exclude
            .and_then(|owner| rec::unit_in(world, owner))
            .map_or(&[][..], |u| u.complex.area_effects.items.as_slice());
        let mut matches = Vec::new();
        for &effect in world.active_area_effects.items() {
            if excluded.contains(&effect) {
                continue;
            }
            let AreaSnapshot { fields: e, template: t, .. } = self.snapshot(effect);
            let mut host = Relations(world);
            let affects = match search {
                Search::Effect(kind) => {
                    t.kind == Some(kind) && ae::affects_player(&mut host, &t, e.player, player as i32)
                }
                Search::Immunity(kind) => {
                    ae::is_immunity(&e)
                        && t.kind == Some(kind)
                        && ae::affects_player_reversed(&mut host, &t, e.player, player as i32)
                }
            };
            if !affects
                || e.unit.and_then(|owner| rec::unit_in(world, owner)).is_some_and(|u| u.complex.is_in_a_spell())
            {
                continue;
            }
            matches.push(Candidate {
                handle: effect,
                template: t,
                location: e.location,
                scale: owner_scale(world, e.unit).unwrap_or(1.),
            });
            if t.radius <= 0. {
                break;
            }
        }
        AreaSearch(matches)
    }

    pub(crate) fn spawn_cloak_in(
        &self,
        world: &crate::World,
        unit: UnitHandle,
        player: u32,
        at: ee_base::math::types::Ge2DPoint,
    ) -> SpawnCloak {
        let areas = self.search_in(world, Search::Effect(EEAreaEffectKind::kAreaEffectCloaking), player, None);
        let checks = areas
            .0
            .into_iter()
            .map(|area| {
                let check = self.coverage_in(world, area.handle, unit, None);
                (area, check)
            })
            .collect();
        SpawnCloak { at, checks }
    }

    #[cfg(not(test))]
    pub fn recount_in(world: &mut crate::World, effect: AreaEffectHandle) {
        let AreaSnapshot { fields: mut e, template: t, .. } = world.area_effects.snapshot(effect);
        let (at, player) = (e.location, e.player);
        ae::recount(&mut ModifierOwner { world, owner: e.unit }, &mut e, &t, at, |area| {
            use crate::units::uu_ffi::{collect_matching, RegionFilter};
            collect_matching(
                world,
                area.rect,
                RegionFilter::Morale {
                    slot: player as usize,
                    area: &area,
                    types: &world.data.rules.combat.morale_buildings,
                },
                &mut Vec::new(),
            )
        });
        world.area_effects.effects.update(effect, |r| r.fields = e);
    }
}
impl AreaEffects {
    fn prepare(template: Option<AreaTemplate>, bonus: impl FnOnce() -> i32) -> Option<AreaEffectHead> {
        let t = template?;
        let fields = t.fields;
        let kind = fields.kind?;
        let bonus = if kind == EEAreaEffectKind::kAreaEffectMoraleFromBuildings { bonus() } else { 0 };
        let head = AreaEffectHead {
            count: ae::EeAreaEffectCount { reference_count: 1 },
            fields: ae::init(kind, fields.max_level, bonus),
            template: Some(t.into()),
        };
        Some(head)
    }

    fn construct(&mut self, template: Option<AreaTemplate>, bonus: impl FnOnce() -> i32) -> Option<AreaEffectHandle> {
        let head = Self::prepare(template, bonus)?;
        Some(self.effects.insert(head))
    }
}
impl AreaRecords {
    /// Attach to a private native-load candidate. As in live construction a disabled slot or an
    /// unknown effect kind simply contributes no generated reference.
    pub(crate) fn stage_generated(
        world: &mut crate::World,
        unit: UnitHandle,
        variant: AreaVariant,
    ) -> Result<(), &'static str> {
        if world.area_templates.is_empty() {
            return Err("missing native area templates");
        }
        if variant.morale.is_none()
            && variant
                .template
                .as_ref()
                .is_some_and(|t| t.fields.kind == Some(EEAreaEffectKind::kAreaEffectMoraleFromBuildings))
        {
            return Err("missing native morale variant");
        }
        let key = world.units().id_of_handle(unit).ok_or("missing native effect owner")?;
        let Some(effect) =
            world.area_effects.construct(variant.template, || variant.morale.expect("checked morale variant"))
        else {
            return Ok(());
        };
        Self::attach_generated(crate::units::step::UnitStep::retained(world, key), effect)
            .ok_or("cannot attach native generated effect")?;
        Ok(())
    }

    /// Transfer the constructor's
    /// single reference to the generated list and return its non-owning handle.
    pub fn install_generated(
        &self,
        session: &dyn crate::world::game_hooks::GameWorld,
        unit: UnitHandle,
        variant: AreaVariant,
        sim_world: &mut crate::World,
    ) -> Option<AreaEffectHandle> {
        self.install_at(session, crate::units::step::StepUnit::Handle(Some(unit)), variant, sim_world)
            .map(|(_, effect)| effect)
    }

    /// Resolve a retained caster. Read its position in
    /// the same edit as the attachment so a replacement cannot inherit it.
    pub(super) fn install_at(
        &self,
        session: &dyn crate::world::game_hooks::GameWorld,
        unit: crate::units::step::StepUnit,
        mut variant: AreaVariant,
        sim_world: &mut crate::World,
    ) -> Option<(ee_base::math::types::Ge3DPoint, AreaEffectHandle)> {
        let head = AreaEffects::prepare(variant.template.take(), || variant.morale_bonus())?;
        self.transfer_generated(session, &[], &[], Some((unit, head)), sim_world)
    }

    fn install_in(
        world: &mut crate::World,
        unit: crate::units::step::StepUnit,
        head: AreaEffectHead,
    ) -> Result<(ee_base::math::types::Ge3DPoint, AreaEffectHandle), AreaEffectHandle> {
        let step = crate::units::step::UnitStep::resolve(world, unit);
        let effect = step.world.area_effects.effects.insert(head);
        let at = step
            .key
            .and_then(|key| step.world.units().get(key))
            .map(|u| crate::units::pm::position(&u.physical_model.location))
            .ok_or(effect)?;
        Self::attach_generated(step, effect).map(|e| (at, e)).ok_or(effect)
    }

    fn attach_generated(
        mut step: crate::units::step::UnitStep<'_>,
        effect: AreaEffectHandle,
    ) -> Option<AreaEffectHandle> {
        let owner = step.handle?;
        step.retain()?;
        let player = crate::world::UnitView::from_world_handle(step.world, step.handle)
            .and_then(|v| v.player_in(step.world).map(|p| p.id() as i32))
            .unwrap_or(0);
        step.world.area_effects.effects.update(effect, |r| {
            r.fields.unit = Some(owner);
            r.fields.player = player;
        });
        crate::units::uc_body::UnitEdit::AddGeneratedEffect(effect).apply_in(step.world, step.handle)?;
        Some(effect)
    }

    pub fn release(
        &self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        effect: AreaEffectHandle,
        sim_world: &mut crate::World,
    ) {
        self.release_all(owner, &[effect], &[], sim_world);
    }

    fn release_all(
        &self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        items: &[AreaEffectHandle],
        keep: &[AreaEffectHandle],
        sim_world: &mut crate::World,
    ) {
        self.transfer_generated(owner, items, keep, None, sim_world);
    }

    /// A stale owner rejects the freshly allocated reference. Begin its
    /// teardown immediately unless delivery can still observe the record.
    fn transfer_generated(
        &self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        items: &[AreaEffectHandle],
        keep: &[AreaEffectHandle],
        mut install: Option<(crate::units::step::StepUnit, AreaEffectHead)>,
        sim_world: &mut crate::World,
    ) -> Option<(ee_base::math::types::Ge3DPoint, AreaEffectHandle)> {
        enum Pause {
            Outputs,
            Installed((ee_base::math::types::Ge3DPoint, AreaEffectHandle)),
            Destructor(Option<crate::units::FinalRelease>),
        }
        let mut cursor = Releases { items, keep, dying: None };
        let mut pending = None;
        let mut rejected = None;
        while let Some(pause) = (|world: &mut crate::World| loop {
            if let Some((unit, head)) = install.take() {
                match Self::install_in(world, unit, head) {
                    Ok(result) => return Some(Pause::Installed(result)),
                    Err(effect) => rejected = Some(effect),
                }
                if world.has_outputs() {
                    return Some(Pause::Outputs);
                }
            }
            if let Some(effect) = rejected.take() {
                pending = Some(world.area_effects.effects.begin_release(effect)?);
                cursor.dying = Some(effect);
            }
            // A callback queued by the caller can observe the dying record
            // after its template is released but before it loses its owner.
            let unit = if let Some(unit) = pending.take() {
                unit
            } else {
                let unit = cursor.advance(&mut world.area_effects.effects)?;
                if world.has_outputs() {
                    pending = Some(unit);
                    return Some(Pause::Outputs);
                }
                unit
            };
            let last = unit.and_then(|u| crate::units::FinalRelease::take(world, Some(u)));
            if last.is_some() || world.has_outputs() {
                return Some(Pause::Destructor(last));
            }
        })(sim_world)
        {
            owner.flush_outputs_in(sim_world);
            let last = match pause {
                Pause::Installed(result) => return Some(result),
                Pause::Outputs => continue,
                Pause::Destructor(last) => last,
            };
            if let Some(last) = last {
                #[cfg(not(test))]
                last.finish(owner, sim_world);
                #[cfg(test)]
                panic!("fixture must retain its own unit holder: {last:?}");
            }
        }
        None
    }
}
impl AreaEffects {
    pub(super) fn release_if_shared(&mut self, effect: AreaEffectHandle) -> bool {
        self.effects.transfer(&[], &[effect]).is_empty()
    }
    pub fn fields(&self, effect: AreaEffectHandle) -> EeAreaEffectFields {
        self.effects.read(effect, |e| e.fields)
    }
    fn with_template<R>(
        &self,
        effect: AreaEffectHandle,
        read: impl FnOnce(&EeAreaEffectFields, &AreaEffectTemplateHead) -> R,
    ) -> R {
        self.effects.read(effect, |r| r.template.as_ref().expect("live area template").read(|t| read(&r.fields, t)))
    }
    pub(super) fn healing_level(&self, effect: AreaEffectHandle) -> Option<i32> {
        self.effects.read(effect, |record| {
            (record.fields.kind == Some(EEAreaEffectKind::kAreaEffectHealing))
                .then(|| record.template.as_ref().expect("live healing template").read(|t| t.fields.level))
        })
    }

    pub fn snapshot(&self, effect: AreaEffectHandle) -> AreaSnapshot {
        self.with_template(effect, |fields, t| AreaSnapshot {
            fields: *fields,
            template: t.fields,
            graphic: t.links.graphic_effect,
        })
    }
    pub fn template_fields(&self, effect: AreaEffectHandle) -> EeAreaEffectTemplateFields {
        self.with_template(effect, |_, t| t.fields)
    }

    /// Copy coverage inputs while the caller has the arena. A missing source
    /// uses the effect owner's live position during production. Run the
    /// returned check only after releasing the borrow (continent queries).
    pub fn coverage_in(
        &self,
        w: &crate::World,
        effect: AreaEffectHandle,
        unit: UnitHandle,
        source: Option<(i32, ee_base::math::types::Ge2DPoint)>,
    ) -> Option<CoverageCheck> {
        use crate::world::UnitView;
        let AreaSnapshot { fields: e, template: t, .. } = self.snapshot(effect);

        let (player, point) = match source {
            Some(source) => source,
            None => {
                let owner = UnitView::from_world_handle(w, e.unit?)?;
                let [x, y, _] = owner.location_in(w);
                (owner.player_in(w)?.id() as i32, ee_base::math::types::Ge2DPoint { x, y })
            }
        };
        let u = UnitView::from_world_handle(w, unit)?;
        let class = u.class_in(w);
        let kind = class.map(|c| c.unit_type()).unwrap_or_default();
        let built = u.is_complex() && u.is_built();
        let repairable = e.kind == Some(EEAreaEffectKind::kAreaEffectHealing) && built && {
            let hp = u.hit_points() as i32;
            hp > 0 && hp < u.stats().map_or(0, |s| s.max_hit_points() as i32)
        };
        let planet = match kind {
            // Only a space dock or turret can use its carrier's planet.
            known::unit::B_SPACE_DOCK | known::unit::B_SPACE_TURRET => {
                u.complex_unit_in(w).map(|c| c.complex_fields().planet_id as i32)
            }
            _ => None,
        };
        let tech_kind4 = e.kind == Some(EEAreaEffectKind::kAreaEffectCloaking)
            && super::area_manager::player_at(w, player as usize)
                .and_then(|p| p.tech_tree_id())
                .and_then(|tree| w.tech().tree_get(tree, class.and_then(|c| c.technology())?))
                .and_then(|id| w.tech().node_data(id))
                .is_some_and(|data| data.fields.kind() == Some(EETechKind::kTechKindWonder));
        let other = u.player_in(w).map_or(0, |p| p.id() as i32);
        Some(CoverageCheck {
            target: Coverage {
                relation: relation_in(w, player, other),
                scale: owner_scale(w, e.unit),
                in_set: crate::app::unit_sets::contains_in(w, t.unit_set as u32 as usize, kind),
                built,
                repairable,
                position: if t.radius > 0.0 && u.is_complex() { u.location_in(w) } else { [0.; 3] },
                planet,
                tech_kind4,
            },
            player,
            other,
            point,
            effect: e,
            template: t,
        })
    }

    /// Match the kind even if the live template has no graphic.
    pub fn affecting_template(&self, effect: AreaEffectHandle) -> (Option<EEAreaEffectKind>, Option<GraphicEffectId>) {
        self.with_template(effect, |_, t| (t.fields.kind, t.links.graphic_effect))
    }

    /// Same defaults as OwnerScale. A missing owner uses the template radius,
    /// but an owner without stats has scale zero.
    pub(crate) fn radius_in(&self, world: &crate::World, effect: AreaEffectHandle) -> f32 {
        let snapshot = self.snapshot(effect);
        let scale = owner_scale(world, snapshot.fields.unit).unwrap_or(1.);
        snapshot.template.radius * scale
    }

    /// Resolve groups using the template kind and strength using the instance
    /// kind. Ties keep the first occurrence. A stronger replacement goes last.
    fn winners_in(&self, world: &crate::World, items: &[AreaEffectHandle]) -> ae::EeAreaEffectList {
        let mut kept: Vec<AreaEffectHandle> = Vec::new();
        let mut kinds = Vec::new();
        for &effect in items {
            let snapshot = self.snapshot(effect);
            let kind = snapshot.template.kind;
            if let Some(i) = kinds.iter().position(|&k| ae::same_group(kind, k)) {
                if snapshot.strength_in(world) <= self.snapshot(kept[i]).strength_in(world) {
                    continue;
                }
                kept.remove(i);
                kinds.remove(i);
            }
            kept.push(effect);
            kinds.push(kind);
        }
        ae::EeAreaEffectList { items: kept }
    }

    /// Compare the list and its owners in one read. No callback runs during selection.
    pub fn strongest_in(
        &self,
        world: &crate::World,
        unit: UnitHandle,
    ) -> (ae::EeAreaEffectList, Vec<AreaEffectHandle>) {
        let unit = rec::unit_in(world, unit).expect("live unit");
        let items = &unit.complex.affecting_area_effects.items;
        (self.winners_in(world, items), items.clone())
    }

    pub(crate) fn level_in(&self, world: &crate::World, effect: AreaEffectHandle) -> i32 {
        let AreaSnapshot { fields: e, template, .. } = self.snapshot(effect);
        ae::level(&mut ModifierOwner { world, owner: e.unit }, &e, &template)
    }
    pub fn max_level(&self, effect: AreaEffectHandle) -> i32 {
        self.effects.read(effect, |e| e.template.as_ref().map_or(0, |t| t.read(|t| t.fields.max_level)))
    }
    #[cfg(test)]
    pub(crate) fn fixture_healing(&mut self, level: i32) -> AreaEffectHandle {
        let template = AreaRecords::default().template_from_parts(
            EeAreaEffectTemplateFields {
                kind: Some(EEAreaEffectKind::kAreaEffectHealing),
                level,
                ..Default::default()
            },
            Default::default(),
        );
        self.construct(Some(template), || unreachable!()).unwrap()
    }

    #[cfg(test)]
    pub(crate) fn replace_graphic(&mut self, effect: AreaEffectHandle, graphic: Option<GraphicEffectId>) {
        let (fields, mut links) = self.with_template(effect, |_, t| (t.fields, t.links));
        links.graphic_effect = graphic;
        let template = AreaRecords::default().template_from_parts(fields, links);
        self.effects.update(effect, |e| e.template = Some(template.into()));
    }

    pub fn mark_dirty(&mut self, effect: AreaEffectHandle) {
        self.effects.update(effect, |e| ae::mark_dirty(&mut e.fields));
    }
    pub(crate) fn checksum_in(world: &crate::World, effect: AreaEffectHandle) -> i32 {
        let fields = world.area_effects.fields(effect);
        let owner = fields.unit.and_then(|unit| rec::unit_in(world, unit));
        ae::checksum(&fields, fields.location, owner.map_or(0, |u| u.rts.unit_id as i32))
    }
    pub(crate) fn dump_in(&self, world: &crate::World, effect: AreaEffectHandle) -> String {
        let fields = self.fields(effect);
        let id = fields.unit.map(|u| rec::unit_in(world, u).map_or(0, |record| record.rts.unit_id));
        dump_text(&fields, id)
    }
}

/// The handles are meaningful only in their original area table. Copy them
/// in list order so callbacks can re-enter the unit arena.
#[derive(Default)]
pub struct AreaLinks {
    pub records: std::sync::Arc<AreaRecords>,
    pub items: Vec<AreaEffectHandle>,
}

impl AreaLinks {
    /// Leave the complete old list visible through the last destructor,
    /// but copy only the suffix starting with the first final reference.
    fn pending(
        world: &mut crate::World,
        unit: UnitHandle,
        kind: UnitEffectList,
        keep: &[AreaEffectHandle],
    ) -> Option<Self> {
        let queued = world.has_outputs();
        let (areas, units) = world.effects_and_units();
        let record = units.get_by_handle(unit).expect("live effect owner");
        let items = kind.get(&record.complex).items();
        let pending = if queued {
            // Pending callbacks may alter reference counts before release.
            areas.effects.transfer(keep, &[]);
            items
        } else {
            areas.effects.transfer(keep, items)
        };
        if pending.is_empty() {
            return None;
        }
        let items = pending.to_vec();
        Some(Self { records: world.shared.areas.clone(), items })
    }

    pub fn release_active(world: &mut crate::World) -> Option<Self> {
        let records = &world.shared.areas;
        let pending = world.area_effects.effects.transfer(&[], world.active_area_effects.items());
        if pending.is_empty() {
            world.active_area_effects.clear();
            None
        } else {
            Some(Self { records: records.clone(), items: pending.to_vec() })
        }
    }

    pub(crate) fn clear_unit(world: &mut crate::World, unit: UnitHandle, kind: UnitEffectList) -> Option<Self> {
        let record = rec::unit_in(world, unit).expect("live effect owner");
        let items = kind.get(&record.complex).items();
        if items.is_empty() {
            return None;
        }
        if let Some(pending) = Self::pending(world, unit, kind, &[]) {
            return Some(pending);
        }
        kind.get_mut(&mut rec::unit_mut_in(world, unit).unwrap().complex).clear();
        None
    }

    pub(crate) fn select(world: &mut crate::World, unit: UnitHandle) -> Option<(Self, ae::EeAreaEffectList)> {
        let record = rec::unit_in(world, unit).expect("live effect owner");
        let items = record.complex.affecting_area_effects.items();
        if items.is_empty() {
            return None;
        }
        let kept = world.area_effects.winners_in(world, items);
        if let Some(pending) = Self::pending(world, unit, UnitEffectList::Affecting, kept.items()) {
            return Some((pending, kept));
        }
        rec::unit_mut_in(world, unit).unwrap().complex.affecting_area_effects = kept;
        None
    }

    pub fn release(self, owner: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) {
        self.records.release_all(owner, &self.items, &[], sim_world);
    }

    #[cfg(not(test))]
    pub(super) fn replace(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        keep: &[AreaEffectHandle],
        sim_world: &mut crate::World,
    ) {
        self.records.release_all(owner, &self.items, keep, sim_world);
    }
}

/// The four lines of an area effect in an out-of-sync report.
pub(crate) fn dump_text(effect: &EeAreaEffectFields, owner: Option<u32>) -> String {
    format!(
        concat!(
            "OUT OF SYNCH DUMP:  Area Effect Position Location X: {:6.6}\n",
            "OUT OF SYNCH DUMP:  Area Effect Position Location Y: {:6.6}\n",
            "OUT OF SYNCH DUMP:  Area Effect Owning Unit ID #{:08x}\n",
            "OUT OF SYNCH DUMP:  Area Effect Player Number {}\n",
        ),
        f64::from(effect.location.x),
        f64::from(effect.location.y),
        owner.unwrap_or(u32::MAX),
        effect.player
    )
}

#[test]
fn effect_dump_preserves_fractional_coordinates_and_missing_owner() {
    use ee_base::math::types::Ge2DPoint;
    let fields = EeAreaEffectFields { location: Ge2DPoint { x: -12.5, y: 0.25 }, player: 7, ..Default::default() };
    assert_eq!(
        dump_text(&fields, None),
        concat!(
            "OUT OF SYNCH DUMP:  Area Effect Position Location X: -12.500000\n",
            "OUT OF SYNCH DUMP:  Area Effect Position Location Y: 0.250000\n",
            "OUT OF SYNCH DUMP:  Area Effect Owning Unit ID #ffffffff\n",
            "OUT OF SYNCH DUMP:  Area Effect Player Number 7\n",
        )
    );
    assert!(dump_text(&fields, Some(0xabc)).contains("#00000abc\n"));
}

#[cfg(test)]
#[path = "area_records_tests.rs"]
mod tests;
