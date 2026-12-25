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
mod tests {
    use super::*;
    use crate::tech::area_effect::{EeAreaEffectCount, EeAreaEffectTemplateLinks};

    use crate::world::game_hooks::{GameWorld, WorldAccess};
    use std::panic::Location;
    use std::sync::Mutex;

    struct TestOwner(Mutex<WorldAccess>);
    impl GameWorld for TestOwner {
        fn read(&self, caller: &'static Location<'static>, f: &mut dyn FnMut(&crate::World)) {
            self.0.lock().unwrap().read(caller, f);
        }
        fn write(&self, caller: &'static Location<'static>, f: &mut dyn FnMut(&mut crate::World)) {
            self.0.lock().unwrap().write(caller, f);
        }
    }

    #[test]
    fn template_rows_keep_empty_slots_and_their_graphics_outlive_a_new_table() {
        use crate::world::graphic_effects::EffectRow;
        let records = AreaRecords::default();
        let graphic = || Some(EffectRow { fields: Default::default(), object: None, linked: [0; 3] });
        records.graphic_effects.replace(vec![None, graphic(), graphic()]);
        let effects = [1, 2].map(|index| records.graphic_effects.id(index));
        let media = Some(GraphicObjectHandle::fixture(70));
        let mut data = ae::EeAreaEffectData {
            kind: EEAreaEffectKind::kAreaEffectHealing as i32,
            radius: 3.,
            graphic_effect: 2,
            graphic_effect18: 1,
            media: 7,
            ..Default::default()
        };
        let mut slots = Vec::new();
        for id in [0, -1] {
            data.id = id;
            assert_eq!(data.media_index(), None);
            slots.push(records.make_template(&data, media));
        }
        data.id = 4;
        assert_eq!(data.media_index(), Some(7));
        slots.push(records.make_template(&data, media));
        data.media = 0;
        data.graphic_effect = -1;
        data.graphic_effect18 = 5;
        slots.push(records.make_template(&data, media));
        assert!(slots[..2].iter().all(Option::is_none));
        let template = slots[2].take().unwrap();
        let (fields, graphics, sound) = records.capture_template(&template);
        assert_eq!((fields.id, fields.kind, fields.radius), (4, Some(EEAreaEffectKind::kAreaEffectHealing), 3.));
        assert_eq!(template.fields.radius, 3.);
        assert_eq!((graphics, sound), ([2, 1], 70));
        let empty = slots[3].take().unwrap();
        assert_eq!(empty.links, EeAreaEffectTemplateLinks::default());
        drop(empty);
        records.graphic_effects.replace(Vec::new());
        let live = effects.map(|effect| records.graphic_effects.read(effect, |_| ()).is_some());
        assert_eq!(live, [true, true]);
        drop(template);
    }

    #[test]
    fn area_lookup_records_only_the_first_in_range_effect_in_its_world() {
        use crate::app::capture::{record_bytes, tests::recorded_on};
        use crate::astar::cm_capture::CNTQ;
        use ee_base::math::types::Ge2DPoint;

        let mut world = crate::World::new();
        crate::astar::world_view::install_manager(&mut world);
        let handle = AreaEffectHandle::fixture(1);
        let candidate = |x| Candidate {
            handle,
            template: EeAreaEffectTemplateFields { shape: 1, radius: 2., unit_set: 0, ..Default::default() },
            location: Ge2DPoint { x, y: 6. },
            scale: 1.,
        };
        let search = AreaSearch(vec![candidate(30.), candidate(4.), candidate(5.)]);
        let bytes = recorded_on("area region", world.shared.recording.clone(), |_| {
            assert_eq!(search.find_in(&world, Ge2DPoint { x: 5., y: 6. }), Some(handle));
        });
        // The first candidate is outside the square. The second queries the
        // effect position and finds region zero on this empty map, ending the search.
        let payload: Vec<_> = [17u32, 4, 6, 4, 0].into_iter().flat_map(u32::to_le_bytes).collect();
        assert_eq!(bytes, record_bytes(CNTQ, &payload));
    }

