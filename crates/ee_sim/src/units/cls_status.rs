//! The status ticks of `EEUnitClass` (the unit classes cluster, round 1; EEUnitClass.cpp until this round):
//! `UpdateCamouflageTimer` (the camouflage timers' events applied, the cloak's fade) and `RegeneratePower`. Their
//! decisions were already ee_units step.rs' (`step_camouflage`, `cloak_fade`, `step_power`, called here as the C++
//! called them); the events' application, the reads and the USTM notes are now here too. The C++ members are
//! one-line calls of the entry points in cls_status_host.rs.
//!
//! The world is the [`StatusHost`]: the unit's records (read and stored in place), the local player's view of a
//! cloaked unit and the mini map, the chained setters (`SetCloakableChain`, `SetCloakedChain`, `SetOpacityChain`),
//! the physics' clock, the rules and the USTM notes (TEST ONLY: only while the capture runs).

// `c_long` casts are needed on LP64. The C++'s negated float comparisons and its clamp's if-chain are kept as
// written (they differ from the flipped comparison and `clamp` for a NaN).
#![allow(clippy::unnecessary_cast, clippy::neg_cmp_op_on_partial_ord, clippy::manual_clamp)]

use crate::ids::UnitClassHandle;
use crate::tech::area_records::ModifierPass;
use crate::units::step::{self, CamouflageEvent, EeUnitsPowerIn, UnitStep};
use crate::units::unit_fields::EeUnitsComplexUnitFields;
#[cfg(test)]
use crate::world::stats_fields::EeUnitsUnitClassUpgradeFields;
use std::ops::ControlFlow::{self, Break, Continue};

/// The USTM kinds (ee/EEUnitStore.h `kUnitStep*`) and the capitol's unit type.
/// cbindgen:ignore
mod k {
    pub const STEP_POWER: u32 = 4;
    pub const STEP_CAMOUFLAGE: u32 = 7;
    pub const STEP_CLOAK_FADE: u32 = 8;
    pub const T_CAPITOL: u64 = ee_data::known::unit::B_CAPITOL as u64;
}
pub(super) use k::STEP_CLOAK_FADE;
use k::*;

/// A float's bits (the notes' words).
fn bits(f: f32) -> u32 {
    f.to_bits()
}

/// The physics' clock: `mTickTimeMs`, `GetTickTime()`, `mGameTime`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Clock {
    pub cinematic: bool,
    pub tick_ms: i64,
    pub tick_time: f32,
    pub game_time: i64,
}

/// Preserve the source player and position across the cloak and graphic callbacks.
#[derive(Clone, Copy)]
pub struct CloakSource {
    pub unit: u64,
    pub player: u64,
    pub position: [f32; 3],
    pub concealed: bool,
    pub hidden_from_viewer: bool,
}

impl CloakSource {
    pub(super) fn detector(&self, world: &crate::World, other: u64) -> Option<i32> {
        let (u, cls) = super::rec::unit_and_class_in(world, other)?;
        if other == self.unit || u.unit.mHitPoints <= 0 || cls.is_some_and(|c| c.fields.mIsProjectile) {
            return None;
        }
        let player = world.player(u.rts.mPlayer?)?;
        let id = player.raw_id() as i32;
        (id != 0 && player.as_handle() != self.player).then_some(id)
    }
}

/// Only the scalar fields needed after callbacks. Cloning the whole complex
/// unit would also copy its queues, cargo and effects on each status check.
#[derive(Clone, Copy, Debug, Default)]
pub struct StatusFields {
    timer: u32,
    second: u32,
    cloakable: bool,
    cloaked: bool,
    pulse: bool,
    opacity: f32,
    built: bool,
    power: i32,
    regen_timer: i32,
}

impl StatusFields {
    /// Neither camouflage timer runs and the unit cannot cloak: [`Camouflage`] would end without an event, a note
    /// or a fade.
    pub(super) fn no_camouflage(&self) -> bool {
        self.timer & 0x7fff_ffff == 0 && self.second == 0 && !self.cloakable
    }
}

impl From<&EeUnitsComplexUnitFields> for StatusFields {
    fn from(cx: &EeUnitsComplexUnitFields) -> Self {
        Self {
            timer: cx.mCamouflageTimer,
            second: cx.mU32C,
            cloakable: cx.mIsCloakable,
            cloaked: cx.mIsCloaked,
            pulse: cx.mCloaked != 0,
            opacity: cx.mOpacity,
            built: cx.mIsBuilt,
            power: cx.mPower,
            regen_timer: cx.mPowerRegenTimer,
        }
    }
}

/// Read together before consulting the clock or applying any events.
pub struct CamouflageStart {
    pub capture: Option<std::sync::Arc<crate::app::capture::Recording>>,
    pub id: u32,
    pub unit_type: u64,
    pub timer: u32,
    pub second: u32,
    pub no_vital: bool,
    pub tick_ms: i64,
    pub events: Vec<CamouflageEvent>,
}

/// A single borrowed unit. Effects are handed back to the driver before delivery.
pub(super) trait StatusHost {
    type Output;
    fn status(&self) -> StatusFields;
    fn apply_events(&mut self, events: &[CamouflageEvent]);
    fn cloak_source(&self) -> Option<CloakSource>;
    fn camouflage_start(&mut self) -> CamouflageStart;
    fn fade(&mut self, capitol: bool, capture: Option<(&crate::app::capture::Recording, u32)>);
    fn cloaked_enemy(&self) -> bool;
    fn mini_map_move(&mut self, show: bool) -> Option<Self::Output>;
    fn set_cloaked_chain(&mut self, on: bool);
    fn note(&mut self, recording: &crate::app::capture::Recording, kind: u32, id: u32, words: &[u32]) {
        recording.unit_notes().step(kind, id, words);
    }
    fn cloak_radius(&self, class: Option<UnitClassHandle>) -> i64;
    fn area_radius(&self, pass: &mut ModifierPass) -> ControlFlow<Self::Output, Option<i64>>;
    fn camouflage_range(&self) -> Option<(f32, f32)>;
    fn detected(&mut self, source: CloakSource, radius: f32) -> bool;
    fn begin_detection(&mut self, class: Option<UnitClassHandle>) -> Option<Detection> {
        Detection::begin(self, class)
    }
}

