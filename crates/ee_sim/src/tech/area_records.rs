//! Stable ownership for area effects and templates. The simulation keeps each object's
//! effect address stable. Immutable template definitions are shared by their holders.
//! The links inside a record are typed handles, never followed by the store.

#[path = "area_checkpoint.rs"]
mod checkpoint;
pub use checkpoint::{AreaCheckpoint, AreaCheckpointError, AreaLoads};

use crate::astar::cm_query::PathRegion;
use crate::ids::{AreaEffectHandle, AreaGraphicHandle, AreaMediaHandle, AreaOwnerHandle};
use crate::tech::area_effect::{self as ae, EeAreaEffectFields, EeAreaEffectTemplateFields, UnitEffectList};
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
    pub fn capture(world: &crate::World, index: u32) -> Self {
        Self {
            template: world.area_template(index).cloned(),
            morale: crate::world::view::game_variant(world).map(|variant| variant.mMoraleBonus),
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
    kind: i32,
    original: i32,
    pub(crate) value: i32,
}

pub(crate) struct ModifierGraphic {
    graphic: AreaGraphicHandle,
    unit: u64,
}

impl ModifierGraphic {
    pub(crate) fn show(self, owner: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) {
        use crate::world::effects::{EffectPlace, EffectRequest};
        crate::world::outputs::MediaRequest::effect(EffectRequest {
            graphic_effect: self.graphic.raw() as u64,
            place: EffectPlace::Unit { unit: self.unit, keeps_unit: false, tag_point: 0, goal_index: 0 },
        })
        .submit(owner, sim_world);
    }
}

impl ModifierPass {
    pub(crate) fn damage(hit: i32) -> Self {
        Self { index: 0, kind: ae::EE_AREA_EFFECT_MODIFY_DAMAGE, original: hit, value: hit }
    }

    pub(crate) fn cloak() -> Self {
        Self { index: 0, kind: ae::EE_AREA_EFFECT_MODIFY_CLOAK, original: 0, value: 0 }
    }

    pub(crate) fn advance(&mut self, world: &crate::World, unit: &crate::world::Unit) -> Option<ModifierGraphic> {
        let records = &world.area_effects;
        for &effect in unit.complex.mAffectingAreaEffects.items.iter().skip(self.index) {
            self.index += 1;
            let AreaSnapshot { fields: e, template, graphic } = records.snapshot(effect.raw());
            let mut source = ModifierOwner { world, owner: e.mUnit };
            if let Some(modified) = ae::modify(&mut source, &e, &template, self.kind, self.original) {
                self.value = modified;
                if let Some(graphic) = graphic {
                    return Some(ModifierGraphic { graphic, unit: unit.as_handle() });
                }
            }
        }
        None
    }

    pub(crate) fn has_cloak(&self, world: &crate::World, unit: &crate::world::Unit) -> bool {
        self.index != 0
            || unit
                .complex
                .mAffectingAreaEffects
                .items
                .iter()
                .any(|&effect| world.area_effects.affecting_template(effect).0 == ae::EE_AREA_EFFECT_CLOAKING)
    }
}

/// Values used together for one calculation. No table guard or retained
/// definition survives a media or unit callback.
pub struct AreaSnapshot {
    pub fields: EeAreaEffectFields,
    pub template: EeAreaEffectTemplateFields,
    graphic: Option<AreaGraphicHandle>,
}

impl AreaSnapshot {
    pub fn strength_in(&self, world: &crate::World) -> u32 {
        ae::strength(&mut self.modifier_owner(world), &self.fields, &self.template) as u32
    }

    /// Use the same owner inputs for strength, scale and modifiers during capture.
    pub fn modifier_owner<'a>(&self, world: &'a crate::World) -> impl ae::AreaEffectHost + 'a {
        ModifierOwner { world, owner: self.fields.mUnit }
    }
}

struct ModifierOwner<'a> {
    world: &'a crate::World,
    owner: Option<AreaOwnerHandle>,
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
        let Some(unit) = self.owner.and_then(|owner| rec::unit_in(self.world, owner.raw() as u64)) else {
            return reply;
        };
        match call.op {
            ae::EeAreaEffectOp::OwnerHitPoints => reply.value = unit.unit.mHitPoints,
            ae::EeAreaEffectOp::OwnerLeadership => {
                reply.x =
                    unit.unit.mStats.and_then(|s| self.world.upgrade(s.raw_u64())).map_or(0., |s| s.fields.mLeadership)
            }
            ae::EeAreaEffectOp::OwnerGarrisonBonus => {
                reply.x =
                    unit.unit.mUnitClass.and_then(|id| self.world.class(id)).map_or(0., |c| c.fields.mGarrisonBonus);
            }
            _ => unreachable!("unexpected modifier or strength owner query"),
        }
        reply
    }
}

/// Shared media resources only. The session owns all live effects.
#[derive(Default)]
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

impl std::fmt::Debug for AreaRecords {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AreaRecords").finish_non_exhaustive()
    }
}

/// Each allocation stays at one address until its final owner releases it.
#[derive(Default)]
pub struct EffectRecords {
    objects: BTreeMap<usize, Box<AreaEffectHead>>,
}

impl std::fmt::Debug for EffectRecords {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EffectRecords").field("len", &self.objects.len()).finish()
    }
}
impl EffectRecords {
    pub fn insert(&mut self, object: AreaEffectHead) -> usize {
        let object = Box::new(object);
        let id = core::ptr::from_ref(&*object).expose_provenance();
        let previous = self.objects.insert(id, object);
        assert!(previous.is_none());
        id
    }

    /// Copy values before yielding to a callback.
    pub fn read<R>(&self, id: usize, read: impl FnOnce(&AreaEffectHead) -> R) -> R {
        let objects = &self.objects;
        read(objects.get(&id).expect("live area record"))
    }

    /// Do not call a host or reenter the effect table during an update.
    pub fn update<R>(&mut self, id: usize, update: impl FnOnce(&mut AreaEffectHead) -> R) -> R {
        let objects = &mut self.objects;
        update(objects.get_mut(&id).expect("live area record"))
    }

    fn add_reference(record: &mut AreaEffectHead) {
        let count = &mut record.count.mReferenceCount;
        assert_ne!(*count, 0, "retaining a destroyed area record");
        *count = count.checked_add(1).expect("area reference overflow");
    }

    pub fn retain(&mut self, id: usize) {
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
            Self::add_reference(objects.get_mut(&handle.raw()).expect("live winner"));
        }
        for (index, handle) in previous.iter().enumerate() {
            let record = objects.get_mut(&handle.raw()).expect("live area record");
            let count = &mut record.count.mReferenceCount;
            if *count <= 1 {
                return &previous[index..];
            }
            *count -= 1;
        }
        &[]
    }

    fn begin_release(&mut self, id: usize) -> Option<(ae::EeAreaEffectTemplateLinks, Option<AreaOwnerHandle>)> {
        let record = self.objects.get_mut(&id).expect("live area record");
        let count = &mut record.count.mReferenceCount;
        *count = count.checked_sub(1).expect("area reference underflow");
        if *count != 0 {
            return None;
        }
        let template = record.template.as_mut().expect("live area template").take();
        let links = template.links;
        drop(template);
        Some((links, record.fields.mUnit))
    }

    fn finish_release(&mut self, id: usize) {
        let record = self.objects.remove(&id).expect("last area reference");
        assert_eq!(record.count.mReferenceCount, 0);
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
    fn advance(
        &mut self,
        effects: &mut EffectRecords,
    ) -> Option<(ae::EeAreaEffectTemplateLinks, Option<AreaOwnerHandle>)> {
        if let Some(handle) = self.dying.take() {
            effects.finish_release(handle.raw());
        }
        let (&next, rest) = effects.transfer(std::mem::take(&mut self.keep), self.items).split_first()?;
        self.items = rest;
        self.dying = Some(next);
        Some(effects.begin_release(next.raw()).expect("last area reference"))
    }
}