    #[test]
    fn local_coverage_obeys_the_installed_surface_regions_without_a_live_manager() {
        use crate::astar::cm::{EeAStarCmRecord, EeAStarCmTable as Table};
        use ee_base::math::types::Ge2DPoint;

        let mut world = crate::World::new();
        let mut map = Box::new(crate::world::Map::new(1.));
        map.rts.size = 2;
        map.reserve_tiles(2);
        map.reset_grid(4);
        let mut terrain = EeAStarCmRecord::new();
        terrain.width = 2;
        terrain.height = 2;
        terrain.sub_sector_ids = Some(vec![1, 2, 0, 0].into());
        let tables = &mut terrain.tables_mut().tables;
        tables[Table::PathAreas as usize] = vec![None];
        tables[Table::PathSubSectors as usize] = vec![None];
        for y in 0..2 {
            let (index, _) = map.take_next_tile(0.).unwrap();
            map.set_grid_slot(0, y, Some(index));
            let (id, area) = world.areas_mut().alloc(Table::PathAreas);
            let region = y as u16 + 1;
            let path = &mut world.areas_mut().path_area_mut(id).unwrap().rec;
            path.id = region;
            path.surface_region = region;
            let (_, sub) = world.areas_mut().alloc(Table::PathSubSectors);
            let record = &mut world.areas_mut().sub_mut(sub).unwrap().rec;
            record.is_stale = false;
            record.path_area_id = region;
            tables[Table::PathAreas as usize].push(Some(area));
            tables[Table::PathSubSectors as usize].push(Some(sub));
        }
        world.install_map(map);
        crate::astar::pm::install_standalone(&mut world, terrain);
        let template = EeAreaEffectTemplateFields { shape: 1, radius: 2., unit_set: 5, ..Default::default() };
        let covers = |y| {
            ae::is_within(
                &mut Regions(&world),
                &template,
                Ge2DPoint { x: 0., y: 0. },
                Ge2DPoint { x: 0., y },
                1.,
                false,
            )
        };
        assert!(covers(0.));
        assert!(!covers(1.));
    }

    #[test]
    fn coverage_checks_the_unit_set_build_state_and_template_radius() {
        use crate::app::unit_sets::{DbUnitSet, ReplaceSets};
        use ee_base::math::types::Ge2DPoint;
        let mut world = crate::World::new();
        let records = AreaRecords::default();
        let template = Some(records.template_from_parts(
            EeAreaEffectTemplateFields {
                kind: Some(EEAreaEffectKind::kAreaEffectConversionImmunity),
                mode: 4,
                shape: 1,
                unit_set: 4,
                radius: 2.,
                ..Default::default()
            },
            Default::default(),
        ));
        let effect = world.area_effects.construct(template, || 0).unwrap();
        let (id, unit) = {
            let mut u = Box::new(crate::world::Unit::new(true));
            u.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
            u.complex.is_built = false;
            u.physical_model.location.m[0][3] = 5.;
            u.physical_model.location.m[1][3] = 6.;
            world.units_mut().insert(u, false)
        };
        let covers = |w: &crate::World, x| {
            w.area_effects
                .coverage_in(w, effect, unit, Some((0, Ge2DPoint { x, y: 6. })))
                .is_some_and(|check| check.covers_in(w))
        };
        ReplaceSets(&[]).apply_in(&mut world);
        assert!(!covers(&world, 5.));
        let mut rows = vec![DbUnitSet::default(); 5];
        rows[4].id = 4;
        ReplaceSets(&rows).apply_in(&mut world);
        assert!(!covers(&world, 5.));
        world.units_mut().get_mut(id).unwrap().complex.is_built = true;
        assert!(covers(&world, 7.));
        assert!(!covers(&world, 7.1));
        ReplaceSets(&[]).apply_in(&mut world);
        assert!(!covers(&world, 5.));
    }

    #[test]
    fn lookup_respects_immunity_direction_exclusions_and_protected_owners() {
        use ee_base::math::types::Ge2DPoint;
        let mut world = crate::World::new();
        let records = world.shared.areas.clone();
        let immunity = EEAreaEffectKind::kAreaEffectConversionImmunity;
        let t = Some(records.template_from_parts(
            EeAreaEffectTemplateFields { kind: Some(immunity), mode: 1, ..Default::default() },
            Default::default(),
        ));
        let a = world.area_effects.construct(t.clone(), || 0).unwrap();
        let b = world.area_effects.construct(t, || 0).unwrap();
        world.active_area_effects.items = vec![a, b];
        let (id, unit) = {
            let mut owner = Box::new(crate::world::Unit::new(true));
            owner.complex.area_effects.items.push(a);
            world.units_mut().insert(owner, false)
        };
        let owner = Some(unit);
        world.area_effects.effects.update(a, |r| r.fields.unit = owner);
        let at = Ge2DPoint { x: 3., y: 4. };
        let player = world.area_effects.fields(a).player as u32;
        let other = player.wrapping_add(1);
        let find = |w: &crate::World, search, at, player, exclude| {
            w.area_effects.search_in(w, search, player, exclude).find_in(w, at)
        };
        assert_eq!(find(&world, Search::Effect(immunity), at, player, None), Some(a));
        assert_eq!(find(&world, Search::Immunity(immunity), at, player, None), None);
        assert_eq!(find(&world, Search::Immunity(immunity), at, other, owner), Some(b));
        {
            let cx = &mut world.units_mut().get_mut(id).unwrap().complex;
            cx.is_disabled = true;
            cx.disabled_reason = Some(ee_data::known::calamity::MIND_CONTROL);
        }
        assert_eq!(find(&world, Search::Effect(immunity), at, player, None), Some(b));
    }