/// `CamouflageNote`'s 48 words at most.
pub(super) struct Words(Vec<u32>);

impl Words {
    fn add(&mut self, w: u32) {
        if self.0.len() < 48 {
            self.0.push(w);
        }
    }
}

pub(super) struct Fade {
    capitol: bool,
    capture: Option<std::sync::Arc<crate::app::capture::Recording>>,
    id: u32,
}

/// Retain only the timer events, note words and modifier cursor over an
/// external call. The next phase rebinds the unit before inspecting it.
pub(super) enum Camouflage {
    Begin,
    Events(CamouflageStart, usize, Words),
    Detect(Fade, Detection),
    Fade(Fade),
}

impl Camouflage {
    pub(super) fn advance<H: StatusHost>(
        mut self,
        h: &mut H,
        class: Option<UnitClassHandle>,
    ) -> Option<(Self, H::Output)> {
        loop {
            self = match self {
                Self::Begin => {
                    let start = h.camouflage_start();
                    let mut note = Words(Vec::new());
                    note.add(start.timer);
                    note.add(start.second);
                    note.add(u32::from(start.no_vital));
                    note.add(start.tick_ms as u32);
                    Self::Events(start, 0, note)
                }
                Self::Events(start, mut next, mut note) => {
                    let events = &start.events[..start.events.len().min(16)];
                    for (index, &event) in events.iter().enumerate().skip(next) {
                        let (mut code, value) = event.note_words();
                        let mut output = None;
                        if let CamouflageEvent::MapVisible(show) = event {
                            if next < index {
                                h.apply_events(&events[next..index]);
                            }
                            next = index + 1;
                            if h.cloaked_enemy() {
                                output = h.mini_map_move(show);
                                code |= 0x100;
                            }
                        }
                        note.add(code);
                        if let Some(v) = value {
                            note.add(v);
                        }
                        if let Some(out) = output {
                            return Some((Self::Events(start, next, note), out));
                        }
                    }
                    if next < events.len() {
                        h.apply_events(&events[next..]);
                    }
                    let status = h.status();
                    if let Some(recording) =
                        start.capture.as_deref().filter(|_| (start.timer & 0x7fff_ffff) > 0 || start.second > 0)
                    {
                        note.add(status.timer);
                        note.add(status.second);
                        h.note(recording, STEP_CAMOUFLAGE, start.id, &note.0);
                    }
                    if !status.cloakable {
                        return None;
                    }
                    let fade = Fade { capitol: start.unit_type == T_CAPITOL, capture: start.capture, id: start.id };
                    match h.begin_detection(class) {
                        Some(detection) => Self::Detect(fade, detection),
                        None => Self::Fade(fade),
                    }
                }
                Self::Detect(fade, mut detection) => {
                    let area = match h.area_radius(&mut detection.pass) {
                        Continue(area) => area,
                        Break(graphic) => return Some((Self::Detect(fade, detection), graphic)),
                    };
                    if let Some(out) = detection.finish(h, area) {
                        return Some((Self::Fade(fade), out));
                    }
                    Self::Fade(fade)
                }
                Self::Fade(fade) => {
                    h.fade(fade.capitol, fade.capture.as_deref().map(|r| (r, fade.id)));
                    return None;
                }
            }
        }
    }
}

pub(super) fn fade_opacity(status: StatusFields, visible_capitol: bool, clock: Clock) -> (f32, [u32; 6]) {
    let before = status.opacity;
    let cloaked = status.cloakable && status.cloaked;
    let pulse = visible_capitol && status.pulse;
    let opacity = crate::units::step::cloak_fade(before, cloaked, clock.tick_time, pulse, clock.game_time);
    let words = [
        bits(before),
        u32::from(cloaked),
        bits(clock.tick_time),
        u32::from(pulse),
        clock.game_time as u32,
        bits(opacity),
    ];
    (opacity, words)
}

fn set_timer(cx: &mut EeUnitsComplexUnitFields, event: CamouflageEvent) {
    match event {
        CamouflageEvent::Camouflaged(on) => {
            let timer = cx.mCamouflageTimer as u32;
            cx.mCamouflageTimer = if on { timer | 0x8000_0000 } else { timer & 0x7fff_ffff } as _;
        }
        CamouflageEvent::Timer(t) => cx.mCamouflageTimer = t as _,
        CamouflageEvent::SecondTimer(t) => cx.mU32C = t as _,
        _ => unreachable!("not a timer change"),
    }
}