/// Reverse the player test only for immunity searches.
#[derive(Clone, Copy)]
pub enum Search {
    Effect(i32),
    Immunity(i32),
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
        ae::EeAreaEffectReply { value: relation_in(self.0, call.a, call.b), ..Default::default() }
    }
}

fn relation_in(world: &crate::World, player: i32, other: i32) -> i32 {
    let at = |i: i32| super::area_manager::player_at(world, i as usize);
    let p = at(player);
    let q = at(other);
    let a = p.map_or(0, |v| v.handle());
    let b = q.map_or(0, |v| v.handle());
    let mut bits = if a == b { ae::EE_AREA_EFFECT_SAME | ae::EE_AREA_EFFECT_ALLIED } else { 0 };
    if a != b && world.player_by_handle(a).zip(world.player_by_handle(b)).is_some_and(|(p, q)| p.is_allied_with(q)) {
        bits |= ae::EE_AREA_EFFECT_ALLIED;
    }
    if p.zip(q).is_some_and(|(p, q)| p.enemy(q.id() as usize) != 0) {
        bits |= ae::EE_AREA_EFFECT_AT_WAR;
    }
    bits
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

fn owner_scale(world: &crate::World, source: Option<AreaOwnerHandle>) -> Option<f32> {
    source.map(|owner| {
        rec::unit_in(world, owner.raw() as u64)
            .and_then(|u| u.unit.mStats)
            .and_then(|s| world.upgrade(s.raw_u64()))
            .map_or(0., |s| s.fields.mAreaEffectScale)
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
        assert!(self.template.mRadius <= 0.);
        self.covers_in(world)
    }
}

struct Coverage {
    relation: i32,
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
            Relation => r.value = self.target.relation,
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

/// Releasing a template's reference is distinct from unloading its media.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AreaMedia {
    Effect(AreaGraphicHandle, bool),
    Object(crate::ids::AreaMediaHandle, bool),
}

impl AreaMedia {
    fn apply(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        records: &AreaRecords,
        sim_world: &mut crate::World,
    ) {
        match self {
            Self::Effect(effect, load) => {
                records.graphic_effects.load(owner, &records.graphics, effect.raw(), load, false, sim_world)
            }
            Self::Object(object, load) => {
                crate::units::upgrade_media::load_object(
                    owner,
                    &records.graphics,
                    &records.graphic_effects,
                    &records.sounds,
                    object.raw(),
                    load,
                    sim_world,
                );
            }
        }
    }
}

fn media(links: ae::EeAreaEffectTemplateLinks, load: bool, mut emit: impl FnMut(AreaMedia)) {
    for graphic in [links.mGraphicEffect, links.mGraphicEffect18].into_iter().flatten() {
        emit(AreaMedia::Effect(graphic, load));
    }
    if let Some(m) = links.mMedia {
        emit(AreaMedia::Object(m, load));
    }
}

impl ae::EeAreaEffectData {
    /// The game resolves this optional media row before handing the template
    /// to the simulation. Empty slots never request media.
    pub fn media_index(&self) -> Option<u32> {
        (self.mID > 0 && self.mMedia > 0).then_some(self.mMedia as u32)
    }
}

impl crate::World {
    pub fn area_template(&self, index: u32) -> Option<&AreaTemplate> {
        self.area_templates.get(index as usize)?.as_ref()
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
    pub fn make_template(&self, data: &ae::EeAreaEffectData, media: Option<AreaMediaHandle>) -> Option<AreaTemplate> {
        (data.mID > 0).then(|| {
            let mut fields = ae::template_reset();
            ae::template_init(&mut fields, data);
            let graphic = |index: i32| {
                if index <= 0 {
                    return None;
                }
                AreaGraphicHandle::from_raw(self.graphic_effects.get(index as u32))
            };
            let links = ae::EeAreaEffectTemplateLinks {
                mGraphicEffect: graphic(data.mGraphicEffect),
                mGraphicEffect18: graphic(data.mGraphicEffect18),
                mMedia: data.media_index().and(media),
            };
            self.template_from_parts(fields, links)
        })
    }

    pub fn template_from_parts(
        &self,
        fields: EeAreaEffectTemplateFields,
        links: ae::EeAreaEffectTemplateLinks,
    ) -> AreaTemplate {
        for graphic in [links.mGraphicEffect, links.mGraphicEffect18].into_iter().flatten() {
            self.graphic_effects.retain(graphic.raw());
        }
        std::sync::Arc::new(AreaEffectTemplateHead { fields, links, graphics: self.graphic_effects.clone() })
    }

    pub fn capture_template(&self, template: &AreaTemplate) -> (EeAreaEffectTemplateFields, [i32; 2], usize) {
        let links = template.links;
        let indices = [links.mGraphicEffect, links.mGraphicEffect18]
            .map(|effect| effect.map_or(-1, |e| self.graphic_effects.index_of(e.raw()) as i32));
        (template.fields, indices, crate::ids::AreaMediaHandle::opt_raw(links.mMedia))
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
        exclude: Option<AreaOwnerHandle>,
    ) -> AreaSearch {
        let excluded = exclude
            .and_then(|owner| rec::unit_in(world, owner.raw() as u64))
            .map_or(&[][..], |u| u.complex.mAreaEffects.items.as_slice());
        let mut matches = Vec::new();
        for &effect in world.active_area_effects.items() {
            if excluded.contains(&effect) {
                continue;
            }
            let AreaSnapshot { fields: e, template: t, .. } = self.snapshot(effect.raw());
            let mut host = Relations(world);
            let affects = match search {
                Search::Effect(id) => t.mKind == id && ae::affects_player(&mut host, &t, e.mPlayer, player as i32),
                Search::Immunity(id) => {
                    ae::is_immunity(&e)
                        && t.mKind == id
                        && ae::affects_player_reversed(&mut host, &t, e.mPlayer, player as i32)
                }
            };
            if !affects
                || e.mUnit
                    .and_then(|owner| rec::unit_in(world, owner.raw() as u64))
                    .is_some_and(|u| u.complex.mIsDisabled && matches!(u.complex.mDisabledReason, 0x1a | 0x1c))
            {
                continue;
            }
            matches.push(Candidate {
                handle: effect,
                template: t,
                location: e.mLocation,
                scale: owner_scale(world, e.mUnit).unwrap_or(1.),
            });
            if t.mRadius <= 0. {
                break;
            }
        }
        AreaSearch(matches)
    }

    pub(crate) fn spawn_cloak_in(
        &self,
        world: &crate::World,
        unit: u64,
        player: u32,
        at: ee_base::math::types::Ge2DPoint,
    ) -> SpawnCloak {
        let areas = self.search_in(world, Search::Effect(ae::EE_AREA_EFFECT_CLOAKING), player, None);
        let checks = areas
            .0
            .into_iter()
            .map(|area| {
                let check = self.coverage_in(world, area.handle.raw(), unit, None);
                (area, check)
            })
            .collect();
        SpawnCloak { at, checks }
    }

    #[cfg(not(test))]
    pub fn recount_in(world: &mut crate::World, effect: AreaEffectHandle) {
        let AreaSnapshot { fields: mut e, template: t, .. } = world.area_effects.snapshot(effect.raw());
        let (at, player) = (e.mLocation, e.mPlayer);
        ae::recount(&mut ModifierOwner { world, owner: e.mUnit }, &mut e, &t, at, |area| {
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
        world.area_effects.effects.update(effect.raw(), |r| r.fields = e);
    }
}
impl AreaRecords {
    pub(crate) fn template_media(
        &self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        links: ae::EeAreaEffectTemplateLinks,
        load: bool,
        sim_world: &mut crate::World,
    ) {
        media(links, load, |asset| asset.apply(owner, self, sim_world));
    }
}
impl AreaEffects {
    fn prepare(
        template: Option<AreaTemplate>,
        bonus: impl FnOnce() -> i32,
        emit: impl FnMut(AreaMedia),
    ) -> Option<AreaEffectHead> {
        let t = template?;
        let (fields, links) = (t.fields, t.links);
        if !ae::known_kind(fields.mKind) {
            return None;
        }
        let bonus = if fields.mKind == ae::EE_AREA_EFFECT_MORALE_FROM_BUILDINGS { bonus() } else { 0 };
        let head = AreaEffectHead {
            count: ae::EeAreaEffectCount { mReferenceCount: 1 },
            fields: ae::init(fields.mKind, fields.mMaxLevel, bonus),
            template: Some(t.into()),
        };
        media(links, true, emit);
        Some(head)
    }

    fn construct(
        &mut self,
        template: Option<AreaTemplate>,
        bonus: impl FnOnce() -> i32,
        emit: impl FnMut(AreaMedia),
    ) -> Option<AreaEffectHandle> {
        let head = Self::prepare(template, bonus, emit)?;
        AreaEffectHandle::from_raw(self.effects.insert(head))
    }
}
impl AreaRecords {
    /// Attach to a private native-load candidate. No media is loaded
    /// during staging. As in live construction a disabled slot or an
    /// unknown effect kind simply contributes no generated reference.
    pub(crate) fn stage_generated(
        world: &mut crate::World,
        unit: u64,
        variant: AreaVariant,
    ) -> Result<(), &'static str> {
        if world.area_templates.is_empty() {
            return Err("missing native area templates");
        }
        if variant.morale.is_none()
            && variant.template.as_ref().is_some_and(|t| t.fields.mKind == ae::EE_AREA_EFFECT_MORALE_FROM_BUILDINGS)
        {
            return Err("missing native morale variant");
        }
        let key = world.units().id_of_handle(unit).ok_or("missing native effect owner")?;
        let Some(effect) =
            world.area_effects.construct(variant.template, || variant.morale.expect("checked morale variant"), |_| {})
        else {
            return Ok(());
        };
        Self::attach_generated(crate::units::step::UnitStep::retained(world, key), effect)
            .ok_or("cannot attach native generated effect")?;
        Ok(())
    }

    /// Load media before resolving the live owner. Transfer the constructor's
    /// single reference to the generated list and return its non-owning handle.
    pub fn install_generated(
        &self,
        session: &dyn crate::world::game_hooks::GameWorld,
        unit: u64,
        variant: AreaVariant,
        sim_world: &mut crate::World,
    ) -> Option<AreaEffectHandle> {
        self.install_at(session, unit.into(), variant, sim_world).map(|(_, effect)| effect)
    }

    /// Resolve a retained caster after media delivery. Read its position in
    /// the same edit as the attachment so a replacement cannot inherit it.
    pub(super) fn install_at(
        &self,
        session: &dyn crate::world::game_hooks::GameWorld,
        unit: crate::units::step::StepUnit,
        mut variant: AreaVariant,
        sim_world: &mut crate::World,
    ) -> Option<(ee_base::math::types::Ge3DPoint, AreaEffectHandle)> {
        let head = AreaEffects::prepare(
            variant.template.take(),
            || variant.morale_bonus(),
            |asset| asset.apply(session, self, sim_world),
        )?;
        self.transfer_generated(session, &[], &[], Some((unit, head)), sim_world)
    }

    fn install_in(
        world: &mut crate::World,
        unit: crate::units::step::StepUnit,
        head: AreaEffectHead,
    ) -> Result<(ee_base::math::types::Ge3DPoint, AreaEffectHandle), AreaEffectHandle> {
        let step = crate::units::step::UnitStep::resolve(world, unit);
        let effect = AreaEffectHandle::from_raw(step.world.area_effects.effects.insert(head)).expect("allocated area");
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
        let owner = AreaOwnerHandle::from_raw(step.handle as usize)?;
        step.retain()?;
        let player = crate::world::UnitView::from_world_handle(step.world, step.handle)
            .and_then(|v| v.player_in(step.world).map(|p| p.id() as i32))
            .unwrap_or(0);
        step.world.area_effects.effects.update(effect.raw(), |r| {
            r.fields.mUnit = Some(owner);
            r.fields.mPlayer = player;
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
            Destructor(ae::EeAreaEffectTemplateLinks, Option<crate::units::FinalRelease>),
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
                pending = Some(world.area_effects.effects.begin_release(effect.raw())?);
                cursor.dying = Some(effect);
            }
            // A callback queued by the caller can observe the dying record
            // after its template is released but before it loses its owner.
            let (links, unit) = if let Some(pair) = pending.take() {
                pair
            } else {
                let pair = cursor.advance(&mut world.area_effects.effects)?;
                if world.has_outputs() {
                    pending = Some(pair);
                    return Some(Pause::Outputs);
                }
                pair
            };
            let last = unit.and_then(|u| crate::units::FinalRelease::take(world, u.raw() as u64));
            if last.is_some() || links != Default::default() || world.has_outputs() {
                return Some(Pause::Destructor(links, last));
            }
        })(sim_world)
        {
            owner.flush_outputs_in(sim_world);
            let (links, last) = match pause {
                Pause::Installed(result) => return Some(result),
                Pause::Outputs => continue,
                Pause::Destructor(links, last) => (links, last),
            };
            if let Some(last) = last {
                #[cfg(not(test))]
                last.finish(owner, sim_world);
                #[cfg(test)]
                panic!("fixture must retain its own unit holder: {last:?}");
            }
            media(links, false, |asset| asset.apply(owner, self, sim_world));
        }
        None
    }
}
impl AreaEffects {
    pub(super) fn release_if_shared(&mut self, effect: AreaEffectHandle) -> bool {
        self.effects.transfer(&[], &[effect]).is_empty()
    }
    pub fn fields(&self, effect: usize) -> EeAreaEffectFields {
        self.effects.read(effect, |e| e.fields)
    }
    fn with_template<R>(
        &self,
        effect: usize,
        read: impl FnOnce(&EeAreaEffectFields, &AreaEffectTemplateHead) -> R,
    ) -> R {
        self.effects.read(effect, |r| r.template.as_ref().expect("live area template").read(|t| read(&r.fields, t)))
    }
    pub(super) fn healing_level(&self, effect: AreaEffectHandle) -> Option<i32> {
        self.effects.read(effect.raw(), |record| {
            (record.fields.mKind == ae::EE_AREA_EFFECT_HEALING)
                .then(|| record.template.as_ref().expect("live healing template").read(|t| t.fields.mLevel))
        })
    }

    pub fn snapshot(&self, effect: usize) -> AreaSnapshot {
        self.with_template(effect, |fields, t| AreaSnapshot {
            fields: *fields,
            template: t.fields,
            graphic: t.links.mGraphicEffect,
        })
    }
    pub fn template_fields(&self, effect: usize) -> EeAreaEffectTemplateFields {
        self.with_template(effect, |_, t| t.fields)
    }

    /// Copy coverage inputs while the caller has the arena. A missing source
    /// uses the effect owner's live position during production. Run the
    /// returned check only after releasing the borrow (continent queries).
    pub fn coverage_in(
        &self,
        w: &crate::World,
        effect: usize,
        unit: u64,
        source: Option<(i32, ee_base::math::types::Ge2DPoint)>,
    ) -> Option<CoverageCheck> {
        use crate::world::UnitView;
        let AreaSnapshot { fields: e, template: t, .. } = self.snapshot(effect);

        let (player, point) = match source {
            Some(source) => source,
            None => {
                let owner = UnitView::from_world_handle(w, e.mUnit?.raw() as u64)?;
                let [x, y, _] = owner.location_in(w);
                (owner.player_in(w)?.id() as i32, ee_base::math::types::Ge2DPoint { x, y })
            }
        };
        let u = UnitView::from_world_handle(w, unit)?;
        let class = u.class_in(w);
        let kind = class.map_or(0, |c| c.unit_type());
        let built = u.is_complex() && u.is_built();
        let repairable = e.mKind == ae::EE_AREA_EFFECT_HEALING && built && {
            let hp = u.hit_points() as i32;
            hp > 0 && hp < u.stats().map_or(0, |s| s.max_hit_points() as i32)
        };
        let planet = match kind {
            // Only a space dock or turret can use its carrier's planet.
            k if [ee_data::known::unit::B_SPACE_DOCK, ee_data::known::unit::B_SPACE_TURRET].contains(&(k as i32)) => {
                u.complex_unit_in(w).map(|c| c.complex_fields().mPlanetID as i32)
            }
            _ => None,
        };
        let tech_kind4 = e.mKind == ae::EE_AREA_EFFECT_CLOAKING
            && super::area_manager::player_at(w, player as usize)
                .and_then(|p| p.tech_tree_id())
                .and_then(|tree| w.tech().tree_get(tree, class.map_or(0, |c| c.technology() as i32)))
                .and_then(|id| w.tech().node_data(id))
                .is_some_and(|data| data.fields.mKind == 4);
        let other = u.player_in(w).map_or(0, |p| p.id() as i32);
        Some(CoverageCheck {
            target: Coverage {
                relation: relation_in(w, player, other),
                scale: owner_scale(w, e.mUnit),
                in_set: crate::app::unit_sets::contains_in(w, t.mUnitSet as u32 as usize, kind as u32),
                built,
                repairable,
                position: if t.mRadius > 0.0 && u.is_complex() { u.location_in(w) } else { [0.; 3] },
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
    pub fn affecting_template(&self, effect: AreaEffectHandle) -> (i32, Option<AreaGraphicHandle>) {
        self.with_template(effect.raw(), |_, t| (t.fields.mKind, t.links.mGraphicEffect))
    }

    /// Same defaults as OwnerScale. A missing owner uses the template radius,
    /// but an owner without stats has scale zero.
    pub(crate) fn radius_in(&self, world: &crate::World, effect: AreaEffectHandle) -> f32 {
        let snapshot = self.snapshot(effect.raw());
        let scale = owner_scale(world, snapshot.fields.mUnit).unwrap_or(1.);
        snapshot.template.mRadius * scale
    }

    /// Resolve groups using the template kind and strength using the instance
    /// kind. Ties keep the first occurrence. A stronger replacement goes last.
    fn winners_in(&self, world: &crate::World, items: &[AreaEffectHandle]) -> ae::EeAreaEffectList {
        let mut kept: Vec<AreaEffectHandle> = Vec::new();
        let mut kinds = Vec::new();
        for &effect in items {
            let snapshot = self.snapshot(effect.raw());
            let kind = snapshot.template.mKind;
            if let Some(i) = kinds.iter().position(|&k| ae::same_group(kind, k)) {
                if snapshot.strength_in(world) <= self.snapshot(kept[i].raw()).strength_in(world) {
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

    /// Compare the list and its owners in one read. No media callback runs during selection.
    pub fn strongest_in(&self, world: &crate::World, unit: u64) -> (ae::EeAreaEffectList, Vec<AreaEffectHandle>) {
        let unit = rec::unit_in(world, unit).expect("live unit");
        let items = &unit.complex.mAffectingAreaEffects.items;
        (self.winners_in(world, items), items.clone())
    }

    pub(crate) fn level_in(&self, world: &crate::World, effect: AreaEffectHandle) -> i32 {
        let AreaSnapshot { fields: e, template, .. } = self.snapshot(effect.raw());
        ae::level(&mut ModifierOwner { world, owner: e.mUnit }, &e, &template)
    }
    pub fn max_level(&self, effect: usize) -> i32 {
        self.effects.read(effect, |e| e.template.as_ref().map_or(0, |t| t.read(|t| t.fields.mMaxLevel)))
    }
    #[cfg(test)]
    pub(crate) fn fixture_healing(&mut self, level: i32) -> AreaEffectHandle {
        let template = AreaRecords::default().template_from_parts(
            EeAreaEffectTemplateFields { mKind: ae::EE_AREA_EFFECT_HEALING, mLevel: level, ..Default::default() },
            Default::default(),
        );
        self.construct(Some(template), || unreachable!(), |_| unreachable!()).unwrap()
    }

    #[cfg(test)]
    pub(crate) fn replace_graphic(&mut self, effect: AreaEffectHandle, graphic: Option<AreaGraphicHandle>) {
        let (fields, mut links) = self.with_template(effect.raw(), |_, t| (t.fields, t.links));
        links.mGraphicEffect = graphic;
        let template = AreaRecords::default().template_from_parts(fields, links);
        self.effects.update(effect.raw(), |e| e.template = Some(template.into()));
    }

    pub fn mark_dirty(&mut self, effect: usize) {
        self.effects.update(effect, |e| ae::mark_dirty(&mut e.fields));
    }
    pub(crate) fn checksum_in(world: &crate::World, effect: AreaEffectHandle) -> i32 {
        let fields = world.area_effects.fields(effect.raw());
        let owner = fields.mUnit.and_then(|unit| rec::unit_in(world, unit.raw() as u64));
        ae::checksum(&fields, fields.mLocation, owner.map_or(0, |u| u.rts.mUnitID as i32))
    }
    pub(crate) fn dump_in(&self, world: &crate::World, effect: AreaEffectHandle) -> String {
        let fields = self.fields(effect.raw());
        let id = fields.mUnit.map(|u| rec::unit_in(world, u.raw() as u64).map_or(0, |record| record.rts.mUnitID));
        dump_text(&fields, id)
    }
}

/// The handles are meaningful only in their original area table. Copy them
/// in list order so media callbacks can re-enter the unit arena.
#[derive(Default)]
pub struct AreaLinks {
    pub records: std::sync::Arc<AreaRecords>,
    pub items: Vec<AreaEffectHandle>,
}

impl AreaLinks {
    /// Leave the complete old list visible through the last destructor,
    /// but copy only the suffix starting with the first final reference.
    fn pending(world: &mut crate::World, unit: u64, kind: UnitEffectList, keep: &[AreaEffectHandle]) -> Option<Self> {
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

    pub(crate) fn clear_unit(world: &mut crate::World, unit: u64, kind: UnitEffectList) -> Option<Self> {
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

    pub(crate) fn select(world: &mut crate::World, unit: u64) -> Option<(Self, ae::EeAreaEffectList)> {
        let record = rec::unit_in(world, unit).expect("live effect owner");
        let items = record.complex.mAffectingAreaEffects.items();
        if items.is_empty() {
            return None;
        }
        let kept = world.area_effects.winners_in(world, items);
        if let Some(pending) = Self::pending(world, unit, UnitEffectList::Affecting, kept.items()) {
            return Some((pending, kept));
        }
        rec::unit_mut_in(world, unit).unwrap().complex.mAffectingAreaEffects = kept;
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
        f64::from(effect.mLocation.x),
        f64::from(effect.mLocation.y),
        owner.unwrap_or(u32::MAX),
        effect.mPlayer
    )
}

#[test]
fn effect_dump_preserves_fractional_coordinates_and_missing_owner() {
    use ee_base::math::types::Ge2DPoint;
    let fields = EeAreaEffectFields { mLocation: Ge2DPoint { x: -12.5, y: 0.25 }, mPlayer: 7, ..Default::default() };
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
    fn template_rows_keep_empty_slots_and_retain_each_graphic_until_release() {
        use crate::world::graphic_effects::EffectRow;
        let records = AreaRecords::default();
        let graphic = || Some(EffectRow { fields: Default::default(), object: 0, linked: [0; 3] });
        records.graphic_effects.replace(vec![None, graphic(), graphic()]);
        let effects = [1, 2].map(|index| records.graphic_effects.get(index));
        let media = AreaMediaHandle::from_raw(70);
        let mut data = ae::EeAreaEffectData {
            mKind: ae::EE_AREA_EFFECT_HEALING,
            mRadius: 3.,
            mGraphicEffect: 2,
            mGraphicEffect18: 1,
            mMedia: 7,
            ..Default::default()
        };
        let mut slots = Vec::new();
        for id in [0, -1] {
            data.mID = id;
            assert_eq!(data.media_index(), None);
            slots.push(records.make_template(&data, media));
        }
        data.mID = 4;
        assert_eq!(data.media_index(), Some(7));
        slots.push(records.make_template(&data, media));
        data.mMedia = 0;
        data.mGraphicEffect = -1;
        data.mGraphicEffect18 = 5;
        slots.push(records.make_template(&data, media));
        assert!(slots[..2].iter().all(Option::is_none));
        let template = slots[2].take().unwrap();
        let (fields, graphics, sound) = records.capture_template(&template);
        assert_eq!((fields.mID, fields.mKind, fields.mRadius), (4, ae::EE_AREA_EFFECT_HEALING, 3.));
        assert_eq!(template.fields.mRadius, 3.);
        assert_eq!((graphics, sound), ([2, 1], 70));
        let empty = slots[3].take().unwrap();
        assert_eq!(empty.links, EeAreaEffectTemplateLinks::default());
        drop(empty);
        records.graphic_effects.replace(Vec::new());
        let live = || effects.map(|effect| records.graphic_effects.read(effect, |_| ()).is_some());
        assert_eq!(live(), [true, true]);
        drop(template);
        assert_eq!(live(), [false, false]);
    }

    #[test]
    fn area_lookup_records_only_the_first_in_range_effect_in_its_world() {
        use crate::app::capture::{record_bytes, tests::recorded_on};
        use crate::astar::cm_capture::CNTQ;
        use ee_base::math::types::Ge2DPoint;

        let mut world = crate::World::new();
        crate::astar::world_view::install_manager(&mut world);
        let handle = AreaEffectHandle::from_raw(1).unwrap();
        let candidate = |x| Candidate {
            handle,
            template: EeAreaEffectTemplateFields { mShape: 1, mRadius: 2., mUnitSet: 0, ..Default::default() },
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
        map.rts.mSize = 2;
        map.reserve_tiles(2);
        map.reset_grid(4);
        let mut terrain = EeAStarCmRecord::new();
        terrain.width = 2;
        terrain.height = 2;
        terrain.sub_sector_ids = Some(vec![1, 2, 0, 0].into());
        let tables = &mut terrain.tables_mut().tables;
        tables[Table::PathAreas as usize] = vec![0];
        tables[Table::PathSubSectors as usize] = vec![0];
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
            tables[Table::PathAreas as usize].push(area);
            tables[Table::PathSubSectors as usize].push(sub);
        }
        world.install_map(map);
        crate::astar::pm::install_standalone(&mut world, terrain);
        let template = EeAreaEffectTemplateFields { mShape: 1, mRadius: 2., mUnitSet: 5, ..Default::default() };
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
                mKind: ae::EE_AREA_EFFECT_CONVERSION_IMMUNITY,
                mMode: 4,
                mShape: 1,
                mUnitSet: 4,
                mRadius: 2.,
                ..Default::default()
            },
            Default::default(),
        ));
        let effect = world.area_effects.construct(template, || 0, |_| panic!("no template media")).unwrap();
        let (id, unit) = {
            let mut u = Box::new(crate::world::Unit::new(true));
            u.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            u.complex.mIsBuilt = false;
            u.physical_model.location.m[0][3] = 5.;
            u.physical_model.location.m[1][3] = 6.;
            world.units_mut().insert(u, false)
        };
        let covers = |w: &crate::World, x| {
            w.area_effects
                .coverage_in(w, effect.raw(), unit, Some((0, Ge2DPoint { x, y: 6. })))
                .is_some_and(|check| check.covers_in(w))
        };
        ReplaceSets(&[]).apply_in(&mut world);
        assert!(!covers(&world, 5.));
        let mut rows = vec![DbUnitSet::default(); 5];
        rows[4].mID = 4;
        ReplaceSets(&rows).apply_in(&mut world);
        assert!(!covers(&world, 5.));
        world.units_mut().get_mut(id).unwrap().complex.mIsBuilt = true;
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
        let immunity = ae::EE_AREA_EFFECT_CONVERSION_IMMUNITY;
        let t = Some(records.template_from_parts(
            EeAreaEffectTemplateFields { mKind: immunity, mMode: 1, ..Default::default() },
            Default::default(),
        ));
        let a = world.area_effects.construct(t.clone(), || 0, |_| panic!("no template media")).unwrap();
        let b = world.area_effects.construct(t, || 0, |_| panic!("no template media")).unwrap();
        world.active_area_effects.items = vec![a, b];
        let (id, unit) = {
            let mut owner = Box::new(crate::world::Unit::new(true));
            owner.complex.mAreaEffects.items.push(a);
            world.units_mut().insert(owner, false)
        };
        let owner = AreaOwnerHandle::from_raw(unit as usize);
        world.area_effects.effects.update(a.raw(), |r| r.fields.mUnit = owner);
        let at = Ge2DPoint { x: 3., y: 4. };
        let player = world.area_effects.fields(a.raw()).mPlayer as u32;
        let other = player.wrapping_add(1);
        let find = |w: &crate::World, search, at, player, exclude| {
            w.area_effects.search_in(w, search, player, exclude).find_in(w, at)
        };
        assert_eq!(find(&world, Search::Effect(immunity), at, player, None), Some(a));
        assert_eq!(find(&world, Search::Immunity(immunity), at, player, None), None);
        assert_eq!(find(&world, Search::Immunity(immunity), at, other, owner), Some(b));
        {
            let cx = &mut world.units_mut().get_mut(id).unwrap().complex;
            cx.mIsDisabled = true;
            cx.mDisabledReason = 0x1a;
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
            EeAreaEffectTemplateFields { mKind: ae::EE_AREA_EFFECT_CLOAKING, mMode: 4, ..Default::default() },
            Default::default(),
        ));
        let mut create =
            || world.area_effects.construct(template.clone(), || 0, |_| panic!("no template media")).unwrap();
        let first = create();
        let second = create();
        world.active_area_effects.items = vec![first, second];
        let point = Ge2DPoint { x: 1., y: 2. };
        let check = world.area_effects.spawn_cloak_in(&world, unit, 0, point);
        assert_eq!(check.checks.len(), 1);
        assert_eq!(check.checks[0].0.handle, first);
        assert!(!check.covered_in(&world));
        world.area_effects.effects.update(first.raw(), |r| r.fields.mUnit = AreaOwnerHandle::from_raw(unit as usize));
        world.units_mut().remove(id);
        assert!(!world.area_effects.spawn_cloak_in(&world, unit, 0, point).covered_in(&world));
    }

    #[test]
    fn silent_areas_release_together_after_any_queued_observer_sees_the_first_owner() {
        use crate::world::{
            effects::EffectHandle,
            game_hooks::{Access, OutputBatch, OutputSink, WorldStore},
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
                Access::Connected { store: &self.store, sink: self }
            }
        }
        impl OutputSink for Probe {
            fn deliver(&self, batch: OutputBatch<'_>) {
                self.store.update(|world| self.deliver_in(batch, world));
            }
            fn deliver_in(&self, batch: OutputBatch<'_>, sim_world: &mut crate::World) {
                assert_eq!(batch.into_records().len(), 1);
                self.callbacks.fetch_add(1, Ordering::SeqCst);
                {
                    let w = &mut *sim_world;
                    {
                        assert_eq!(w.units().holders(self.key), Some(3));
                        w.area_effects.effects.read(self.first.raw(), |effect| {
                            assert_eq!(effect.count.mReferenceCount, 0);
                            assert!(effect.fields.mUnit.is_some());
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
                    EeAreaEffectTemplateFields { mKind: ae::EE_AREA_EFFECT_HEALING, ..Default::default() },
                    Default::default(),
                );
                let effect = world.area_effects.construct(Some(template), || 0, |_| panic!()).unwrap();
                world
                    .area_effects
                    .effects
                    .update(effect.raw(), |r| r.fields.mUnit = AreaOwnerHandle::from_raw(unit as usize));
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
    fn template_lifetime_spans_the_last_effect_and_unloads_after_owner_release() {
        use std::cell::RefCell;
        let mut world = crate::World::new();
        let records = world.shared.areas.clone();
        let make = |kind, links| {
            records.template_from_parts(
                EeAreaEffectTemplateFields { mKind: kind, mMaxLevel: 4, ..Default::default() },
                links,
            )
        };
        world.area_templates = vec![Some(make(99, Default::default())), None];
        for i in 0..3 {
            let template = world.area_template(i).cloned();
            assert!(world.area_effects.construct(template, || panic!(), |_| panic!("no media")).is_none());
        }
        let healing = world
            .area_effects
            .construct(Some(make(ae::EE_AREA_EFFECT_HEALING, Default::default())), || panic!("no bonus"), |_| panic!())
            .unwrap();
        let mut cursor = Releases { keep: &[], items: &[healing], dying: None };
        let (links, unit) = cursor.advance(&mut world.area_effects.effects).unwrap();
        assert!(unit.is_none());
        media(links, false, |_| panic!());
        assert!(cursor.advance(&mut world.area_effects.effects).is_none());
        records.graphic_effects.replace(vec![
            None,
            Some(crate::world::graphic_effects::EffectRow { fields: Default::default(), object: 0, linked: [0; 3] }),
        ]);
        let g = AreaGraphicHandle::from_raw(records.graphic_effects.get(1)).unwrap();
        let sound = AreaMediaHandle::from_raw(8).unwrap();
        let links = EeAreaEffectTemplateLinks { mGraphicEffect: None, mGraphicEffect18: Some(g), mMedia: Some(sound) };
        world.area_templates[0] = Some(make(ae::EE_AREA_EFFECT_MORALE_FROM_BUILDINGS, links));
        let template = world.area_template(0).unwrap();
        let weak = std::sync::Arc::downgrade(template);
        let (_, indices, media_id) = records.capture_template(template);
        assert_eq!((indices, media_id), ([-1, 1], 8));
        records.graphic_effects.replace(Vec::new());
        let events = RefCell::new(Vec::new());
        let record = |op| events.borrow_mut().push(Some(op));
        let head = AreaEffects::prepare(
            world.area_template(0).cloned(),
            || 2,
            |request| {
                world.release_area_templates();
                record(request);
            },
        )
        .unwrap();
        let effect = AreaEffectHandle::from_raw(world.area_effects.effects.insert(head)).unwrap();
        assert_eq!(weak.strong_count(), 1);
        assert!(records.graphic_effects.read(g.raw(), |_| ()).is_some());
        assert!(world.area_templates.is_empty());
        assert_eq!(world.area_effects.fields(effect.raw()).mMax, 6);
        let before_attachment = world.area_effects.snapshot(effect.raw());
        let owner = AreaOwnerHandle::from_raw(1).unwrap();
        world.area_effects.effects.update(effect.raw(), |r| r.fields.mUnit = Some(owner));
        let mut cursor = Releases { keep: &[], items: &[effect], dying: None };
        let (links, unit) = cursor.advance(&mut world.area_effects.effects).unwrap();
        assert_eq!(unit, Some(owner));
        assert_eq!(world.area_effects.fields(effect.raw()).mUnit, Some(owner));
        assert!(weak.upgrade().is_none());
        assert!(records.graphic_effects.read(g.raw(), |_| ()).is_none());
        events.borrow_mut().push(None);
        media(links, false, record);
        assert!(cursor.advance(&mut world.area_effects.effects).is_none());
        assert_eq!(before_attachment.fields.mUnit, None);
        assert_eq!(before_attachment.template.mMaxLevel, 4);
        assert_eq!(before_attachment.template.mKind, ae::EE_AREA_EFFECT_MORALE_FROM_BUILDINGS);
        assert_eq!(
            events.into_inner(),
            [
                Some(AreaMedia::Effect(g, true)),
                Some(AreaMedia::Object(sound, true)),
                None,
                Some(AreaMedia::Effect(g, false)),
                Some(AreaMedia::Object(sound, false))
            ]
        );
    }

    #[test]
    fn generated_effect_binds_the_current_owner_and_transfers_one_reference() {
        let mut world = crate::World::new();
        let player = crate::ids::PlayerId::new(2).unwrap();
        let mut owner = Box::new(crate::world::Player::new());
        owner.rts.mPlayerID = 5;
        world.set_player(player, owner);
        let effect = AreaEffectHandle::from_raw(world.area_effects.effects.insert(AreaEffectHead {
            template: None,
            count: EeAreaEffectCount { mReferenceCount: 1 },
            fields: Default::default(),
        }))
        .unwrap();
        let (key, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        let count = world.units().holders(key).unwrap();
        world.units_mut().get_mut(key).unwrap().rts.mPlayer = Some(player);
        assert_eq!(
            AreaRecords::attach_generated(crate::units::step::UnitStep::retained(&mut world, key), effect),
            Some(effect)
        );
        assert_eq!(world.area_effects.fields(effect.raw()).mUnit, AreaOwnerHandle::from_raw(unit as usize));
        assert_eq!(world.area_effects.fields(effect.raw()).mPlayer, 5);
        assert_eq!(world.units().holders(key), Some(count + 1));
        assert_eq!(world.units().get(key).unwrap().complex.mAreaEffects.items, [effect]);
        assert_eq!(world.area_effects.effects.read(effect.raw(), |r| r.count.mReferenceCount), 1);
        let missing = AreaEffectHandle::from_raw(world.area_effects.effects.insert(AreaEffectHead {
            template: None,
            count: EeAreaEffectCount { mReferenceCount: 1 },
            fields: Default::default(),
        }))
        .unwrap();
        world.units_mut().remove(key);
        assert!(
            AreaRecords::attach_generated(crate::units::step::UnitStep::retained(&mut world, key), missing).is_none()
        );
        assert!(world.area_effects.fields(missing.raw()).mUnit.is_none());
    }

    #[test]
    fn generated_effects_use_owner_id_and_mark_only_building_morale_dirty() {
        use crate::units::uc_body::UnitEdit;
        let session: &dyn GameWorld = &TestOwner(Mutex::new(WorldAccess::new(crate::World::new())));
        let (id, unit) = session.update(|w| {
            let mut u = Box::new(crate::world::Unit::new(true));
            u.rts.mUnitID = 0x123;
            w.units_mut().insert(u, false)
        });
        let make = |kind| {
            session.update(|w| {
                let template = w.shared.areas.template_from_parts(
                    EeAreaEffectTemplateFields { mKind: kind, ..Default::default() },
                    Default::default(),
                );
                w.units_mut().add_holder(id).unwrap();
                let effect = w.area_effects.effects.insert(AreaEffectHead {
                    template: Some(template.into()),
                    count: EeAreaEffectCount { mReferenceCount: 1 },
                    fields: EeAreaEffectFields {
                        mKind: kind,
                        mUnit: crate::ids::AreaOwnerHandle::from_raw(unit as usize),
                        mPlayer: 5,
                        ..Default::default()
                    },
                });
                let handle = AreaEffectHandle::from_raw(effect).unwrap();
                UnitEdit::AddGeneratedEffect(handle).apply_in(w, unit).unwrap();
                handle
            })
        };
        let morale = make(ae::EE_AREA_EFFECT_MORALE_FROM_BUILDINGS);
        let healing = make(ae::EE_AREA_EFFECT_HEALING);
        session.update(|world| {
            let mut owner = Box::new(crate::world::Player::new());
            owner.objects.mFirstUnit = crate::units::player_objects::UnitPtrHandle::from_raw(unit as usize);
            world.units_mut().get_mut(id).unwrap().unit.mComplexUnit = Some(id);
            let player = world.register_unplaced_player(owner);
            crate::units::uu_body::mark_generated(world, player);
            world.take_player_by_addr(player as usize).unwrap();
        });
        session.inspect(|w| assert_eq!(w.units().get(id).unwrap().complex.mAreaEffects.items, [morale, healing]));
        session.inspect(|w| {
            assert!(w.area_effects.fields(morale.raw()).mDirty);
            assert!(!w.area_effects.fields(healing.raw()).mDirty);
            assert_eq!(AreaEffects::checksum_in(w, morale), 0x123 + 5);
            assert!(w.area_effects.dump_in(w, healing).contains("#00000123"));
        });
        let links = session.update(|w| AreaLinks::clear_unit(w, unit, UnitEffectList::Generated)).unwrap();
        session.update(|sim_world| links.release(session, sim_world));
        session.update(|w| {
            assert!(w.area_effects.effects.objects.is_empty());
            UnitEdit::ClearReleasedEffects(UnitEffectList::Generated).apply_in(w, unit).unwrap();
            assert!(w.units().get(id).unwrap().complex.mAreaEffects.items.is_empty());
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
        world.area_effects.effects.retain(trailing.raw());
        // The winner is itself a final reference before selection. The
        // extra trailing holder must survive the loser's release callback.
        let original = vec![winner, loser, trailing];
        world.units_mut().get_mut(key).unwrap().complex.mAffectingAreaEffects.items = original.clone();
        let (links, kept) = AreaLinks::select(&mut world, unit).unwrap();
        assert_eq!(kept.items, [winner]);
        assert_eq!(links.items, [loser, trailing]);
        let count = |w: &crate::World, effect: AreaEffectHandle| {
            w.area_effects.effects.read(effect.raw(), |e| e.count.mReferenceCount)
        };
        let counts = |w: &crate::World| [winner, loser, trailing].map(|effect| count(w, effect));
        assert_eq!(counts(&world), [1, 1, 2]);
        world.area_effects.effects.update(loser.raw(), |e| e.fields.mUnit = AreaOwnerHandle::from_u64(unit));
        let mut releases = Releases { items: &links.items, keep: &[], dying: None };
        let (_, owner) = releases.advance(&mut world.area_effects.effects).unwrap();
        assert_eq!(owner.unwrap().raw_u64(), unit);
        assert_eq!(world.units().get(key).unwrap().complex.mAffectingAreaEffects.items, original);
        assert_eq!(counts(&world), [1, 0, 2]);
        world.area_effects.effects.retain(trailing.raw());
        assert!(releases.advance(&mut world.area_effects.effects).is_none());
        assert_eq!(count(&world, trailing), 2);
        world.units_mut().get_mut(key).unwrap().complex.mAffectingAreaEffects = kept;
        assert!(AreaLinks::select(&mut world, unit).is_none());
        assert_eq!(count(&world, winner), 1);
    }

    #[test]
    fn shared_duplicate_lists_clear_without_a_callback_but_queued_output_delays_release() {
        let mut world = crate::World::new();
        let (key, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);

        let effect = world.area_effects.fixture_healing(6);
        for _ in 0..2 {
            world.area_effects.effects.retain(effect.raw());
        }
        world.units_mut().get_mut(key).unwrap().complex.mAffectingAreaEffects.items = vec![effect, effect];
        world.destroy_effect(crate::world::effects::EffectHandle(7));
        let pending = AreaLinks::clear_unit(&mut world, unit, UnitEffectList::Affecting).unwrap();
        assert_eq!(pending.items, [effect, effect]);
        assert_eq!(world.area_effects.effects.read(effect.raw(), |e| e.count.mReferenceCount), 3);
        assert_eq!(world.take_outputs().unwrap().len(), 1);
        // Pending work has no automatic release. Recalculate after dropping
        // the plan, with no intervening callback.
        drop(pending);
        assert!(AreaLinks::clear_unit(&mut world, unit, UnitEffectList::Affecting).is_none());
        assert!(world.units().get(key).unwrap().complex.mAffectingAreaEffects.is_empty());
        assert_eq!(world.area_effects.effects.read(effect.raw(), |e| e.count.mReferenceCount), 1);
    }

    #[test]
    fn strongest_groups_preserve_ties_apply_unsigned_order_and_append_winners() {
        let mut world = crate::World::new();

        let make = |world: &mut crate::World, kind, level| {
            let t = world.shared.areas.template_from_parts(
                EeAreaEffectTemplateFields { mKind: kind, mLevel: level, ..Default::default() },
                Default::default(),
            );
            AreaEffectHandle::from_raw(world.area_effects.effects.insert(AreaEffectHead {
                template: Some(t.clone().into()),
                count: EeAreaEffectCount { mReferenceCount: 1 },
                fields: EeAreaEffectFields { mKind: kind, mMax: level, mCount: level, ..Default::default() },
            }))
            .unwrap()
        };
        let first = make(&mut world, ae::EE_AREA_EFFECT_MORALE_FROM_BUILDINGS, 3);
        let other = make(&mut world, ae::EE_AREA_EFFECT_HEALING, 9);
        for (level, replace) in [(2, false), (3, false), (5, true), (-1, true)] {
            let next = make(&mut world, ae::EE_AREA_EFFECT_MORALE, level);
            let got = world.area_effects.winners_in(&world, &[first, other, next]);
            assert_eq!(got.items, if replace { [other, next] } else { [first, other] });
        }
        let mut unit = crate::world::Unit::new(true);
        unit.complex.mAffectingAreaEffects.items = vec![first, other, make(&mut world, ae::EE_AREA_EFFECT_MORALE, 5)];
        let mut damage = ModifierPass::damage(100);
        assert!(damage.advance(&world, &unit).is_none());
        assert_eq!(damage.value, 50);
        let mut cloak = ModifierPass::cloak();
        assert!(!cloak.has_cloak(&world, &unit));
        assert!(cloak.advance(&world, &unit).is_none());
        assert_eq!(cloak.value, 0);

        // Pause to emit the graphic, then see the updated list.
        // The replacement modifies the original 100.
        world.area_effects.replace_graphic(first, AreaGraphicHandle::from_raw(7));
        let mut pass = ModifierPass::damage(100);
        let graphic = pass.advance(&world, &unit).unwrap();
        assert_eq!(pass.value, 70);
        use crate::world::effects::{EffectPlace, EffectRequest};
        use crate::world::game_hooks::{GameWorld, TestOwner};
        use crate::world::outputs::Output;
        let replacement = make(&mut world, ae::EE_AREA_EFFECT_MORALE, 2);
        let owner: &dyn GameWorld = &TestOwner(std::sync::Mutex::new(world));
        owner.update(|sim_world| graphic.show(owner, sim_world));
        let request = EffectRequest {
            graphic_effect: 7,
            place: EffectPlace::Unit { unit: unit.as_handle(), keeps_unit: false, tag_point: 0, goal_index: 0 },
        };
        assert_eq!(owner.update(crate::World::take_outputs).unwrap(), [Output::Effect { request, reserved: None }]);
        unit.complex.mAffectingAreaEffects.items[2] = replacement;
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
            EeAreaEffectTemplateFields { mKind: ae::EE_AREA_EFFECT_HEALING, mLevel: 2, ..Default::default() },
            Default::default(),
        );
        let mut world = crate::World::new();
        let effect = world.area_effects.construct(Some(template.clone()), || 0, |_| panic!()).unwrap();
        world.area_effects.effects.retain(effect.raw());
        world.area_effects.effects.update(effect.raw(), |e| {
            e.fields.mLocation.x = 12.5;
            e.fields.mUnit = AreaOwnerHandle::from_raw(1);
        });
        let mut first = Releases { items: &[effect], keep: &[], dying: None };
        assert!(first.advance(&mut world.area_effects.effects).is_none());
        assert_eq!(world.area_effects.effects.read(effect.raw(), |e| e.count.mReferenceCount), 1);
        let mut last = Releases { items: &[effect], keep: &[], dying: None };
        let (_, owner) = last.advance(&mut world.area_effects.effects).unwrap();
        assert_eq!(owner, AreaOwnerHandle::from_raw(1));
        assert_eq!(std::sync::Arc::strong_count(&template), 1);
        let nested = world.area_effects.fixture_healing(4);
        let mut inner = Releases { items: &[nested], keep: &[], dying: None };
        assert!(inner.advance(&mut world.area_effects.effects).is_some());
        assert!(inner.advance(&mut world.area_effects.effects).is_none());
        assert_eq!(world.area_effects.fields(effect.raw()).mLocation.x, 12.5);
        assert_eq!(world.area_effects.template_fields(effect.raw()).mLevel, 2);
        assert!(last.advance(&mut world.area_effects.effects).is_none());
        assert!(world.area_effects.effects.objects.is_empty());
    }

    #[test]
    fn morale_recount_uses_the_borrowed_owners_scale_and_caps_the_level() {
        use ee_base::math::types::Ge2DPoint;

        let mut world = crate::World::new();
        let mut stats = crate::world::UnitClassUpgrade::new(None);
        stats.fields.mAreaEffectScale = 1.5;
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.unit.mStats = crate::ids::StatsHandle::from_u64(world.register_upgrade(stats));
        let (_, handle) = world.units_mut().insert(unit, false);

        let template = EeAreaEffectTemplateFields { mRadius: 4., ..Default::default() };
        let mut source = ModifierOwner { world: &world, owner: None };
        assert_eq!(ae::radius(&mut source, &template), 4.);
        source.owner = AreaOwnerHandle::from_raw(handle as usize);
        assert_eq!(ae::radius(&mut source, &template), 6.);
        let mut effect = ae::init(ae::EE_AREA_EFFECT_MORALE_FROM_BUILDINGS, 8, 0);
        effect.mUnit = source.owner;
        let at = Ge2DPoint { x: 10., y: 10. };
        ae::recount(&mut source, &mut effect, &template, at, |area| {
            assert_eq!(area.rect, (4, 4, 15, 15));
            12
        });
        assert_eq!(ae::level(&mut source, &effect, &template), 8);
        assert!(!effect.mDirty);
    }

    #[test]
    fn two_world_owners_isolate_area_owner_queries_without_global_hooks() {
        let first = TestOwner(Mutex::new(WorldAccess::new(crate::World::new())));
        let second = TestOwner(Mutex::new(WorldAccess::new(crate::World::new())));
        let populate = |owner: &TestOwner, (unit_id, hp): (u32, i32), bonus: f32| {
            let areas = owner.0.lock().unwrap().areas();
            let t = areas.template_from_parts(
                EeAreaEffectTemplateFields {
                    mKind: ae::EE_AREA_EFFECT_MORALE_FROM_BUILDINGS,
                    mRadius: 10.0,
                    mLevel: 1,
                    ..Default::default()
                },
                Default::default(),
            );
            let (unit_handle, effect_a, effect_b) = (owner as &dyn GameWorld).update(|w| {
                let cid = crate::ids::ClassId::new(1);
                let mut cls = crate::world::UnitClass::new();
                cls.fields.mGarrisonBonus = bonus;
                w.unit_classes_mut().insert(cid, cls);

                let mut u = Box::new(crate::world::Unit::new(true));
                u.rts.mUnitID = unit_id;
                u.unit.mHitPoints = hp;
                u.unit.mUnitClass = Some(cid);
                let (uid, handle) = w.units_mut().insert(u, false);
                let owner_handle = AreaOwnerHandle::from_raw(handle as usize);

                let mut mk = |level| {
                    AreaEffectHandle::from_raw(w.area_effects.effects.insert(AreaEffectHead {
                        count: EeAreaEffectCount { mReferenceCount: 1 },
                        template: Some(t.clone().into()),
                        fields: EeAreaEffectFields {
                            mKind: ae::EE_AREA_EFFECT_MORALE_FROM_BUILDINGS,
                            mUnit: owner_handle,
                            mPlayer: 2,
                            mMax: level,
                            mCount: level,
                            ..Default::default()
                        },
                    }))
                    .unwrap()
                };
                let weak = mk(2);
                let strong = mk(6);
                w.units_mut().get_mut(uid).unwrap().complex.mAffectingAreaEffects.items = vec![weak, strong];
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
                w.area_effects.effects.update(effect.raw(), |e| e.fields.mKind = ae::EE_AREA_EFFECT_ECONOMY_FROM_UNITS);
                w.area_effects.snapshot(effect.raw()).strength_in(w)
            });
            assert_eq!(strength, expected);
        }
    }
}