    #[test]
    fn spawn_cloak_preserves_first_match_even_without_a_valid_owner() {
        use ee_base::math::types::Ge2DPoint;
        let mut world = crate::World::new();
        let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        let records = &world.shared.areas;
        let template = Some(records.template_from_parts(
            EeAreaEffectTemplateFields {
                kind: Some(EEAreaEffectKind::kAreaEffectCloaking),
                mode: 4,
                ..Default::default()
            },
            Default::default(),
        ));
        let mut create = || world.area_effects.construct(template.clone(), || 0).unwrap();
        let first = create();
        let second = create();
        world.active_area_effects.items = vec![first, second];
        let point = Ge2DPoint { x: 1., y: 2. };
        let check = world.area_effects.spawn_cloak_in(&world, unit, 0, point);
        assert_eq!(check.checks.len(), 1);
        assert_eq!(check.checks[0].0.handle, first);
        assert!(!check.covered_in(&world));
        world.area_effects.effects.update(first, |r| r.fields.unit = Some(unit));
        world.units_mut().remove(id);
        assert!(!world.area_effects.spawn_cloak_in(&world, unit, 0, point).covered_in(&world));
    }

    #[test]
    fn silent_areas_release_together_after_any_queued_observer_sees_the_first_owner() {
        use crate::world::{
            effects::EffectHandle,
            game_hooks::{Access, LocalHost, WorldStore},
        };
        use std::sync::atomic::{AtomicUsize, Ordering};
        struct Probe {
            store: WorldStore,
            first: AreaEffectHandle,
            key: crate::ids::UnitId,
            edits: AtomicUsize,
            callbacks: AtomicUsize,
        }
        impl GameWorld for Probe {
            fn access(&self, _: &'static Location<'static>) -> Access<'_> {
                self.edits.fetch_add(1, Ordering::SeqCst);
                Access::Connected(self)
            }
        }
        impl LocalHost for Probe {
            fn store(&self) -> &WorldStore {
                &self.store
            }
            fn deliver_in(&self, batch: Vec<crate::world::outputs::Output>, sim_world: &mut crate::World) {
                assert_eq!(batch.len(), 1);
                self.callbacks.fetch_add(1, Ordering::SeqCst);
                {
                    let w = &mut *sim_world;
                    {
                        assert_eq!(w.units().holders(self.key), Some(3));
                        w.area_effects.effects.read(self.first, |effect| {
                            assert_eq!(effect.count.reference_count, 0);
                            assert!(effect.fields.unit.is_some());
                        });
                    }
                };
            }
        }
        for queued in [false, true] {
            let mut world = crate::World::new();
            let records = world.shared.areas.clone();
            let (key, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
            let items = [(); 2].map(|_| {
                world.units_mut().add_holder(key).unwrap();
                let template = records.template_from_parts(
                    EeAreaEffectTemplateFields {
                        kind: Some(EEAreaEffectKind::kAreaEffectHealing),
                        ..Default::default()
                    },
                    Default::default(),
                );
                let effect = world.area_effects.construct(Some(template), || 0).unwrap();
                world.area_effects.effects.update(effect, |r| r.fields.unit = Some(unit));
                effect
            });
            if queued {
                world.destroy_effect(EffectHandle(1));
            }
            let owner = Probe {
                store: WorldStore::new(world),
                first: items[0],
                key,
                edits: Default::default(),
                callbacks: Default::default(),
            };
            (&owner as &dyn crate::world::game_hooks::GameWorld)
                .update(|sim_world| records.release_all(&owner, &items, &[], sim_world));
            assert_eq!(owner.callbacks.load(Ordering::SeqCst), usize::from(queued));
            assert_eq!(owner.edits.load(Ordering::SeqCst), 1 + usize::from(queued));
            owner.store.inspect(|w| {
                assert_eq!(w.units().holders(key), Some(1));
                assert!(w.area_effects.effects.objects.is_empty());
            });
        }
    }