impl UnitStep<'_> {
    pub(super) fn apply_camouflage(&mut self, events: &[CamouflageEvent]) {
        use super::player_rest::CloakChange;
        let Some(key) = self.key else { return };
        let units = self.world.units_mut();
        for &event in events {
            match event {
                CamouflageEvent::Cloakable(on) => CloakChange::Cloakable(on).apply_in(units, self.handle),
                CamouflageEvent::Cloaked(on) => CloakChange::Cloaked(on).apply_in(units, self.handle),
                _ => set_timer(&mut units.get_mut(key).expect("camouflage source").complex, event),
            }
        }
    }

    /// Apply the result to the original arena generation, then capture the actual post-write values.
    pub(super) fn power(self, class: Option<UnitClassHandle>, clock: Clock, interval: i64) {
        let UnitStep { world, key, id, capture, .. } = self;
        let unit = key.and_then(|key| world.units().get(key));
        let s = unit
            .and_then(|u| world.upgrade(crate::ids::StatsHandle::opt_u64(u.unit.mStats)))
            .map(|s| s.fields)
            .unwrap_or_default();
        let land = world
            .unit_classes()
            .by_handle(class)
            .is_some_and(|c| crate::units::cls_dispatch::is_land_building(c.fields.mCategory as usize));
        let in_cinematic = clock.cinematic;
        let status = unit.map(|u| StatusFields::from(&u.complex)).unwrap_or_default();
        let mut words = [
            s.mPowerRegeneration as u32,
            s.mPower as u32,
            u32::from(in_cinematic),
            u32::from(land),
            u32::from(status.built),
            status.power as u32,
            status.regen_timer as u32,
            clock.tick_ms as u32,
            interval as u32,
            0,
            0,
            0,
            0,
        ];
        let inp = EeUnitsPowerIn {
            regeneration: s.mPowerRegeneration as i64,
            max_power: s.mPower as i64,
            in_cinematic: u8::from(in_cinematic),
            interval,
            tick_ms: clock.tick_ms,
        };
        let member = step::EeUnitsPowerUnit {
            power: i64::from(status.power),
            regen_timer: i64::from(status.regen_timer),
            unbuilt: land && !status.built,
        };
        let out = step::regenerate_power(&member, &inp);
        if out.write != 0 {
            if let Some(u) = key.and_then(|key| world.units_mut().get_mut(key)) {
                let cx = &mut u.complex;
                if out.set_power != 0 && i64::from(cx.mPower) != out.power {
                    cx.mPower = out.power as i32;
                }
                if i64::from(cx.mPowerRegenTimer) != out.regen_timer {
                    cx.mPowerRegenTimer = out.regen_timer as i32;
                }
            }
        }
        if capture {
            let after = key.and_then(|key| world.units().get(key));
            words[9] = u32::from(out.write);
            words[10] = u32::from(out.set_power);
            if let Some(u) = after {
                if out.set_power != 0 {
                    words[11] = u.complex.mPower as u32;
                }
                if out.write != 0 {
                    words[12] = u.complex.mPowerRegenTimer as u32;
                }
            }
            world.shared.recording.unit_notes().step(STEP_POWER, id, &words);
        }
    }
}

/// `EEUnitClass::UpdateCloakDetection(unit)`: a living cloaked unit is uncloaked while an enemy is within its cloak
/// radius (an area effect's, the camouflage's share of its range, else its class's); the mini map moves it when the
/// local player's view of it changes.
pub(super) struct Detection {
    source: CloakSource,
    radius: i64,
    pass: ModifierPass,
}

impl Detection {
    fn begin<H: StatusHost + ?Sized>(h: &mut H, class: Option<UnitClassHandle>) -> Option<Self> {
        let source = h.cloak_source()?;
        h.set_cloaked_chain(true);
        Some(Self { source, radius: h.cloak_radius(class), pass: ModifierPass::cloak() })
    }

    fn finish<H: StatusHost>(self, h: &mut H, area: Option<i64>) -> Option<H::Output> {
        let source = self.source;
        let radius = if let Some(r) = area {
            r.max(self.radius)
        } else if let Some((timing, range)) = h.camouflage_range() {
            i64::from(ee_base::math::um::lrintf(timing * range))
        } else {
            self.radius
        };
        let concealed = !(radius > 0 && h.detected(source, radius as f32 + 0.5));
        if !concealed {
            h.set_cloaked_chain(false);
        }
        let visible = h.cloaked_enemy();
        if source.concealed == concealed {
            return None;
        }
        if source.concealed && source.hidden_from_viewer && !visible {
            h.mini_map_move(true)
        } else if concealed && !source.hidden_from_viewer && visible {
            h.mini_map_move(false)
        } else {
            None
        }
    }
}

/// Combat damage and tracer impacts both rock a moving, living space unit.
/// An observer can replace the arena or reuse the victim's original address.
/// Keep the generation and weak session identity across the two draws.
pub(crate) struct DamageRoll {
    key: crate::ids::UnitId,
    delta: f32,
    session: std::sync::Weak<crate::world::game_hooks::SharedWorld>,
}

pub(crate) struct Recoil {
    key: crate::ids::UnitId,
    direction: Option<f32>,
    session: std::sync::Weak<crate::world::game_hooks::SharedWorld>,
}

impl Recoil {
    pub(crate) fn prepare(world: &crate::World, victim: &crate::world::Unit) -> Option<Self> {
        if world.class(victim.unit.mUnitClass?)?.fields.mDomains & 8 == 0 {
            return None;
        }
        let key = victim.unit.mComplexUnit?;
        let unit = world.units().get(key)?;
        (unit.unit.mHitPoints > 0 && super::pm_flight::rates_in(world, unit).linear.max > 0.).then(|| Self {
            key,
            direction: None,
            session: std::sync::Arc::downgrade(&world.shared),
        })
    }

    /// Finish quiet impacts in the caller's edit. A trace can be installed
    /// between the draws, so keep any direction already consumed.
    pub(crate) fn try_apply(mut self, world: &mut crate::World) -> Result<(), Self> {
        self.direction = world.draw_before_delivery();
        let Some(direction) = self.direction else { return Err(self) };
        let Some(magnitude) = world.draw_before_delivery() else { return Err(self) };
        self.sample(direction, magnitude).apply_in(world);
        Ok(())
    }

    /// Release World between steps so the first observer can change the
    /// second draw's seed. Stop if either delivery replaces this session.
    pub(crate) fn finish(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        sim_world: &mut crate::World,
    ) -> Option<DamageRoll> {
        let session = self.session.upgrade()?;
        let direction = self.direction.or_else(|| owner.draw_after_delivery(&session, sim_world))?;
        let magnitude = owner.draw_after_delivery(&session, sim_world)?;
        Some(self.sample(direction, magnitude))
    }