    #[test]
    fn template_lifetime_spans_the_last_effect() {
        let mut world = crate::World::new();
        let records = world.shared.areas.clone();
        let make = |kind, links| {
            records.template_from_parts(EeAreaEffectTemplateFields { kind, max_level: 4, ..Default::default() }, links)
        };
        world.area_templates = vec![Some(make(None, Default::default())), None];
        for i in 0..3 {
            let template = world.area_template(AreaEffectId::new(i)).cloned();
            assert!(world.area_effects.construct(template, || panic!()).is_none());
        }
        let healing = world
            .area_effects
            .construct(Some(make(Some(EEAreaEffectKind::kAreaEffectHealing), Default::default())), || {
                panic!("no bonus")
            })
            .unwrap();
        let mut cursor = Releases { keep: &[], items: &[healing], dying: None };
        assert_eq!(cursor.advance(&mut world.area_effects.effects), Some(None));
        assert!(cursor.advance(&mut world.area_effects.effects).is_none());
        records.graphic_effects.replace(vec![
            None,
            Some(crate::world::graphic_effects::EffectRow { fields: Default::default(), object: None, linked: [0; 3] }),
        ]);
        let g = records.graphic_effects.id(1).unwrap();
        let sound = GraphicObjectHandle::fixture(8);
        let links = EeAreaEffectTemplateLinks { graphic_effect: None, graphic_effect18: Some(g), media: Some(sound) };
        world.area_templates[0] = Some(make(Some(EEAreaEffectKind::kAreaEffectMoraleFromBuildings), links));
        let template = world.area_template(AreaEffectId::default()).unwrap();
        let weak = std::sync::Arc::downgrade(template);
        let (_, indices, media_id) = records.capture_template(template);
        assert_eq!((indices, media_id), ([-1, 1], 8));
        records.graphic_effects.replace(Vec::new());
        let head = AreaEffects::prepare(world.area_template(AreaEffectId::default()).cloned(), || 2).unwrap();
        world.release_area_templates();
        let effect = world.area_effects.effects.insert(head);
        assert_eq!(weak.strong_count(), 1);
        assert!(records.graphic_effects.read(g, |_| ()).is_some());
        assert!(world.area_templates.is_empty());
        assert_eq!(world.area_effects.fields(effect).max, 6);
        let before_attachment = world.area_effects.snapshot(effect);
        let owner = UnitHandle::fixture(1);
        world.area_effects.effects.update(effect, |r| r.fields.unit = Some(owner));
        let mut cursor = Releases { keep: &[], items: &[effect], dying: None };
        assert_eq!(cursor.advance(&mut world.area_effects.effects), Some(Some(owner)));
        assert_eq!(world.area_effects.fields(effect).unit, Some(owner));
        assert!(weak.upgrade().is_none());
        assert!(cursor.advance(&mut world.area_effects.effects).is_none());
        assert_eq!(before_attachment.fields.unit, None);
        assert_eq!(before_attachment.template.max_level, 4);
        assert_eq!(before_attachment.template.kind, Some(EEAreaEffectKind::kAreaEffectMoraleFromBuildings));
    }

    #[test]
    fn generated_effect_binds_the_current_owner_and_transfers_one_reference() {
        let mut world = crate::World::new();
        let player = crate::ids::PlayerId::new(2).unwrap();
        let mut owner = Box::new(crate::world::Player::new());
        owner.rts.player_id = 5;
        world.set_player(player, owner);
        let effect = world.area_effects.effects.insert(AreaEffectHead {
            template: None,
            count: EeAreaEffectCount { reference_count: 1 },
            fields: Default::default(),
        });
        let (key, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        let count = world.units().holders(key).unwrap();
        world.units_mut().get_mut(key).unwrap().rts.player = Some(player);
        assert_eq!(
            AreaRecords::attach_generated(crate::units::step::UnitStep::retained(&mut world, key), effect),
            Some(effect)
        );
        assert_eq!(world.area_effects.fields(effect).unit, Some(unit));
        assert_eq!(world.area_effects.fields(effect).player, 5);
        assert_eq!(world.units().holders(key), Some(count + 1));
        assert_eq!(world.units().get(key).unwrap().complex.area_effects.items, [effect]);
        assert_eq!(world.area_effects.effects.read(effect, |r| r.count.reference_count), 1);
        let missing = world.area_effects.effects.insert(AreaEffectHead {
            template: None,
            count: EeAreaEffectCount { reference_count: 1 },
            fields: Default::default(),
        });
        world.units_mut().remove(key);
        assert!(
            AreaRecords::attach_generated(crate::units::step::UnitStep::retained(&mut world, key), missing).is_none()
        );
        assert!(world.area_effects.fields(missing).unit.is_none());
    }

    #[test]
    fn generated_effects_use_owner_id_and_mark_only_building_morale_dirty() {
        use crate::units::uc_body::UnitEdit;
        let session: &dyn GameWorld = &TestOwner(Mutex::new(WorldAccess::new(crate::World::new())));
        let (id, unit) = session.update(|w| {
            let mut u = Box::new(crate::world::Unit::new(true));
            u.rts.unit_id = 0x123;
            w.units_mut().insert(u, false)
        });
        let make = |kind| {
            session.update(|w| {
                let template = w.shared.areas.template_from_parts(
                    EeAreaEffectTemplateFields { kind: Some(kind), ..Default::default() },
                    Default::default(),
                );
                w.units_mut().add_holder(id).unwrap();
                let effect = w.area_effects.effects.insert(AreaEffectHead {
                    template: Some(template.into()),
                    count: EeAreaEffectCount { reference_count: 1 },
                    fields: EeAreaEffectFields { kind: Some(kind), unit: Some(unit), player: 5, ..Default::default() },
                });
                let handle = effect;
                UnitEdit::AddGeneratedEffect(handle).apply_in(w, unit).unwrap();
                handle
            })
        };
        let morale = make(EEAreaEffectKind::kAreaEffectMoraleFromBuildings);
        let healing = make(EEAreaEffectKind::kAreaEffectHealing);
        session.update(|world| {
            let mut owner = Box::new(crate::world::Player::new());
            owner.objects.first_unit = Some(unit);
            world.units_mut().get_mut(id).unwrap().unit.complex_unit = Some(id);
            let player = world.register_unplaced_player(owner);
            crate::units::uu_body::mark_generated(world, Some(player));
            world.take_player_by_addr(player).unwrap();
        });
        session.inspect(|w| assert_eq!(w.units().get(id).unwrap().complex.area_effects.items, [morale, healing]));
        session.inspect(|w| {
            assert!(w.area_effects.fields(morale).dirty);
            assert!(!w.area_effects.fields(healing).dirty);
            assert_eq!(AreaEffects::checksum_in(w, morale), 0x123 + 5);
            assert!(w.area_effects.dump_in(w, healing).contains("#00000123"));
        });
        let links = session.update(|w| AreaLinks::clear_unit(w, unit, UnitEffectList::Generated)).unwrap();
        session.update(|sim_world| links.release(session, sim_world));
        session.update(|w| {
            assert!(w.area_effects.effects.objects.is_empty());
            UnitEdit::ClearReleasedEffects(UnitEffectList::Generated).apply_in(w, unit).unwrap();
            assert!(w.units().get(id).unwrap().complex.area_effects.items.is_empty());
            w.units_mut().remove(id);
        });
    }

    #[test]
    fn winner_is_retained_before_the_first_destructor_and_the_old_list_remains_visible() {
        let mut world = crate::World::new();
        let (key, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);

        let winner = world.area_effects.fixture_healing(6);
        let loser = world.area_effects.fixture_healing(1);
        let trailing = world.area_effects.fixture_healing(3);
        world.area_effects.effects.retain(trailing);
        // The winner is itself a final reference before selection. The
        // extra trailing holder must survive the loser's release callback.
        let original = vec![winner, loser, trailing];
        world.units_mut().get_mut(key).unwrap().complex.affecting_area_effects.items = original.clone();
        let (links, kept) = AreaLinks::select(&mut world, unit).unwrap();
        assert_eq!(kept.items, [winner]);
        assert_eq!(links.items, [loser, trailing]);
        let count = |w: &crate::World, effect: AreaEffectHandle| {
            w.area_effects.effects.read(effect, |e| e.count.reference_count)
        };
        let counts = |w: &crate::World| [winner, loser, trailing].map(|effect| count(w, effect));
        assert_eq!(counts(&world), [1, 1, 2]);
        world.area_effects.effects.update(loser, |e| e.fields.unit = Some(unit));
        let mut releases = Releases { items: &links.items, keep: &[], dying: None };
        let owner = releases.advance(&mut world.area_effects.effects).unwrap();
        assert_eq!(owner.unwrap().raw(), unit.raw());
        assert_eq!(world.units().get(key).unwrap().complex.affecting_area_effects.items, original);
        assert_eq!(counts(&world), [1, 0, 2]);
        world.area_effects.effects.retain(trailing);
        assert!(releases.advance(&mut world.area_effects.effects).is_none());
        assert_eq!(count(&world, trailing), 2);
        world.units_mut().get_mut(key).unwrap().complex.affecting_area_effects = kept;
        assert!(AreaLinks::select(&mut world, unit).is_none());
        assert_eq!(count(&world, winner), 1);
    }

    #[test]
    fn shared_duplicate_lists_clear_without_a_callback_but_queued_output_delays_release() {
        let mut world = crate::World::new();
        let (key, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);

        let effect = world.area_effects.fixture_healing(6);
        for _ in 0..2 {
            world.area_effects.effects.retain(effect);
        }
        world.units_mut().get_mut(key).unwrap().complex.affecting_area_effects.items = vec![effect, effect];
        world.destroy_effect(crate::world::effects::EffectHandle(7));
        let pending = AreaLinks::clear_unit(&mut world, unit, UnitEffectList::Affecting).unwrap();
        assert_eq!(pending.items, [effect, effect]);
        assert_eq!(world.area_effects.effects.read(effect, |e| e.count.reference_count), 3);
        assert_eq!(world.take_outputs().unwrap().len(), 1);
        // Pending work has no automatic release. Recalculate after dropping
        // the plan, with no intervening callback.
        drop(pending);
        assert!(AreaLinks::clear_unit(&mut world, unit, UnitEffectList::Affecting).is_none());
        assert!(world.units().get(key).unwrap().complex.affecting_area_effects.is_empty());
        assert_eq!(world.area_effects.effects.read(effect, |e| e.count.reference_count), 1);
    }

    #[test]
    fn strongest_groups_preserve_ties_apply_unsigned_order_and_append_winners() {
        let mut world = crate::World::new();

        let make = |world: &mut crate::World, kind, level| {
            let t = world.shared.areas.template_from_parts(
                EeAreaEffectTemplateFields { kind: Some(kind), level, ..Default::default() },
                Default::default(),
            );
            world.area_effects.effects.insert(AreaEffectHead {
                template: Some(t.clone().into()),
                count: EeAreaEffectCount { reference_count: 1 },
                fields: EeAreaEffectFields { kind: Some(kind), max: level, count: level, ..Default::default() },
            })
        };
        let first = make(&mut world, EEAreaEffectKind::kAreaEffectMoraleFromBuildings, 3);
        let other = make(&mut world, EEAreaEffectKind::kAreaEffectHealing, 9);
        for (level, replace) in [(2, false), (3, false), (5, true), (-1, true)] {
            let next = make(&mut world, EEAreaEffectKind::kAreaEffectMorale, level);
            let got = world.area_effects.winners_in(&world, &[first, other, next]);
            assert_eq!(got.items, if replace { [other, next] } else { [first, other] });
        }
        let mut unit = crate::world::Unit::new(true);
        world.units_mut().name(&mut unit);
        unit.complex.affecting_area_effects.items =
            vec![first, other, make(&mut world, EEAreaEffectKind::kAreaEffectMorale, 5)];
        let mut damage = ModifierPass::damage(100);
        assert!(damage.advance(&world, &unit).is_none());
        assert_eq!(damage.value, 50);
        let mut cloak = ModifierPass::cloak();
        assert!(!cloak.has_cloak(&world, &unit));
        assert!(cloak.advance(&world, &unit).is_none());
        assert_eq!(cloak.value, 0);

        // Pause to emit the graphic, then see the updated list.
        // The replacement modifies the original 100.
        world.area_effects.replace_graphic(first, GraphicEffectId::from_handle(7));
        let mut pass = ModifierPass::damage(100);
        let graphic = pass.advance(&world, &unit).unwrap();
        assert_eq!(pass.value, 70);
        use crate::world::effects::{EffectPlace, EffectRequest};
        use crate::world::game_hooks::{GameWorld, TestOwner};
        use crate::world::outputs::Output;
        let replacement = make(&mut world, EEAreaEffectKind::kAreaEffectMorale, 2);
        let owner: &dyn GameWorld = &TestOwner(std::sync::Mutex::new(world));
        owner.update(|sim_world| graphic.show(owner, sim_world));
        let request = EffectRequest {
            graphic_effect: GraphicEffectId::from_handle(7),
            place: EffectPlace::Unit { unit: unit.key(), keeps_unit: false, tag_point: 0, goal_index: 0 },
        };
        assert_eq!(owner.update(crate::World::take_outputs).unwrap(), [Output::Effect { request, reserved: None }]);
        unit.complex.affecting_area_effects.items[2] = replacement;
        assert!(owner.inspect(|world| pass.advance(world, &unit)).is_none());
        assert_eq!(pass.value, 80);
    }

    #[test]
    fn worlds_do_not_share_area_tables_and_records_remain_accessible_during_teardown() {
        use crate::world::game_hooks::WorldAccess;
        let a = WorldAccess::new(crate::World::new());
        let b = WorldAccess::new(crate::World::new());
        let areas = a.areas();
        a.update(|world| assert!(std::sync::Arc::ptr_eq(&world.shared.areas, &a.areas())));
        assert!(!std::sync::Arc::ptr_eq(&areas, &b.areas()));
        let owned = std::sync::Arc::downgrade(&a.shared());
        let catalog = std::sync::Arc::downgrade(&a.shared().graphic_effects);
        let env = a.shared().environment.clone();
        a.update(|world| {
            assert!(std::sync::Arc::ptr_eq(&areas.graphics, &world.shared.graphics));
            assert!(std::sync::Arc::ptr_eq(&areas.graphic_effects, &world.shared.graphic_effects));
            assert!(std::sync::Arc::ptr_eq(&areas.sounds, &world.shared.sounds));
            assert!(std::sync::Arc::ptr_eq(&areas.graphic_effects, world.shared.environment.graphic_effects()));
        });
        drop(a);
        assert!(owned.upgrade().is_none());
        assert!(!std::sync::Arc::ptr_eq(&areas.graphics, &b.areas().graphics));
        assert!(!std::sync::Arc::ptr_eq(&areas.graphic_effects, b.shared().environment.graphic_effects()));
        assert!(std::sync::Arc::ptr_eq(&areas, &env.areas));
        drop(areas);
        assert!(catalog.upgrade().is_some());
        drop(env);
        assert!(catalog.upgrade().is_none());
    }

    #[test]
    fn last_reference_keeps_records_live_during_nested_destruction() {
        let records = AreaRecords::default();
        let template = records.template_from_parts(
            EeAreaEffectTemplateFields {
                kind: Some(EEAreaEffectKind::kAreaEffectHealing),
                level: 2,
                ..Default::default()
            },
            Default::default(),
        );
        let mut world = crate::World::new();
        let effect = world.area_effects.construct(Some(template.clone()), || 0).unwrap();
        world.area_effects.effects.retain(effect);
        world.area_effects.effects.update(effect, |e| {
            e.fields.location.x = 12.5;
            e.fields.unit = Some(UnitHandle::fixture(1));
        });
        let mut first = Releases { items: &[effect], keep: &[], dying: None };
        assert!(first.advance(&mut world.area_effects.effects).is_none());
        assert_eq!(world.area_effects.effects.read(effect, |e| e.count.reference_count), 1);
        let mut last = Releases { items: &[effect], keep: &[], dying: None };
        let owner = last.advance(&mut world.area_effects.effects).unwrap();
        assert_eq!(owner, Some(UnitHandle::fixture(1)));
        assert_eq!(std::sync::Arc::strong_count(&template), 1);
        let nested = world.area_effects.fixture_healing(4);
        let mut inner = Releases { items: &[nested], keep: &[], dying: None };
        assert!(inner.advance(&mut world.area_effects.effects).is_some());
        assert!(inner.advance(&mut world.area_effects.effects).is_none());
        assert_eq!(world.area_effects.fields(effect).location.x, 12.5);
        assert_eq!(world.area_effects.template_fields(effect).level, 2);
        assert!(last.advance(&mut world.area_effects.effects).is_none());
        assert!(world.area_effects.effects.objects.is_empty());
    }

    #[test]
    fn morale_recount_uses_the_borrowed_owners_scale_and_caps_the_level() {
        use ee_base::math::types::Ge2DPoint;

        let mut world = crate::World::new();
        let mut stats = crate::world::UnitClassUpgrade::new(None);
        stats.fields.area_effect_scale = 1.5;
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.unit.stats = Some(world.register_upgrade(stats));
        let (_, handle) = world.units_mut().insert(unit, false);

        let template = EeAreaEffectTemplateFields { radius: 4., ..Default::default() };
        let mut source = ModifierOwner { world: &world, owner: None };
        assert_eq!(ae::radius(&mut source, &template), 4.);
        source.owner = Some(handle);
        assert_eq!(ae::radius(&mut source, &template), 6.);
        let mut effect = ae::init(EEAreaEffectKind::kAreaEffectMoraleFromBuildings, 8, 0);
        effect.unit = source.owner;
        let at = Ge2DPoint { x: 10., y: 10. };
        ae::recount(&mut source, &mut effect, &template, at, |area| {
            assert_eq!(area.rect, (4, 4, 15, 15));
            12
        });
        assert_eq!(ae::level(&mut source, &effect, &template), 8);
        assert!(!effect.dirty);
    }

    #[test]
    fn two_world_owners_isolate_area_owner_queries_without_global_hooks() {
        let first = TestOwner(Mutex::new(WorldAccess::new(crate::World::new())));
        let second = TestOwner(Mutex::new(WorldAccess::new(crate::World::new())));
        let populate = |owner: &TestOwner, (unit_id, hp): (u32, i32), bonus: f32| {
            let areas = owner.0.lock().unwrap().areas();
            let t = areas.template_from_parts(
                EeAreaEffectTemplateFields {
                    kind: Some(EEAreaEffectKind::kAreaEffectMoraleFromBuildings),
                    radius: 10.0,
                    level: 1,
                    ..Default::default()
                },
                Default::default(),
            );
            let (unit_handle, effect_a, effect_b) = (owner as &dyn GameWorld).update(|w| {
                let cid = crate::ids::ClassId::new(1);
                let mut cls = crate::world::UnitClass::new();
                cls.fields.garrison_bonus = bonus;
                w.unit_classes_mut().insert(cid, cls);

                let mut u = Box::new(crate::world::Unit::new(true));
                u.rts.unit_id = unit_id;
                u.unit.hit_points = hp;
                u.unit.unit_class = Some(cid);
                let (uid, handle) = w.units_mut().insert(u, false);
                let owner_handle = Some(handle);

                let mut mk = |level| {
                    w.area_effects.effects.insert(AreaEffectHead {
                        count: EeAreaEffectCount { reference_count: 1 },
                        template: Some(t.clone().into()),
                        fields: EeAreaEffectFields {
                            kind: Some(EEAreaEffectKind::kAreaEffectMoraleFromBuildings),
                            unit: owner_handle,
                            player: 2,
                            max: level,
                            count: level,
                            ..Default::default()
                        },
                    })
                };
                let weak = mk(2);
                let strong = mk(6);
                w.units_mut().get_mut(uid).unwrap().complex.affecting_area_effects.items = vec![weak, strong];
                (handle, weak, strong)
            });
            (unit_handle, effect_a, effect_b)
        };

        let (unit_a, weak_a, strong_a) = populate(&first, (0x111, 50), 1.5);
        let (unit_b, weak_b, strong_b) = populate(&second, (0x222, 90), 3.0);

        for (owner, unit, weak, strong, id) in
            [(&first, unit_a, weak_a, strong_a, 0x111), (&second, unit_b, weak_b, strong_b, 0x222)]
        {
            (owner as &dyn GameWorld).inspect(|world| {
                let areas = &world.area_effects;
                let (winners, previous) = areas.strongest_in(world, unit);
                assert_eq!(winners.items, [strong]);
                assert_eq!(previous, [weak, strong]);
                assert_eq!(areas.level_in(world, weak), 2);
                assert_eq!(areas.level_in(world, strong), 6);
                assert_eq!(areas.radius_in(world, strong), 0.0);
                assert_eq!(AreaEffects::checksum_in(world, weak), id + 2);
                assert!(areas.dump_in(world, strong).contains(&format!("#{id:08x}")));
            });
        }
        // The same class ID has distinct garrison bonuses in these two worlds.
        for (owner, effect, expected) in [(&first, weak_a, 15), (&second, weak_b, 30)] {
            let strength = (owner as &dyn GameWorld).update(|w| {
                w.area_effects
                    .effects
                    .update(effect, |e| e.fields.kind = Some(EEAreaEffectKind::kAreaEffectEconomyFromUnits));
                w.area_effects.snapshot(effect).strength_in(w)
            });
            assert_eq!(strength, expected);
        }
    }
}