    fn sample(self, direction: f32, magnitude: f32) -> DamageRoll {
        let (min, max) =
            if direction < 0.5 { (DamageRoll::MIN, DamageRoll::MAX) } else { (-DamageRoll::MAX, -DamageRoll::MIN) };
        let delta = magnitude * (max - min) + min;
        DamageRoll { key: self.key, delta, session: self.session }
    }
}

impl DamageRoll {
    const MIN: f32 = 0.05;
    const MAX: f32 = 0.2;
    pub(crate) fn apply_in(self, world: &mut crate::World) -> bool {
        if !std::ptr::eq(self.session.as_ptr(), world.shared.as_ref()) {
            return false;
        }
        if let Some(unit) = world.units_mut().get_mut(self.key) {
            self.apply_to(unit);
        }
        true
    }
    fn apply_to(self, unit: &mut crate::world::Unit) {
        let mut value = unit.complex.mRoll + self.delta;
        if value > Self::MAX {
            value = Self::MAX;
        } else if value < -Self::MAX {
            value = -Self::MAX;
        }
        unit.complex.mRoll = value;
    }
}

/// Tracer impacts have no hit settlement phase.
pub(crate) fn notify_damage(
    owner: &dyn crate::world::game_hooks::GameWorld,
    victim: crate::ids::UnitId,
    sim_world: &mut crate::World,
) {
    use crate::world::game_hooks::DrawStep::{Done, Wait};
    // A tracer has no hit-settlement outputs after recoil. Admit each
    // observed draw only after pending outputs and validate the session
    // before using the result. Keep quiet draws in the original borrow.
    owner.draw_phase(
        |world, resume: Option<(Recoil, f32)>| {
            let (mut recoil, direction) = match resume {
                Some((recoil, draw)) => {
                    if let Some(direction) = recoil.direction {
                        recoil.sample(direction, draw).apply_in(world);
                        return Done(());
                    }
                    (recoil, draw)
                }
                None => {
                    let Some(recoil) = world.units().get(victim).and_then(|u| Recoil::prepare(world, u)) else {
                        return Done(());
                    };
                    match world.try_gameplay_draw() {
                        Ok(draw) => (recoil, draw),
                        Err(wait) => return Wait(recoil, wait),
                    }
                }
            };
            match world.try_gameplay_draw() {
                Ok(magnitude) => {
                    recoil.sample(direction, magnitude).apply_in(world);
                    Done(())
                }
                Err(wait) => {
                    recoil.direction = Some(direction);
                    Wait(recoil, wait)
                }
            }
        },
        sim_world,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::units::unit_class_fields::EeUnitsUnitClassFields;
    use crate::units::unit_fields::{EeUnitsRtsUnitFields, EeUnitsUnitFields};

    #[derive(Default)]
    struct Mock {
        rts: Box<EeUnitsRtsUnitFields>,
        unit: Box<EeUnitsUnitFields>,
        cx: Box<EeUnitsComplexUnitFields>,
        class: Box<EeUnitsUnitClassFields>,
        stats: Box<EeUnitsUnitClassUpgradeFields>,
        events: Vec<CamouflageEvent>,
        detection: Option<(bool, f32)>,
        enemy: bool,
        detector_near: bool,
        graphic_pending: bool,
        area: Option<i64>,
        log: Vec<String>,
        notes: Vec<(u32, Vec<u32>)>,
    }

    const TEST_CLOCK: Clock = Clock { tick_ms: 125, tick_time: 0.125, game_time: 9000, cinematic: false };

    impl StatusHost for Mock {
        type Output = bool;
        fn status(&self) -> StatusFields {
            StatusFields::from(&*self.cx)
        }
        fn apply_events(&mut self, events: &[CamouflageEvent]) {
            for &event in events {
                match event {
                    CamouflageEvent::Cloakable(on) => {
                        self.cx.mIsCloakable = on;
                        self.log.push(format!("cloakable {on}"));
                    }
                    CamouflageEvent::Cloaked(on) => self.set_cloaked_chain(on),
                    _ => set_timer(&mut self.cx, event),
                }
            }
        }
        fn cloak_source(&self) -> Option<CloakSource> {
            (self.unit.mHitPoints > 0).then_some(CloakSource {
                unit: 1,
                player: 0,
                position: [1., 1., 0.],
                concealed: self.cx.mIsCloakable && self.cx.mIsCloaked,
                hidden_from_viewer: self.enemy,
            })
        }
        fn cloak_radius(&self, _class: Option<UnitClassHandle>) -> i64 {
            self.class.mCloakRadius as i64
        }
        fn area_radius(&self, _pass: &mut ModifierPass) -> ControlFlow<bool, Option<i64>> {
            if self.graphic_pending {
                Break(true)
            } else {
                Continue(self.area)
            }
        }
        fn camouflage_range(&self) -> Option<(f32, f32)> {
            (self.status().second != 0).then_some((0.5, self.stats.mRange))
        }
        fn detected(&mut self, _source: CloakSource, radius: f32) -> bool {
            self.log.push(format!("near {radius}"));
            self.detector_near
        }
        fn camouflage_start(&mut self) -> CamouflageStart {
            CamouflageStart {
                capture: Some(Default::default()),
                id: self.rts.mUnitID,
                unit_type: self.class.mUnitType as u64,
                timer: self.cx.mCamouflageTimer,
                second: self.cx.mU32C,
                no_vital: false,
                tick_ms: TEST_CLOCK.tick_ms,
                events: self.events.clone(),
            }
        }
        fn fade(&mut self, capitol: bool, capture: Option<(&crate::app::capture::Recording, u32)>) {
            let status = self.status();
            let visible = capitol && self.stats.mPower > 0 && !self.cloaked_enemy();
            let (opacity, words) = fade_opacity(status, visible, TEST_CLOCK);
            if let Some((recording, id)) = capture {
                self.note(recording, STEP_CLOAK_FADE, id, &words);
            }
            self.log.push(format!("opacity {opacity}"));
        }
        fn cloaked_enemy(&self) -> bool {
            self.enemy
        }
        fn mini_map_move(&mut self, show: bool) -> Option<bool> {
            Some(show)
        }
        fn set_cloaked_chain(&mut self, on: bool) {
            self.log.push(format!("cloaked {on}"));
            if !on {
                self.enemy = false;
            }
        }
        fn begin_detection(&mut self, _class: Option<UnitClassHandle>) -> Option<Detection> {
            self.log.push("detection".into());
            if let Some((cloaked, opacity)) = self.detection {
                self.cx.mIsCloaked = cloaked;
                self.cx.mOpacity = opacity;
            }
            None
        }
        fn note(&mut self, _: &crate::app::capture::Recording, kind: u32, _id: u32, words: &[u32]) {
            self.notes.push((kind, words.to_vec()));
        }
    }

    fn run_timer(m: &mut Mock) {
        let mut timer = Camouflage::Begin;
        while let Some((next, show)) = timer.advance(m, None) {
            m.log.push(format!("mini map {show}"));
            timer = next;
        }
    }

    fn detect(m: &mut Mock) {
        if let Some(show) = Detection::begin(m, None).and_then(|d| d.finish(m, None)) {
            m.log.push(format!("mini map {show}"));
        }
    }

    #[test]
    fn timers_change_only_on_the_source_but_cloak_events_follow_part_links() {
        let mut world = crate::World::new();
        let [(head, handle), (part, _)] =
            [0, 1].map(|_| world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false));
        world.units_mut().get_mut(head).unwrap().complex.mNextPart = Some(part);
        world.units_mut().get_mut(part).unwrap().complex.mU32C = 99;
        UnitStep::for_tick(&mut world, handle).apply_camouflage(&[
            CamouflageEvent::Timer(8),
            CamouflageEvent::Camouflaged(true),
            CamouflageEvent::Cloakable(true),
            CamouflageEvent::Cloaked(true),
            CamouflageEvent::SecondTimer(11),
        ]);
        let cx = &world.units().get(head).unwrap().complex;
        assert_eq!(cx.mCamouflageTimer as u32, 0x8000_0008);
        assert_eq!(cx.mU32C, 11);
        let attached = &world.units().get(part).unwrap().complex;
        assert!(attached.mIsCloakable && attached.mIsCloaked);
        assert_eq!(attached.mU32C, 99);
        super::super::player_rest::CloakChange::Cloakable(false).apply_to_complex(&mut world, handle);
        assert!(world.units().get(part).unwrap().complex.mIsCloaked);
        world.units_mut().get_mut(head).unwrap().unit.mComplexUnit = Some(part);
        super::super::player_rest::CloakChange::Cloakable(false).apply_to_complex(&mut world, handle);
        assert!(!world.units().get(part).unwrap().complex.mIsCloaked);
        assert!(world.units().get(head).unwrap().complex.mIsCloaked);
    }

    #[test]
    fn camouflage_events_are_applied_in_order() {
        let mut m = Mock::default();
        m.cx.mCamouflageTimer = 7;
        m.enemy = true;
        m.events = vec![
            CamouflageEvent::Timer(3),
            CamouflageEvent::Camouflaged(true),
            CamouflageEvent::MapVisible(false),
            CamouflageEvent::Cloakable(true),
        ];
        run_timer(&mut m);
        assert_eq!(m.cx.mCamouflageTimer as u32, 0x8000_0003);
        assert_eq!(m.log[..3], ["mini map false", "cloakable true", "detection"]);
        assert!(m.log[3].starts_with("opacity "));
        assert_eq!(m.notes[0].0, STEP_CAMOUFLAGE);
        assert_eq!(m.notes[0].1, [7, 0, 0, 125, 9, 3, 8, 0x102, 4, 0x8000_0003, 0]);
        assert_eq!(m.notes[1].0, STEP_CLOAK_FADE);
    }

    #[test]
    fn map_callback_sees_preceding_timer_changes_and_next_event_uses_live_visibility() {
        let mut m = Mock::default();
        m.cx.mCamouflageTimer = 9;
        m.enemy = true;
        m.events = vec![
            CamouflageEvent::Timer(3),
            CamouflageEvent::MapVisible(false),
            CamouflageEvent::MapVisible(true),
            CamouflageEvent::SecondTimer(7),
        ];
        let (resume, show) = Camouflage::Begin.advance(&mut m, None).unwrap();
        assert!(!show);
        assert_eq!((m.cx.mCamouflageTimer, m.cx.mU32C), (3, 0));
        assert!(m.notes.is_empty());
        m.cx.mCamouflageTimer = 4;
        m.enemy = false;
        assert!(resume.advance(&mut m, None).is_none());
        assert_eq!((m.cx.mCamouflageTimer, m.cx.mU32C), (4, 7));
        assert_eq!(&m.notes[0].1[..6], &[9, 0, 0, 125, 9, 3]);
        assert_eq!(&m.notes[0].1[6..8], &[0x102, 1]);
    }

    #[test]
    fn graphic_resume_keeps_original_radius_and_reads_the_changed_area_and_opacity() {
        let mut m = Mock::default();
        m.unit.mHitPoints = 5;
        m.class.mCloakRadius = 3;
        m.graphic_pending = true;
        let detection = Detection::begin(&mut m, None).unwrap();
        let fade = Fade { capitol: false, capture: Some(Default::default()), id: 5 };
        let (next, _) = Camouflage::Detect(fade, detection).advance(&mut m, None).unwrap();
        assert_eq!(m.log, ["cloaked true"]);
        m.class.mCloakRadius = 20;
        m.graphic_pending = false;
        m.area = Some(7);
        m.cx.mOpacity = 0.25;
        assert!(next.advance(&mut m, None).is_none());
        assert_eq!(m.log[1], "near 7.5");
        assert_eq!(m.notes[0].1[0], 0.25f32.to_bits());
    }

    #[test]
    fn fade_uses_the_status_after_detection() {
        let mut m = Mock::default();
        m.cx.mIsCloakable = true;
        m.cx.mOpacity = 1.0;
        m.detection = Some((true, 0.375));
        run_timer(&mut m);
        assert_eq!(m.notes.len(), 1);
        assert_eq!(m.notes[0].0, STEP_CLOAK_FADE);
        assert_eq!(&m.notes[0].1[..2], &[0.375_f32.to_bits(), 1]);
        let applied = f32::from_bits(m.notes[0].1[5]);
        assert_eq!(m.log.last().unwrap(), &format!("opacity {applied}"));
    }

    #[test]
    fn not_cloakable_stops_after_the_timers() {
        let mut m = Mock::default();
        run_timer(&mut m);
        assert!(m.log.is_empty());
        assert!(m.notes.is_empty());
    }

    #[test]
    fn power_writes_and_notes() {
        let mut world = crate::World::new();
        let mut class = crate::world::UnitClass::new();
        class.fields.mCategory = 2;
        let class = world.unit_classes_mut().insert(crate::ids::ClassId::new(5), class);
        let mut stats = crate::world::unit_class_upgrade::UnitClassUpgrade::new(None);
        stats.fields.mPowerRegeneration = 2;
        stats.fields.mPower = 10;
        let stats = world.register_upgrade(stats);
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.mUnitID = 13;
        unit.unit.mStats = crate::ids::StatsHandle::from_u64(stats);
        unit.complex.mPower = 4;
        unit.complex.mPowerRegenTimer = 100;
        unit.complex.mIsBuilt = true;
        let (id, handle) = world.units_mut().insert(unit, false);
        let mut expected = crate::units::notes::Notes::default();
        UnitStep::new(&mut world, handle, true).power(Some(class), Clock { tick_ms: 125, ..Default::default() }, 5000);
        let unit = world.units().get(id).unwrap();
        assert_eq!(unit.complex.mPower, 6);
        assert_eq!(unit.complex.mPowerRegenTimer, 5000);
        expected.step(STEP_POWER, 13, &[2, 10, 0, 1, 1, 4, 100, 125, 5000, 1, 1, 6, 5000]);
        assert_eq!(world.shared.recording.unit_notes().commit(2), expected.commit(2));
    }

    #[test]
    fn cloak_scan_skips_dead_and_friendly_records() {
        let mut world = crate::World::new();
        let pid = crate::ids::PlayerId::new(2).unwrap();
        let mut player = Box::new(crate::world::Player::new());
        player.rts.mPlayerID = 2;
        let handle = world.name_player(&mut player);
        world.set_player(pid, player);
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.unit.mHitPoints = 1;
        unit.rts.mPlayer = Some(pid);
        let (id, other) = world.units_mut().insert(unit, true);
        let mut source =
            CloakSource { unit: 0, player: handle, position: [0.; 3], concealed: true, hidden_from_viewer: false };
        assert_eq!(source.detector(&world, other), None);
        source.player = 0;
        assert_eq!(source.detector(&world, other), Some(2));
        world.units_mut().get_mut(id).unwrap().unit.mHitPoints = 0;
        assert_eq!(source.detector(&world, other), None);
    }

    #[test]
    fn detection_compares_initial_viewer_state_to_the_result_of_the_chain_change() {
        let mut m = Mock::default();
        m.unit.mHitPoints = 5;
        m.class.mCloakRadius = 3;
        m.cx.mIsCloakable = true;
        m.cx.mIsCloaked = true;
        m.detector_near = true;
        m.enemy = true;
        detect(&mut m);
        assert_eq!(m.log, ["cloaked true", "near 3.5", "cloaked false", "mini map true"]);
    }

    #[test]
    fn an_enemy_near_uncloaks() {
        let mut m = Mock::default();
        m.unit.mHitPoints = 5;
        m.class.mCloakRadius = 3;
        m.cx.mIsCloakable = true;
        m.cx.mIsCloaked = true;
        detect(&mut m);
        assert_eq!(m.log, ["cloaked true", "near 3.5"]);
        m.detector_near = true;
        m.log.clear();
        detect(&mut m);
        assert_eq!(m.log, ["cloaked true", "near 3.5", "cloaked false"]);
        m.class.mCloakRadius = 0;
        m.log.clear();
        detect(&mut m);
        assert_eq!(m.log, ["cloaked true"]);
    }

    fn moving_space_unit() -> (crate::World, crate::ids::UnitId, crate::ids::UnitId) {
        let mut world = crate::World::new();
        let id = crate::ids::ClassId::new(2);
        let mut class = crate::world::UnitClass::new();
        class.fields.mDomains = 8;
        world.unit_classes_mut().insert(id, class);
        let mut stats = crate::world::UnitClassUpgrade::new(None);
        stats.fields.mMaxVelocity = 1.;
        let mut moving = Box::new(crate::world::Unit::new(true));
        moving.unit.mStats = crate::ids::StatsHandle::from_u64(world.register_upgrade(stats));
        moving.unit.mHitPoints = 1;
        moving.complex.mRoll = 0.1;
        let (complex, _) = world.units_mut().insert(moving, false);
        let mut victim = Box::new(crate::world::Unit::new(false));
        victim.unit.mUnitClass = Some(id);
        victim.unit.mComplexUnit = Some(complex);
        let (victim, _) = world.units_mut().insert(victim, false);
        world.shared.random.set_seed(1);
        (world, complex, victim)
    }

    #[test]
    fn headless_shot_and_beam_consume_two_draws_only_on_the_hit_tick() {
        use crate::world::effect_store::tracer::{ProjectileClock, ShotFlight, Tracer};
        use crate::world::effect_store::{EffectAction, EffectStore, EffectTick, EffectUpdate};
        use crate::world::game_hooks::{GameWorld, TestOwner};
        use crate::world::graphic_effects::{EffectRow, GraphicKind};
        use ee_base::math::types::{Ge3DLine, GeVector};
        use ee_data::tables::EeDataGraphicEffectFields;

        let path = Ge3DLine { start: Default::default(), direction: GeVector { x: 0., y: 10., z: 0. } };
        let shot = ShotFlight::launch(&path, 5_000);
        let beam = Tracer { timed: true, ..Default::default() };
        for kind in [0x21, 0x26, 0x40] {
            for connected in [false, true] {
                let is_beam = kind == 0x40;
                let (world, complex, victim) = moving_space_unit();
                let table = &world.shared.graphic_effects;
                table.replace(vec![
                    None,
                    Some(EffectRow {
                        fields: EeDataGraphicEffectFields {
                            mKind: kind,
                            mDuration: 1000,
                            mParam5: 0.25,
                            ..Default::default()
                        },
                        object: 0,
                        linked: [0; 3],
                    }),
                ]);
                let clock = ProjectileClock::admit(GraphicKind(kind), shot, &beam, table, table.id(1)).unwrap();
                let mut store = EffectStore::new();
                // The complex unit has no class. Only the correct retained
                // generation from these two can trigger a roll.
                let (attachment, target) = if is_beam { (complex, victim) } else { (victim, complex) };
                let handle = store.admit(11, true, 0, Some(clock.bind(Some(attachment), Some(target))));
                let mut live_beam = beam;
                let owner: &dyn GameWorld = &TestOwner(std::sync::Mutex::new(world));
                for index in 1..=3 {
                    let mut update = EffectUpdate::new(EffectTick { tick_time: 100., ..Default::default() });
                    assert_eq!(update.advance(&mut store), Some(EffectAction::UpdateGoals));
                    let Some(EffectAction::Step(11, tick)) = update.advance(&mut store) else {
                        panic!("missing projectile")
                    };
                    let finished = if connected {
                        use crate::world::effect_store::tracer::{ProjectileFrame, ShotStep, TracerTick};
                        let done = match tick.projectile.unwrap() {
                            ProjectileFrame::Beam(frame) => {
                                let events =
                                    live_beam.project(&TracerTick { has_target: true, ..Default::default() }, frame);
                                assert_eq!(events.hit.is_some(), index == 3);
                                events.finished
                            }
                            ProjectileFrame::Shot(frame) => matches!(frame.project(&path), ShotStep::Hit(_)),
                        };
                        done.then_some(handle)
                    } else {
                        // No visual step and no signal from the renderer.
                        None
                    };
                    owner.inspect(|w| assert_eq!(w.shared.random.seed(), 1));
                    owner.update(|sim_world| update.finish_step(owner, finished, sim_world));
                    if !is_beam && index == 3 {
                        assert_eq!(update.advance(&mut store), Some(EffectAction::Release(11)));
                        assert_eq!(update.advance(&mut store), Some(EffectAction::Release(11)));
                    }
                    assert_eq!(update.advance(&mut store), None);
                    owner.inspect(|w| {
                        let roll = w.units().get(complex).unwrap().complex.mRoll;
                        let expected = if index == 3 { (1_210_316_419, 0.2) } else { (1, 0.1) };
                        assert_eq!((w.shared.random.seed(), roll), expected);
                    });
                }
            }
        }
    }

    #[test]
    fn replacing_the_victim_before_settlement_consumes_no_draws() {
        use crate::world::effect_store::tracer::{BeamClock, ProjectileClock, ShotFlight, Tracer, TracerTick};
        use crate::world::effect_store::{EffectAction, EffectStore, EffectTick, EffectUpdate};
        use crate::world::game_hooks::{GameWorld, TestOwner};

        let beam = ProjectileClock::Beam(BeamClock::new(
            &Tracer { timed: true, ..Default::default() },
            &TracerTick { duration: 4, hit_age: 0.4, ..Default::default() },
        ));
        let shot = ProjectileClock::Shot(ShotFlight { position: 0., speed: 0.75 });
        for clock in [shot, beam] {
            for rebind in [false, true] {
                let (world, complex, victim) = moving_space_unit();
                let mut store = EffectStore::new();
                store.admit(11, false, 99, Some(clock.bind(None, None)));
                // Pointer repair after loading resolves the initial victim.
                store.rebind_projectile(11, Some(victim), Some(victim));
                let owner: &dyn GameWorld = &TestOwner(std::sync::Mutex::new(world));
                for index in 1..=2 {
                    let mut update = EffectUpdate::new(EffectTick { tick_time: 1., ..Default::default() });
                    assert_eq!(update.advance(&mut store), Some(EffectAction::UpdateGoals));
                    let Some(EffectAction::Step(11, tick)) = update.advance(&mut store) else {
                        panic!("missing projectile")
                    };
                    assert_eq!(tick.projectile.unwrap().hit(true).is_some(), index == 2);
                    owner.update(|sim_world| update.finish_step(owner, None, sim_world));
                    while let Some(action) = update.advance(&mut store) {
                        assert_eq!(action, EffectAction::Release(11));
                    }
                    if index == 1 {
                        let replacement = owner.update(|world| {
                            let handle = world.units().handle_of(victim).unwrap();
                            let unit = world.units_mut().remove(victim).unwrap().unit;
                            let (replacement, address) = world.units_mut().insert(unit, false);
                            assert_eq!(address, handle);
                            assert_ne!(replacement, victim);
                            replacement
                        });
                        if rebind {
                            // Only an explicit transfer follows the new generation.
                            store.rebind_projectile(11, Some(replacement), Some(replacement));
                        }
                    }
                }
                owner.inspect(|w| {
                    let roll = w.units().get(complex).unwrap().complex.mRoll;
                    let expected = if rebind { (1_210_316_419, 0.2) } else { (1, 0.1) };
                    assert_eq!((w.shared.random.seed(), roll), expected);
                });
            }
        }
    }

    #[test]
    fn a_space_unit_rocks() {
        use crate::world::game_hooks::{GameWorld, TestOwner};
        let (world, complex, victim) = moving_space_unit();
        let owner: &dyn GameWorld = &TestOwner(std::sync::Mutex::new(world));
        let id = crate::ids::ClassId::new(2);
        owner.update(|sim_world| notify_damage(owner, victim, sim_world));
        owner.update(|world| {
            assert_eq!(world.shared.random.seed(), 1_210_316_419);
            let unit = world.units_mut().get_mut(complex).unwrap();
            assert_eq!(unit.complex.mRoll, 0.2);
            unit.complex.mRoll = 0.0;
            world.class_mut(id).unwrap().fields.mDomains = 2;
        });
        owner.update(|sim_world| notify_damage(owner, victim, sim_world));
        owner.update(|world| {
            world.class_mut(id).unwrap().fields.mDomains = 8;
            world.units_mut().get_mut(complex).unwrap().unit.mHitPoints = 0;
        });
        owner.update(|sim_world| notify_damage(owner, victim, sim_world));
        owner.inspect(|world| {
            assert_eq!(world.units().get(complex).unwrap().complex.mRoll, 0.0);
            assert_eq!(world.shared.random.seed(), 1_210_316_419);
        });
    }

    #[test]
    fn recoil_observer_can_replace_the_seed_between_direction_and_magnitude() {
        use crate::world::game_hooks::WorldStore;
        use std::sync::Arc;
        let (world, complex, victim) = moving_space_unit();
        let owner = &WorldStore::new(world);
        let session = owner.shared();
        let random = Arc::downgrade(&session.random);
        let before = random.strong_count();
        session.random.set_trace(Some(Arc::new(move |stream, _| {
            assert_eq!(random.strong_count(), before);
            stream.set_trace(None);
            stream.set_seed(37);
        })));
        owner.update(|w| w.units_mut().get_mut(complex).unwrap().complex.mRoll = 0.);
        owner.update(|sim_world| notify_damage(owner, victim, sim_world));
        let mut expected = ee_base::random::LcgRandom { seed: 37, ..Default::default() };
        let delta = expected.generate() * (DamageRoll::MAX - DamageRoll::MIN) + DamageRoll::MIN;
        owner.inspect(|w| {
            assert_eq!(w.shared.random.seed(), expected.seed);
            assert_eq!(w.units().get(complex).unwrap().complex.mRoll, delta);
        });
    }

    #[test]
    fn recoil_stops_if_either_observer_replaces_the_world_with_matching_unit_ids() {
        use crate::world::game_hooks::WorldStore;
        use std::sync::Arc;
        for replace_at in [1, 2] {
            let (world, complex, victim) = moving_space_unit();
            let store = Arc::new(WorldStore::new(world));
            let session = store.shared();
            let mut expected = ee_base::random::LcgRandom::default();
            for _ in 0..replace_at {
                expected.next_in_series();
            }

            session.random.set_trace_in(move |stream, seed, world: &mut crate::World| {
                if seed == expected.seed {
                    stream.set_trace(None);
                    let (replacement, key, _) = moving_space_unit();
                    assert_eq!(key, complex);
                    {
                        let world = &mut *world;
                        *world = replacement
                    };
                }
            });
            (store.as_ref() as &dyn crate::world::game_hooks::GameWorld)
                .update(|sim_world| notify_damage(store.as_ref(), victim, sim_world));
            assert_eq!(session.random.seed(), expected.seed);
            store.inspect(|world| {
                assert_eq!(world.shared.random.seed(), 1);
                assert_eq!(world.units().get(complex).unwrap().complex.mRoll, 0.1);
            });
        }
    }

    #[test]
    fn tracer_adds_to_the_live_roll_after_the_random_observer_returns() {
        use crate::world::game_hooks::{GameWorld, TestOwner};
        use std::sync::{Arc, Mutex};
        let (world, complex, victim) = moving_space_unit();
        let random = world.shared.random.clone();
        let owner = Arc::new(TestOwner(Mutex::new(world)));
        random.set_trace_in(move |stream, _, _sim_world: &mut crate::World| {
            stream.set_trace(None);
            _sim_world.units_mut().get_mut(complex).unwrap().complex.mRoll = -0.2;
        });
        let owner: &dyn GameWorld = owner.as_ref();
        owner.update(|sim_world| notify_damage(owner, victim, sim_world));
        owner.inspect(|w| {
            let roll = w.units().get(complex).unwrap().complex.mRoll;
            assert!(roll > -0.2 && roll <= 0.);
            assert_eq!(w.shared.random.seed(), 1_210_316_419);
        });
    }

    #[test]
    fn a_trace_can_reuse_the_address_without_rocking_the_replacement() {
        use crate::world::game_hooks::{GameWorld, TestOwner};
        use std::sync::{Arc, Mutex};
        let (world, complex, victim) = moving_space_unit();
        let random = world.shared.random.clone();
        let handle = world.units().handle_of(complex).unwrap();
        let owner = Arc::new(TestOwner(Mutex::new(world)));
        random.set_trace_in(move |stream, _, _sim_world: &mut crate::World| {
            stream.set_trace(None);
            {
                let world = &mut *_sim_world;
                let unit = world.units_mut().remove(complex).unwrap().unit;
                let (new_key, new_handle) = world.units_mut().insert(unit, false);
                assert_ne!(new_key, complex);
                assert_eq!(new_handle, handle);
            }
        });
        let owner: &dyn GameWorld = owner.as_ref();
        owner.update(|sim_world| notify_damage(owner, victim, sim_world));
        owner.inspect(|world| {
            assert_eq!(world.units().get_by_handle(handle).unwrap().complex.mRoll, 0.1);
            assert_eq!(world.shared.random.seed(), 1_210_316_419);
        });
    }
}
