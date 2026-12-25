//! Screen host calls. The production implementation dispatches directly to Rust functions.
//! Tests use a recording fake generated from the same list of signatures.

use crate::commands::game_actions_host::PointedTile;
use crate::editor::editor_paint::{PointPick, TilePick};
use crate::hud::command_panel::PanelMode;
use crate::hud::main_form::{ControlGroup, HotKeyMode, MainPanel, UnitMenu};
use crate::hud::main_form_fields::PanelKey;
use crate::hud::resource::Resource;
use crate::iced_ui::hud::Control;
use crate::iced_ui::ScreenId;
use crate::input::hud_shortcuts::Chord;
use crate::menu::campaign_model::Directory;
use crate::menu::debug_sound::Slider;
use crate::rts::mouse::PointerShape;
use crate::ui_runtime::cpp_events::ScreenEvent;
use crate::ui_runtime::world_form::FormKey;
use core::fmt;
use ee_base::math::types::{Ge2DPoint, Ge3DLine, Ge3DPoint};
use ee_base::plat_winit::GameWindow;
use ee_sim::ids::FamilyId;

use crate::civilization::CivSource;
use crate::input::hotkeyobj::HotKey;
use crate::input::mouse_modes::MouseMode;
use crate::menu::post_game::StatsServer;
use crate::physics::PhysicsTimer;
use crate::ui_host::data_file::DataFile;
use crate::ui_runtime::game_event::UiEvent;
use ee_sim::app::options_fields::{LobbyOption, PlayerKind, SlotField};
use ee_sim::game_ids::EEImprovementKind;
use ee_sim::ids::{
    CalamityId, CivUpgrade, ClassId, LobbySeat, PlayerHandle, PlayerId, SoundObjectHandle, TechNodeId, TechnologyId,
    UnitClassHandle, UnitHandle,
};
use ee_sim::tech::calamity_class::TargetKind;
use ee_sim::unit_ids::UnitKinds;

/// A borrow of the caller's bytes, including any embedded NULs.
#[derive(Clone, Copy)]
pub struct EeScreensShimText<'a>(&'a [u8]);

impl<'a> EeScreensShimText<'a> {
    pub fn of(bytes: &'a [u8]) -> Self {
        Self(bytes)
    }

    pub fn bytes(self) -> &'a [u8] {
        self.0
    }
}

impl fmt::Debug for EeScreensShimText<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", String::from_utf8_lossy(self.0))
    }
}

/// An exclusive borrow for one append operation.
pub struct EeScreensShimOut<'a>(pub(crate) &'a mut Vec<u8>);

impl<'a> EeScreensShimOut<'a> {
    pub fn of(out: &'a mut Vec<u8>) -> Self {
        Self(out)
    }
}

impl fmt::Debug for EeScreensShimOut<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("out")
    }
}

/// A number a shim writes (an out argument of the call it makes: `unsigned long&`, `FSFileSpec*&`, `int32_t*`).
macro_rules! out_types {
    ($($(#[$m:meta])* $name:ident: $t:ty),*) => {$(
        $(#[$m])*
        pub struct $name<'a>(pub &'a mut $t);

        impl<'a> $name<'a> {
            pub fn of(out: &'a mut $t) -> Self {
                $name(out)
            }
        }

        impl fmt::Debug for $name<'_> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("out")
            }
        }

        impl ShimArg for $name<'_> {
            #[cfg(test)]
            fn fake(self, name: &'static str, fake: &mut Fake) {
                let v = fake.outs.get_mut(name).and_then(|q| if q.is_empty() { None } else { Some(q.remove(0)) });
                *self.0 = v.unwrap_or(0) as $t;
            }
        }
    )*};
}
out_types!(
    /// An `unsigned long&`.
    EeScreensShimULongOut: u32,
    /// An `int32_t*`.
    EeScreensShimI32Out: i32,
    /// A `long&`.
    EeScreensShimLongOut: i32
);
#[cfg(test)]
out_types!(
    /// A pointer out (as an address).
    EeScreensShimPtrOut: usize
);

/// Cursor placement always writes a three-component point.
pub struct EeScreensShimF32Out<'a>(pub &'a mut [f32; 3]);

impl fmt::Debug for EeScreensShimF32Out<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("out")
    }
}

impl ShimArg for EeScreensShimF32Out<'_> {
    #[cfg(test)]
    fn fake(self, name: &'static str, fake: &mut Fake) {
        if let Some(queue) = fake.outs.get_mut(name).filter(|q| !q.is_empty()) {
            self.0[0] = queue.remove(0) as f32;
        }
    }
}

/// A shim's argument type (only the fake asks it).
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) trait ShimArg: Sized + fmt::Debug {
    /// The fake's part of the call (an out text gets the fake's next text for the shim).
    #[cfg(test)]
    fn fake(self, _name: &'static str, _fake: &mut Fake) {}
    /// The argument as the fake's record shows it.
    #[cfg(test)]
    fn shown(&self) -> String {
        format!("{self:?}")
    }
}

#[cfg(test)]
impl ShimArg for ee_base::lle_enums::KeyCode {}

#[cfg(test)]
impl ShimRet for Option<ee_base::input::devices::KeyState> {
    fn from_fake(v: i64) -> Self {
        crate::input::mouse_modes::recorded_key(v)
    }
}

impl ShimArg for FamilyId {
    #[cfg(test)]
    fn shown(&self) -> String {
        self.raw().to_string()
    }
}

impl ShimArg for ee_sim::formations::units::Formation {}
impl ShimArg for GameWindow {}
#[cfg(test)]
impl ShimArg for crate::hud::main_form::HudUpdate {}
#[cfg(test)]
impl ShimArg for ScreenEvent {}
#[cfg(test)]
impl ShimRet for PanelMode {
    fn from_fake(v: i64) -> Self {
        Self::from_number(v)
    }
}
#[cfg(test)]
impl ShimRet for HotKeyMode {
    fn from_fake(v: i64) -> Self {
        Self::from_number(v).unwrap()
    }
}
#[cfg(test)]
impl ShimArg for ControlGroup {}
#[cfg(test)]
impl ShimArg for UnitMenu {}
#[cfg(test)]
impl ShimArg for ee_sim::ai::seat::ComputerEngine {}
#[cfg(test)]
impl ShimArg for Directory {}
#[cfg(test)]
impl ShimArg for Slider {}
#[cfg(test)]
impl ShimArg for ScreenId {}
#[cfg(test)]
impl ShimArg for Control {}
#[cfg(test)]
impl ShimArg for ee_sim::game_ids::EESoundID {}
#[cfg(test)]
impl ShimArg for Resource {}
#[cfg(test)]
impl ShimRet for MainPanel {
    fn from_fake(v: i64) -> Self {
        [Self::Unit, Self::Statistics][v as usize]
    }
}
#[cfg(test)]
impl ShimArg for PointerShape {}
#[cfg(test)]
impl ShimRet for PointerShape {
    fn from_fake(v: i64) -> Self {
        Self::from_slot(v as u32).unwrap()
    }
}
#[cfg(test)]
impl ShimArg for UnitKinds {}
#[cfg(test)]
impl ShimRet for UnitKinds {
    fn from_fake(v: i64) -> Self {
        Self::from_bits(v as u32)
    }
}
#[cfg(test)]
impl ShimArg for crate::ui_runtime::ui_objects::QueuedDialog {}
#[cfg(test)]
impl ShimArg for crate::ui_runtime::ui_thread::LobbyUpdate {}
#[cfg(test)]
impl ShimArg for CivQuestion {}
#[cfg(test)]
impl ShimArg for &crate::sim_world::WorldCell {}

use crate::civilization::civ_whole::CivQuestion;
use crate::gamecpp::persist_parts::Header as SaveHeader;
use crate::hud::hud_direct::{BoxCallHead, EeScreensCursorRead as CursorRead, FormCallHead};
use crate::hud::hud_sends::Msg as HudMessage;
use crate::lobby::lobby_form::{EeScreensLobbyOptionsRecord, LobbyPlayer, LobbyRule, LobbySource};
use ee_audio::sound::conductorobj::ConductorId;
use ee_audio::sound::managerobj::{InstanceId, SampleId};

#[cfg(test)]
impl fmt::Debug for FormCallHead<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("form")
    }
}
#[cfg(test)]
impl ShimArg for &FormCallHead<'_> {}
#[cfg(test)]
impl ShimArg for &mut FormCallHead<'_> {}

#[cfg(test)]
impl fmt::Debug for BoxCallHead {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("box")
    }
}
#[cfg(test)]
impl ShimArg for &BoxCallHead {}
#[cfg(test)]
impl ShimArg for &mut BoxCallHead {}

#[cfg(test)]
impl fmt::Debug for CursorRead<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("cursor")
    }
}
#[cfg(test)]
impl ShimArg for &CursorRead<'_> {}
#[cfg(test)]
impl ShimArg for &mut CursorRead<'_> {}

#[cfg(test)]
impl fmt::Debug for SaveHeader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("header")
    }
}
#[cfg(test)]
impl ShimArg for SaveHeader {}
#[cfg(test)]
impl ShimArg for &SaveHeader {}
#[cfg(test)]
impl ShimArg for &mut SaveHeader {}
/// A new header, whatever the fake's answer.
#[cfg(test)]
impl ShimRet for SaveHeader {
    fn from_fake(_: i64) -> Self {
        Self::new(&ee_sim::World::new())
    }
}

/// The fake's answer is the number itself (0: none).
#[cfg(test)]
impl ShimRet for Option<usize> {
    fn from_fake(v: i64) -> Self {
        (v != 0).then_some(v as usize)
    }
}

/// The fake's answer is the number itself (0: none).
#[cfg(test)]
impl ShimRet for Option<i32> {
    fn from_fake(v: i64) -> Self {
        (v != 0).then_some(v as i32)
    }
}

#[cfg(test)]
impl ShimRet for FamilyId {
    fn from_fake(v: i64) -> Self {
        Self::new(v as i32)
    }
}

/// The fake's answer is the number itself (0: none).
#[cfg(test)]
impl ShimRet for Option<TechnologyId> {
    fn from_fake(v: i64) -> Self {
        (v != 0).then_some(TechnologyId::new(v as i32))
    }
}

/// The fake's answer is the number itself (0: none).
#[cfg(test)]
impl ShimRet for Option<CalamityId> {
    fn from_fake(v: i64) -> Self {
        CalamityId::from_record(v as i32)
    }
}

/// The fake's answer is the number itself.
#[cfg(test)]
impl ShimRet for ClassId {
    fn from_fake(v: i64) -> Self {
        Self::from_record(v as i32).unwrap_or_default()
    }
}

/// The fake's answer is the number itself (0: none).
#[cfg(test)]
impl ShimRet for Option<ClassId> {
    fn from_fake(v: i64) -> Self {
        u16::try_from(v).ok().filter(|&id| id != 0).map(ClassId::new)
    }
}

/// The keys the scenario editor reads itself: the selection's turns and the sampled height of a paint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EditorKey {
    TurnLeft,
    TurnRight,
    Level,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum IntroFlag {
    InGame,
    LoadingFromGame,
    Campaign,
    ScrollToEnd,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct PlayerInformation {
    pub field: SlotField,
    pub slot: u32,
    pub value: i32,
}

macro_rules! plain_args {
    ($($t:ty),*) => { $(impl ShimArg for $t {})* };
}
plain_args!(
    Chord,
    LobbySeat,
    IntroFlag,
    MouseMode,
    PhysicsTimer,
    EditorKey,
    PlayerInformation,
    LobbyOption,
    LobbyRule,
    LobbySource,
    PlayerKind,
    &HudMessage,
    [i32; 2],
    std::num::NonZeroI32,
    &ee_sim::formations::units::Formation,
    u8,
    u32,
    i32,
    u64,
    i64,
    usize,
    isize,
    f32,
    bool,
    EeScreensShimText<'_>,
    SoundObjectHandle,
    SampleId,
    Option<FormKey>,
    PanelKey,
    UiEvent,
    Option<UiEvent>,
    Option<u32>,
    [Option<UiEvent>; 4],
    HotKey,
    UnitHandle,
    Option<UnitHandle>,
    UnitClassHandle,
    PlayerHandle,
    PlayerId,
    ClassId,
    TechNodeId,
    TechnologyId,
    CalamityId,
    EEImprovementKind,
    CivSource,
    &[u8],
    &[PlayerId],
    &[Vec<u8>],
    DataFile,
    &DataFile,
    &mut DataFile,
    &[[i32; 2]],
    &ee_sim::app::capture::Recording
);

impl ShimArg for &mut Vec<u8> {
    #[cfg(test)]
    fn fake(self, name: &'static str, fake: &mut Fake) {
        if let Some(queue) = fake.texts.get_mut(name).filter(|q| !q.is_empty()) {
            self.extend(queue.remove(0));
        }
    }
}

/// The upgrades as the fake's record shows them: their numbers.
#[cfg(test)]
fn upgrade_numbers(upgrades: &[CivUpgrade]) -> String {
    format!("{:?}", upgrades.iter().map(|upgrade| upgrade.to_record()).collect::<Vec<_>>())
}

impl ShimArg for &[CivUpgrade] {
    #[cfg(test)]
    fn shown(&self) -> String {
        upgrade_numbers(self)
    }
}

impl ShimArg for &mut Vec<CivUpgrade> {
    #[cfg(test)]
    fn shown(&self) -> String {
        upgrade_numbers(self)
    }
}

impl ShimArg for &mut Vec<i32> {}

impl ShimArg for &mut Vec<TechnologyId> {}

impl ShimArg for &mut Vec<Vec<u8>> {
    #[cfg(test)]
    fn fake(self, name: &'static str, fake: &mut Fake) {
        self.append(fake.texts.entry(name).or_default());
    }
}

impl ShimArg for &mut u32 {
    #[cfg(test)]
    fn fake(self, name: &'static str, fake: &mut Fake) {
        if let Some(queue) = fake.outs.get_mut(name).filter(|q| !q.is_empty()) {
            *self = queue.remove(0) as u32;
        }
    }
}

#[cfg(test)]
impl ShimArg for &mut f32 {
    fn fake(self, name: &'static str, fake: &mut Fake) {
        if let Some(queue) = fake.outs.get_mut(name).filter(|q| !q.is_empty()) {
            *self = queue.remove(0) as f32;
        }
    }
}

#[cfg(test)]
impl ShimArg for &mut [f32; 3] {
    fn fake(self, name: &'static str, fake: &mut Fake) {
        for coordinate in self {
            coordinate.fake(name, fake);
        }
    }
}

#[cfg(test)]
impl ShimArg for &crate::lobby::lobby_form::LobbyPlayer {}

#[cfg(test)]
impl ShimArg for &mut bool {
    fn fake(self, name: &'static str, fake: &mut Fake) {
        if let Some(queue) = fake.outs.get_mut(name).filter(|q| !q.is_empty()) {
            *self = queue.remove(0) != 0;
        }
    }
}

#[cfg(test)]
impl ShimRet for ee_base::time::TimeOfDay {
    fn from_fake(_: i64) -> Self {
        Self::default()
    }
}

impl ShimArg for &mut i32 {
    #[cfg(test)]
    fn fake(self, name: &'static str, fake: &mut Fake) {
        if let Some(queue) = fake.outs.get_mut(name).filter(|q| !q.is_empty()) {
            *self = queue.remove(0) as i32;
        }
    }
}

impl ShimArg for EeScreensShimOut<'_> {
    #[cfg(test)]
    fn fake(self, name: &'static str, fake: &mut Fake) {
        self.0.fake(name, fake);
    }
}

/// A shim's answer type (the fake's answers are i64s).
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) trait ShimRet: Sized {
    fn from_fake(v: i64) -> Self;
    /// The fake's next answer of the shim `name`.
    #[cfg(test)]
    fn take(fake: &mut Fake, name: &'static str) -> Self {
        Self::from_fake(fake.next(name))
    }
}

macro_rules! rets {
    ($($t:ty),*) => { $(impl ShimRet for $t { fn from_fake(v: i64) -> Self { v as $t } })* };
}
rets!(u8, u32, i32, u64, i64, usize, isize, f32);

/// The fake's answer is the form's number (0: none).
#[cfg(test)]
impl ShimRet for Option<FormKey> {
    fn from_fake(v: i64) -> Self {
        FormKey::from_word(v as usize)
    }
}

/// The fake's answer is the player's number.
#[cfg(test)]
impl ShimRet for PlayerId {
    fn from_fake(v: i64) -> Self {
        Self::from_index(v as usize).expect("a player's number")
    }
}

/// The fake's answer is the category's number.
#[cfg(test)]
impl ShimRet for ee_sim::unit_ids::EEUnitCategory {
    fn from_fake(v: i64) -> Self {
        Self::from_id(v as u32).unwrap_or_default()
    }
}

/// The fake's answer is the kind's number.
#[cfg(test)]
impl ShimRet for Option<TargetKind> {
    fn from_fake(v: i64) -> Self {
        [TargetKind::Global, TargetKind::Location, TargetKind::Unit].into_iter().find(|&kind| kind as i64 == v)
    }
}

/// The fake's answer is the status code (0: `Ok` of the default value).
#[cfg(test)]
impl ShimRet for ee_base::fs::Result<()> {
    fn from_fake(v: i64) -> Self {
        ee_base::fs::Error::check(v as i32)
    }
}

/// A length: a negative answer is the negated error code, anything else the value.
#[cfg(test)]
impl ShimRet for ee_base::fs::Result<u32> {
    fn from_fake(v: i64) -> Self {
        if v < 0 {
            ee_base::fs::Error::check(-v as i32).map(|()| 0)
        } else {
            Ok(v as u32)
        }
    }
}

/// A found file: a negative answer is the negated error code, anything else the file's name as a number.
#[cfg(test)]
impl ShimRet for ee_base::fs::Result<DataFile> {
    fn from_fake(v: i64) -> Self {
        ee_base::fs::Result::<u32>::from_fake(v).map(|name| DataFile::named(name.to_string().as_bytes()))
    }
}

/// The server's `host\0port` is the fake's next text; without one there is no server.
#[cfg(test)]
impl ShimRet for Option<StatsServer> {
    fn from_fake(_: i64) -> Self {
        None
    }
    fn take(fake: &mut Fake, name: &'static str) -> Self {
        let text = fake.texts.get_mut(name).filter(|q| !q.is_empty())?.remove(0);
        let mut fields = text.split(|&b| b == 0);
        Some(StatsServer::new(fields.next()?, fields.next()?))
    }
}

/// The fake's answer is the mixer's number (0: none).
#[cfg(test)]
impl ShimRet for Option<ConductorId> {
    fn from_fake(v: i64) -> Self {
        ConductorId::from_raw(v as usize)
    }
}

/// The fake's lobby slots are its `players`, one per read.
#[cfg(test)]
impl ShimRet for LobbyPlayer {
    fn from_fake(_: i64) -> Self {
        Self::default()
    }
    fn take(fake: &mut Fake, _: &'static str) -> Self {
        fake.players.pop_front().unwrap_or_default()
    }
}

/// The fake's options are its `options`, the same on each read.
#[cfg(test)]
impl ShimRet for EeScreensLobbyOptionsRecord {
    fn from_fake(_: i64) -> Self {
        Self::default()
    }
    fn take(fake: &mut Fake, _: &'static str) -> Self {
        fake.options
    }
}

impl ShimRet for () {
    fn from_fake(_: i64) -> Self {}
}

#[derive(Default)]
pub(crate) struct RallyPowers {
    pub fanaticism: bool,
    pub jit: bool,
    pub jit_on: bool,
}

#[cfg(test)]
impl ShimRet for RallyPowers {
    fn from_fake(v: i64) -> Self {
        Self { fanaticism: v & 1 != 0, jit: v & 2 != 0, jit_on: v & 4 != 0 }
    }
}

/// The fake's answer is the sound's number (0: none).
#[cfg(test)]
impl ShimRet for Option<SampleId> {
    fn from_fake(v: i64) -> Self {
        SampleId::from_raw(v as u32).filter(|_| v != 0)
    }
}

/// The fake's answer is the instance's number (0: none).
#[cfg(test)]
impl ShimRet for Option<InstanceId> {
    fn from_fake(v: i64) -> Self {
        InstanceId::from_raw(v as u32).filter(|_| v != 0)
    }
}

/// The fake's answer is the handle's raw value (0: none).
#[cfg(test)]
impl ShimRet for Option<ee_audio::sound::managerobj::SoundManagerId> {
    fn from_fake(v: i64) -> Self {
        ee_audio::sound::managerobj::SoundManagerId::from_raw(v as usize)
    }
}

/// The fake's answer is the key's number (0: none).
#[cfg(test)]
impl ShimRet for Option<SoundObjectHandle> {
    fn from_fake(v: i64) -> Self {
        SoundObjectHandle::from_raw(v as usize)
    }
}
impl ShimRet for Option<GameWindow> {
    fn from_fake(v: i64) -> Self {
        GameWindow::from_raw(v as usize)
    }
}

/// The fake's answer is the event's number.
#[cfg(test)]
impl ShimRet for UiEvent {
    fn from_fake(v: i64) -> Self {
        UiEvent::numbered(v as usize)
    }
}

#[cfg(test)]
impl ShimRet for Option<HotKey> {
    fn from_fake(v: i64) -> Self {
        core::num::NonZeroUsize::new(v as usize).map(ee_data::keys::IssuedKey::from_issued)
    }
}

/// The fake's answer is the handle's number (0: none).
#[cfg(test)]
impl ShimRet for Option<UnitHandle> {
    fn from_fake(v: i64) -> Self {
        UnitHandle::from_u64(v as u64)
    }
}

/// The fake's answer is the handle's number (0: none).
#[cfg(test)]
impl ShimRet for Option<PlayerHandle> {
    fn from_fake(v: i64) -> Self {
        PlayerHandle::from_u64(v as u64)
    }
}

/// The fake's answer is the handle's number (0: none).
#[cfg(test)]
impl ShimRet for Option<UnitClassHandle> {
    fn from_fake(v: i64) -> Self {
        UnitClassHandle::from_raw(v as usize)
    }
}

/// The fake's answer is the packed key (0: none).
#[cfg(test)]
impl ShimRet for Option<TechNodeId> {
    fn from_fake(v: i64) -> Self {
        TechNodeId::from_raw(v as u64)
    }
}

/// A key the shim always gives: the test has to answer one.
#[cfg(test)]
impl ShimRet for HotKey {
    fn from_fake(v: i64) -> Self {
        Option::from_fake(v).expect("an answered key")
    }
}

/// (none for 0, else the point (v, v))
#[cfg(test)]
impl ShimRet for Option<Ge2DPoint> {
    fn from_fake(v: i64) -> Self {
        (v != 0).then_some(Ge2DPoint { x: v as f32, y: v as f32 })
    }
}
impl ShimRet for bool {
    fn from_fake(v: i64) -> Self {
        v != 0
    }
}

/// The fake's answers are the coordinates, one after the other.
#[cfg(test)]
impl ShimRet for Ge3DPoint {
    fn from_fake(_: i64) -> Self {
        unreachable!("a point has three answers")
    }
    fn take(fake: &mut Fake, name: &'static str) -> Self {
        let [x, y, z] = std::array::from_fn(|_| fake.next(name) as f32);
        Self::new(x, y, z)
    }
}
/// The fake answers the start, then the direction.
#[cfg(test)]
impl ShimRet for Ge3DLine {
    fn from_fake(_: i64) -> Self {
        unreachable!("a line has six answers")
    }
    fn take(fake: &mut Fake, name: &'static str) -> Self {
        let start = Ge3DPoint::take(fake, name);
        let to = Ge3DPoint::take(fake, name);
        Self { start, direction: ee_base::math::types::GeVector::new(to.x, to.y, to.z) }
    }
}
#[cfg(test)]
impl ShimRet for [i32; 2] {
    fn from_fake(_: i64) -> Self {
        unreachable!("a tile has two coordinates")
    }
    fn take(fake: &mut Fake, name: &'static str) -> Self {
        [i32::take(fake, name), i32::take(fake, name)]
    }
}
/// The presence flag is separate because zero is a valid wall direction.
#[cfg(test)]
impl ShimRet for Option<i64> {
    fn from_fake(_: i64) -> Self {
        unreachable!("a presence flag precedes the value")
    }
    fn take(fake: &mut Fake, name: &'static str) -> Self {
        bool::take(fake, name).then(|| i64::take(fake, name))
    }
}
#[cfg(test)]
impl ShimRet for PointedTile {
    fn from_fake(_: i64) -> Self {
        unreachable!("a tile pick has several answers")
    }
    fn take(fake: &mut Fake, name: &'static str) -> Self {
        let hit = bool::take(fake, name);
        let at = <[i32; 2]>::take(fake, name);
        Self { hit, tile: None, at }
    }
}

/// The fake answers the parts in their order.
#[cfg(test)]
impl<A: ShimRet, B: ShimRet> ShimRet for (A, B) {
    fn from_fake(_: i64) -> Self {
        unreachable!("a pair has two answers")
    }
    fn take(fake: &mut Fake, name: &'static str) -> Self {
        (A::take(fake, name), B::take(fake, name))
    }
}
/// The fake's answer: 0 for none, 1 for false, 2 for true.
#[cfg(test)]
impl ShimRet for Option<bool> {
    fn from_fake(v: i64) -> Self {
        (v != 0).then_some(v == 2)
    }
}
/// The fake answers its texts, all in one call.
#[cfg(test)]
impl ShimRet for Vec<Vec<u8>> {
    fn from_fake(_: i64) -> Self {
        Self::new()
    }
    fn take(fake: &mut Fake, name: &'static str) -> Self {
        fake.texts.remove(name).unwrap_or_default()
    }
}
/// The fake answers the point, then 1 and the height of a tile.
#[cfg(test)]
impl ShimRet for PointPick {
    fn from_fake(_: i64) -> Self {
        unreachable!("a pick has several answers")
    }
    fn take(fake: &mut Fake, name: &'static str) -> Self {
        let point = [f32::take(fake, name), f32::take(fake, name)];
        Self { point, height: bool::take(fake, name).then(|| f32::take(fake, name)) }
    }
}
/// The fake answers 1 and the place of a tile that was hit, then 1 and the height of a tile.
#[cfg(test)]
impl ShimRet for TilePick {
    fn from_fake(_: i64) -> Self {
        unreachable!("a pick has several answers")
    }
    fn take(fake: &mut Fake, name: &'static str) -> Self {
        let tile = bool::take(fake, name).then(|| [i32::take(fake, name), i32::take(fake, name)]);
        Self { tile, height: bool::take(fake, name).then(|| f32::take(fake, name)) }
    }
}

/// The recording fake: every call logged as `name(args)`; answers and out texts from per-shim queues (0 and an
/// empty text once a queue is empty).
#[cfg(test)]
#[derive(Default)]
pub(crate) struct Fake {
    pub log: Vec<String>,
    pub answers: std::collections::BTreeMap<&'static str, Vec<i64>>,
    pub texts: std::collections::BTreeMap<&'static str, Vec<Vec<u8>>>,
    pub outs: std::collections::BTreeMap<&'static str, Vec<i64>>,
    pub players: std::collections::VecDeque<LobbyPlayer>,
    pub options: EeScreensLobbyOptionsRecord,
}

#[cfg(test)]
impl Fake {
    /// The shim `name` answers `values`, one per call.
    pub fn answer(&mut self, name: &'static str, values: &[i64]) -> &mut Self {
        self.answers.entry(name).or_default().extend_from_slice(values);
        self
    }
    /// The shim `name`'s out text is `text` (one per call).
    pub fn text(&mut self, name: &'static str, text: &[u8]) -> &mut Self {
        self.texts.entry(name).or_default().push(text.to_vec());
        self
    }
    /// The shim `name`'s out number is `value` (one per call).
    pub fn out(&mut self, name: &'static str, value: i64) -> &mut Self {
        self.outs.entry(name).or_default().push(value);
        self
    }
    fn next(&mut self, name: &'static str) -> i64 {
        match self.answers.get_mut(name) {
            Some(q) if !q.is_empty() => q.remove(0),
            _ => 0,
        }
    }
    /// The log, each call on its own line.
    pub fn calls(&self) -> String {
        self.log.join("\n")
    }
}

// Only the original call-trace tests need these methods. No live host dispatches
// the toolkit's layout, control creation or button calls any more.
#[cfg(test)]
macro_rules! recorded_calls {
    ($(fn $name:ident($($arg:ident: $ty:ty),*) $(-> $ret:ty)?;)*) => {
        impl Fake {
            $(pub(crate) fn $name(&mut self $(, $arg: $ty)*) $(-> $ret)? {
                let args: Vec<String> = vec![$(format!("{:?}", $arg)),*];
                self.log.push(format!("{}({})", stringify!($name), args.join(", ")));
                ShimRet::take(self, stringify!($name))
            })*
        }
    };
}

#[cfg(test)]
recorded_calls! {
    fn actions_process();
    fn hot_key_new() -> usize;
    fn hot_key_set_key(key: usize, code: u32);
    fn hot_key_set_just_pressed(key: usize, event: Option<UiEvent>);
    fn chat_set_enter_trigger(form: Option<FormKey>, event: Option<UiEvent>);
    fn form_add_hot_key(form: Option<FormKey>, key: usize);
    fn hot_key_delete(key: usize);

    fn upb_disabled(button: usize) -> bool;
    fn upb_base_button_down(button: usize);
    fn upb_update_help(button: usize);
    fn upb_base_copy_data(button: usize) -> i64;
    fn upb_cost_label(button: usize) -> usize;
    fn upb_label_dirty_rect(button: usize, label: usize);
    fn upb_label_copy_data(label: usize) -> i64;
    fn upb_can_upgrade(button: usize, unit: EeScreensShimPtrOut) -> bool;
    fn upb_base_mouse_over(button: usize);
    fn upb_capture(button: usize);
    fn upb_button_down(button: usize);
    fn upb_label_set_dirty(label: usize);
    fn upb_base_set_dirty(button: usize, dirty: bool);

}

/// The production screen host.
#[cfg(not(test))]
pub(crate) struct Ffi;

#[cfg(not(test))]
use crate::civilization::civ_direct;
#[cfg(not(test))]
use crate::civilization::civ_direct2;
#[cfg(not(test))]
use crate::editor::editor_more_direct;
#[cfg(not(test))]
use crate::editor::es_direct;
#[cfg(not(test))]
use crate::iced_ui::hud_model;
#[cfg(not(test))]
use crate::input::input_direct;
#[cfg(not(test))]
use crate::lobby::lobby_form;
#[cfg(not(test))]
use crate::lobby::lobby_form_ffi;
#[cfg(not(test))]
use crate::menu::debug_sound_ffi;
#[cfg(not(test))]
use crate::ui_host::cpp_direct;
#[cfg(not(test))]
use crate::ui_host::fs_direct;
#[cfg(not(test))]
use crate::ui_host::gfx_direct;
#[cfg(not(test))]
use crate::ui_host::hud_controls;
#[cfg(not(test))]
use crate::ui_host::obj_direct;
#[cfg(not(test))]
use crate::ui_host::player_direct;
#[cfg(not(test))]
use crate::ui_host::scr_direct;
#[cfg(not(test))]
use crate::ui_host::scr_rec;
#[cfg(not(test))]
use crate::ui_host::screen_actions;
#[cfg(not(test))]
use crate::ui_host::str_direct;
#[cfg(not(test))]
use crate::ui_host::tech_direct;
#[cfg(not(test))]
use crate::ui_host::tk_direct;
#[cfg(not(test))]
use crate::ui_host::ui_direct;
#[cfg(not(test))]
use crate::ui_runtime::ui_make;
#[cfg(not(test))]
use crate::ui_runtime::uit_direct;
#[cfg(not(test))]
use crate::ui_runtime::uit_globals;
#[cfg(not(test))]
use crate::ui_runtime::uit_lobby;
#[cfg(not(test))]
use crate::ui_runtime::uit_pick;
#[cfg(not(test))]
use crate::ui_runtime::uit_sound;
#[cfg(not(test))]
use crate::ui_runtime::uit_world;

macro_rules! shims {
    ($api:ident $(: $source:ident)? for $host:ty; $( $(@ $world:ident : $borrow:ty ;)* fn $name:ident ( $($arg:ident : $ty:ty),* ) $(-> $ret:ty)? = $($sym:ident)::+ ; )*) => {
        /// The screen operations shared by the game and its recording fake.
        #[allow(clippy::too_many_arguments)]
        #[cfg_attr(test, allow(dead_code))]
        pub(crate) trait $api $(: $source)? {
            $( fn $name(&mut self $(, $arg: $ty)* $(, $world: $borrow)*) $(-> $ret)?; )*
        }

        #[cfg(not(test))]
        impl $api for $host {
            $( fn $name(&mut self $(, $arg: $ty)* $(, $world: $borrow)*) $(-> $ret)? {
                $($sym)::+($($arg,)* $($world),*)
            } )*
        }

        #[cfg(test)]
        impl $api for Fake {
            $( fn $name(&mut self $(, $arg: $ty)* $(, $world: $borrow)*) $(-> $ret)? {
                $(let _=&$world;)*
                let args: Vec<String> = vec![$(ShimArg::shown(&$arg)),*];
                $( ShimArg::fake($arg, stringify!($name), self); )*
                self.log.push(format!("{}({})", stringify!($name), args.join(", ")));
                ShimRet::take(self, stringify!($name))
            } )*
        }
    };
}

shims! {
    Cpp for Ffi;
    // EEScreens.cpp's (game_calls.rs)
    fn set_game_view(left: f32, top: f32, right: f32, bottom: f32) = cpp_direct::set_game_view;
    fn sound_object(id: u32) -> Option<SoundObjectHandle> = screen_actions::sound_object;
    fn sound_load_media(sound: SoundObjectHandle) = screen_actions::sound_load_media;
    fn sound_play(sound: SoundObjectHandle) = screen_actions::sound_play;
    fn sound_hot_key_alarm() -> Option<SoundObjectHandle> = screen_actions::sound_hot_key_alarm;
    fn game_window() -> Option<GameWindow> = obj_direct::game_window;
    fn settings_window_mode() -> u32 = es_direct::settings_window_mode;
    fn window_set_fixed_size(window: GameWindow, fixed: i32) = es_direct::window_set_fixed_size;
    fn window_set_fullscreen(window: GameWindow, full: i32) = es_direct::window_set_fullscreen;
    fn window_client_size(width: EeScreensShimI32Out, height: EeScreensShimI32Out) -> i32 = es_direct::window_client_size;
    fn window_set_size(window: GameWindow, size: [i32;2]) = es_direct::window_set_size;
    fn open_civ_builder() = screen_actions::open_civ_builder;
    @sim_world: &mut ee_sim::World; fn options_from_last_game() = screen_actions::options_from_last_game;
    fn screen_event_new(event: ScreenEvent) -> UiEvent = UiEvent::new;
    fn post_event(event: UiEvent) = es_direct::post_event;
    fn server_paused() -> bool = es_direct::server_paused;
    fn server_pause() = es_direct::server_pause;
    fn post_pause_information(paused: bool) = es_direct::post_pause_information;
    fn intro_set_flag(flag: IntroFlag, value: bool) = crate::menu::scenario_intro::live::set_flag;
    fn intro_get_sound(out: EeScreensShimOut) = crate::menu::scenario_intro::live::sound_name;
    fn sound_set_latency(milliseconds: u32) = es_direct::sound_set_latency;
    fn play_file_once(file: EeScreensShimText) -> Option<InstanceId> = screen_actions::play_file_once;
    fn intro_get_map(out: EeScreensShimOut) = crate::menu::scenario_intro::live::map_name;
    fn intro_open_map() -> bool = crate::menu::scenario_intro::live::has_map;
    fn intro_open_sound() -> bool = crate::menu::scenario_intro::live::has_sound;
    fn intro_forget_scenario() = crate::menu::scenario_intro::live::forget_scenario;
    @sim_world: &mut ee_sim::World; fn options_set_defaults() = es_direct::options_set_defaults;
    @sim_world: &mut ee_sim::World; fn options_set_load_type(load_type: i32) = scr_rec::options_set_load_type;
    @sim_world: &mut ee_sim::World; fn options_campaign_difficulty() = es_direct::options_campaign_difficulty;
    @sim_world: &mut ee_sim::World; fn options_campaign_name() = es_direct::options_campaign_name;
    @sim_world: &mut ee_sim::World; fn options_campaign_checksum() = es_direct::options_campaign_checksum;
    @sim_world: &mut ee_sim::World; fn options_campaign_scenario() = es_direct::options_campaign_scenario;
    @sim_world: &mut ee_sim::World; fn options_campaign_first_map() = es_direct::options_campaign_first_map;
    fn load_scenario_name_from_intro() = es_direct::load_scenario_name_from_intro;
    @sim_world: &mut ee_sim::World; fn options_map_type_from_intro() = es_direct::options_map_type_from_intro;
    @sim_world: &mut ee_sim::World; fn options_set_multiplayer(multiplayer: bool) = scr_rec::options_set_multiplayer;
    fn delete_communications() = screen_actions::delete_communications;
    @world_cell: &'static crate::sim_world::WorldCell; fn new_local_server() = screen_actions::new_local_server;
    fn server_start_threads() = es_direct::server_start_threads;
    fn server_set_load_responses(value: bool) = es_direct::server_set_load_responses;
    fn server_stop_ping() = es_direct::server_stop_ping;
    fn server_set_load_state(value: bool) = es_direct::server_set_load_state;
    @sim_world: &ee_sim::World; fn set_local_player_out(value: bool) = es_direct::set_local_player_out;
    fn send_scenario_start_loading() = es_direct::send_scenario_start_loading;
    fn campaign_background_image(out: EeScreensShimOut) = es_direct::campaign_background_image;
    fn scenario_prefix(out: EeScreensShimOut) = str_direct::scenario_prefix;
    fn data_find_file(file: EeScreensShimText) -> ee_base::fs::Result<DataFile> = fs_direct::data_find_file;
    fn campaign_set_difficulty(level: i32) = es_direct::campaign_set_difficulty;
    fn set_difficulty_level(level: i32) = es_direct::set_difficulty_level;
    fn set_difficulty_level2(level: i32) = es_direct::set_difficulty_level2;
    @sim_world: &mut ee_sim::World; fn options_set_difficulty(level: i32) = scr_rec::options_set_difficulty;
    fn post_remove_host() = screen_actions::post_remove_host;
    fn server_allow_new_players(allow: bool) = es_direct::server_allow_new_players;
    fn server_set_loading() = es_direct::server_set_loading;
    @sim_world: &ee_sim::World; fn send_full_player(seat: LobbySeat) = es_direct::send_full_player;
    @sim_world: &ee_sim::World; fn find_generator(source: LobbySource, line: EeScreensShimULongOut) -> i32 = lobby_form_ffi::find_generator;
    fn server_refuse_boot(player: &crate::lobby::lobby_form::LobbyPlayer) = es_direct::server_refuse_boot;
    fn lobby_keep_save(header: SaveHeader) = lobby_form_ffi::keep_save;
    @world_cell: &crate::sim_world::WorldCell; fn physics_timer(timer: PhysicsTimer) = es_direct::physics_timer;
    fn post_enter_scenario_editor() = es_direct::post_enter_scenario_editor;
    fn post_user_pause() = screen_actions::post_user_pause;
    fn form_music(screen: ScreenId, out: EeScreensShimOut) = scr_direct::form_music;
    fn form_set_music(screen: ScreenId, text: EeScreensShimText) = scr_direct::form_set_music;
    @sim_world: &mut ee_sim::World; fn manager_pop() = scr_direct::manager_pop;
    @sim_world: &mut ee_sim::World; fn manager_swap(screen: ScreenId) = scr_direct::manager_swap;
    fn save_main_game_form() = crate::menu::scenario_intro::live::keep_game_form;
    // EEScreens.cpp's texts (game_texts.rs)
    fn display_rasterizer_count() -> u32 = es_direct::display_rasterizer_count;
    fn display_rasterizer_name(index: u32, out: EeScreensShimOut) = es_direct::display_rasterizer_name;
    fn display_screen_count(rasterizer: u32) -> u32 = es_direct::display_screen_count;
    fn display_screen_name(rasterizer: u32, screen: u32, out: EeScreensShimOut) = es_direct::display_screen_name;
    fn rasterizer_count() -> u32 = es_direct::rasterizer_count;
    fn rasterizer_name(index: u32, out: EeScreensShimOut) = es_direct::rasterizer_name;
    fn data_add_archive(file: &DataFile) = fs_direct::data_add_archive;
    fn set_data_paths() = cpp_direct::set_data_paths;
    fn scenario_extension(out: EeScreensShimOut) = str_direct::scenario_extension;
    @sim_world: &ee_sim::World; fn header_new() -> SaveHeader = fs_direct::header_new;
    @sim_world: &ee_sim::World; fn header_load(header: &mut SaveHeader, file: &mut DataFile) -> i32 = es_direct::header_load;
    fn header_set_versions(header: &mut SaveHeader) = crate::gamecpp::server::set_header_versions;
    fn campaign_update_checksum() = es_direct::campaign_update_checksum;
    fn intro_media_from_header(header: &SaveHeader) = screen_actions::intro_media_from_header;
    fn intro_prefix_media() = crate::menu::scenario_intro::live::prefix_media;
    fn intro_set_scenario(name: EeScreensShimText) = crate::menu::scenario_intro::live::set_scenario;
    @sim_world: &mut ee_sim::World; @world_cell: &crate::sim_world::WorldCell; fn parse_cheat(text: EeScreensShimText, code: EeScreensShimLongOut, parameter: EeScreensShimLongOut) = screen_actions::parse_cheat;
    fn send_cheat(code: std::num::NonZeroI32, parameter: i32) = es_direct::send_cheat;
    fn last_auto_save(out: EeScreensShimOut) = es_direct::last_auto_save;
    fn last_quick_save(out: EeScreensShimOut) = es_direct::last_quick_save;
    fn open_save_game_file(name: EeScreensShimText, directory: EeScreensShimText) -> ee_base::fs::Result<DataFile> = screen_actions::open_save_game_file;
    fn post_load_saved_game(file: DataFile) = screen_actions::post_load_saved_game;
    fn display_message(text: EeScreensShimText, flag: bool) = scr_direct::display_message;
    fn campaign_extension(out: EeScreensShimOut) = str_direct::campaign_extension;
    fn campaign_error_reset() = screen_actions::campaign_error_reset;
    fn campaign_load(file: EeScreensShimText) -> bool = screen_actions::campaign_load;
    fn send_connection_request(name: EeScreensShimText) = screen_actions::send_connection_request;
    fn startup_file_opens(directory: EeScreensShimText, name: EeScreensShimText) -> bool = fs_direct::startup_file_opens;
    fn data_file_open(file: &mut DataFile) -> ee_base::fs::Result<()> = fs_direct::data_file_open;
    @sim_world: &ee_sim::World; fn validate_save_game(file: &mut DataFile, why: EeScreensShimOut) -> bool = es_direct::validate_save_game;
    @sim_world: &mut ee_sim::World; fn lobby_options_set_defaults() = es_direct::lobby_options_set_defaults;
    @sim_world: &mut ee_sim::World; fn lobby_options_set_load_type(load_type: i32) = es_direct::lobby_options_set_load_type;
    @sim_world: &mut ee_sim::World; fn lobby_options_set_map_type(file: EeScreensShimText) = es_direct::tp_le_map_type;
    fn load_saved_game_name_from_file(name: EeScreensShimText) = es_direct::load_saved_game_name_from_file;
    @sim_world: &mut ee_sim::World; fn game_state_single() = es_direct::game_state_single;
    @sim_world: &mut ee_sim::World; fn set_game_state_load_type(load_type: i32) = es_direct::set_game_state_load_type;
    fn load_scenario_name_from_file(name: EeScreensShimText) = es_direct::load_scenario_name_from_file;
    fn pgs_send(host: EeScreensShimText, port: u32, payload: EeScreensShimText) = screen_actions::pgs_send;
    // EEScreens.cpp's more calls (game_calls_more.rs)
    fn post_player_event() = screen_actions::post_player_event;
    @world_cell: &crate::sim_world::WorldCell; fn camera_set_changed() = crate::gamecpp::camera_io::set_changed;
    @sim_world: &mut ee_sim::World; @world_cell: &crate::sim_world::WorldCell; fn camera_set_location(x: f32, y: f32, z: f32, flag1: bool, flag2: bool) = crate::gamecpp::camera_io::camera_set_location;
    @sim_world: &mut ee_sim::World; fn sc_mg_clear_ghosts(form: Option<FormKey>) = uit_direct::sc_mg_clear_ghosts;
    fn media_dump_open(replace: bool) -> ee_base::fs::Result<DataFile> = fs_direct::media_dump_open;
    fn add_chat_log(text: EeScreensShimText, value: i32) = es_direct::add_chat_log;
    @sim_world: &mut ee_sim::World; @world_cell: &crate::sim_world::WorldCell; fn world_dump_media(file: &mut DataFile, leaks: bool) = es_direct::world_dump_media;
    @sim_world: &ee_sim::World; fn send_enter_shift() = es_direct::send_enter_shift;
    @sim_world: &ee_sim::World; fn send_exit_shift() = es_direct::send_exit_shift;
    @sim_world: &mut ee_sim::World; fn world_move_player_to_editor() = screen_actions::world_move_player_to_editor;
    fn time_of_day() -> ee_base::time::TimeOfDay = crate::gamecpp::time_of_day;
    fn saved_game_extension(out: EeScreensShimOut) = str_direct::saved_game_extension;
    fn settings_set_last_quick_save(name: EeScreensShimText) = es_direct::settings_set_last_quick_save;
    fn preferences_save() = crate::gamecpp::preferences::save_g_prefs;
    fn send_save_to_all(name: EeScreensShimText) = es_direct::send_save_to_all;
    @sim_world: &ee_sim::World; fn current_player() -> Option<PlayerHandle> = uit_world::mg_current_player;
    @sim_world: &ee_sim::World; fn current_lead_unit() -> Option<UnitHandle> = scr_rec::current_lead_unit;
    @sim_world: &mut ee_sim::World; @world_cell: &crate::sim_world::WorldCell; fn camera_follow(unit: Option<UnitHandle>, follow: bool) = crate::gamecpp::camera_io::camera_follow;
    @sim_world: &mut ee_sim::World; fn main_group_selected_unit() -> Option<UnitHandle> = screen_actions::main_group_selected_unit;
    @sim_world: &ee_sim::World; fn unit_has_complex(unit: UnitHandle) -> bool = uit_direct::sh_unit_has_complex;
    @sim_world: &ee_sim::World; fn unit_class_command(unit: UnitHandle, index: u32) -> u32 = scr_rec::unit_class_command;
    fn send_change_formation(formation: &ee_sim::formations::units::Formation) = es_direct::send_change_formation;
    fn main_form_close_menu(menu: UnitMenu) = scr_direct::main_form_close_menu;
    @sim_world: &mut ee_sim::World; fn selected_group_take_formation(formation: ee_sim::formations::units::Formation) = screen_actions::selected_group_take_formation;
    fn pgs_campaign_first_from_civ() = es_direct::pgs_campaign_first_from_civ;
    fn pgs_campaign_description() = es_direct::pgs_campaign_description;
    fn pgs_campaign_is_demo() -> bool = es_direct::pgs_campaign_is_demo;
    fn pgs_campaign_is_learning() -> bool = es_direct::pgs_campaign_is_learning;
    fn pgs_campaign_set_all_open(open: bool) = es_direct::pgs_campaign_set_all_open;
    fn pgs_campaign_set_name(name: EeScreensShimText) = es_direct::pgs_campaign_set_name;
    fn pgs_campaign_set_first(name: EeScreensShimText) = es_direct::pgs_campaign_set_first;
    fn pgs_campaign_set_description(text: EeScreensShimText) = es_direct::pgs_campaign_set_description;
    fn civ_request_send(player: PlayerId, name: EeScreensShimText, upgrades: &[CivUpgrade]) = civ_direct2::civ_request_send;
    @sim_world: &mut ee_sim::World; @world_cell: &crate::sim_world::WorldCell; fn civ_request_run(player: PlayerId, name: EeScreensShimText, upgrades: &[CivUpgrade]) = civ_direct2::civ_request_run;
    fn comms_multiplayer() -> bool = es_direct::comms_multiplayer;
    @sim_world: &mut ee_sim::World; fn random_map_options() = lobby_form_ffi::random_map_options;
    // EEUserInterface.cpp's (ui_calls.rs)
    @world_cell: &crate::sim_world::WorldCell; fn gfx_post_pause() = gfx_direct::post_pause;
    @world_cell: &crate::sim_world::WorldCell; fn gfx_paused() -> bool = uit_direct::gfx_paused;
    @world_cell: &crate::sim_world::WorldCell; fn gfx_wait_paused(paused: bool) = gfx_direct::wait_paused;
    fn sleep(milliseconds: u32) = obj_direct::sleep;
    fn game_window_width() -> u32 = obj_direct::game_window_width;
    fn game_window_height() -> u32 = obj_direct::game_window_height;
    @sim_world: &mut ee_sim::World; fn change_game_screen(width: u32, height: u32, flag: bool) = crate::ui_runtime::ui_manager_ffi::change_game_screen;
    fn manager_relayout_all() = input_direct::manager_relayout_all;
    @sim_world: &ee_sim::World; fn mini_map() -> bool = crate::rts::minimap::installed;
    @sim_world: &mut ee_sim::World; fn mini_map_redraw_all() = crate::gamecpp::minimap::minimap_redraw_all;
    fn menu_width() -> u32 = obj_direct::menu_width;
    fn menu_height() -> u32 = hud_controls::menu_height;
    @sim_world: &mut ee_sim::World; fn civ_choice_push() = crate::civilization::civ_choice_ffi::push;
    fn keyboard_refresh() = input_direct::keyboard_refresh;
    @world_cell: &crate::sim_world::WorldCell; fn mouse_refresh_and_update() = input_direct::mouse_refresh_and_update;
    @sim_world: &mut ee_sim::World; fn manager_update_ui() = input_direct::manager_update_ui;
    fn lobby_shown() -> bool = crate::lobby::entry::lobby_shown;
    @world_cell: &crate::sim_world::WorldCell; fn ui_resume_graphics() = hud_controls::ui_resume_graphics;
    @sim_world: &mut ee_sim::World; @world_cell: &crate::sim_world::WorldCell; fn player_register_herds(player: PlayerId) = hud_controls::player_register_herds;
    @sim_world: &mut ee_sim::World; @world_cell: &crate::sim_world::WorldCell; fn player_assign_herds(player: PlayerId) = hud_controls::player_assign_herds;
    @sim_world: &mut ee_sim::World; @world_cell: &crate::sim_world::WorldCell; fn player_register_towns(player: PlayerId) = hud_controls::player_register_towns;
    @sim_world: &mut ee_sim::World; @world_cell: &crate::sim_world::WorldCell; fn player_assign_towns(player: PlayerId) = hud_controls::player_assign_towns;
    @sim_world: &mut ee_sim::World; fn mini_map_redraw() = crate::gamecpp::minimap::minimap_redraw;
    @world_cell: &crate::sim_world::WorldCell; fn ambient_enable_from_settings() = crate::gamecpp::ambient_io::set_enabled_by_preference;
    @world_cell: &crate::sim_world::WorldCell; fn ambient_restart() = crate::gamecpp::ambient_io::restart;
    @sim_world: &mut ee_sim::World; fn select_default_scenario(name: EeScreensShimText) = uit_direct::select_default_scenario;
    fn server_set_humans(humans: u32) = hud_controls::server_set_humans;
    fn server_set_multiplayer(multiplayer: bool) = hud_controls::server_set_multiplayer;
    fn mouse_resume() = input_direct::mouse_resume;
    fn keyboard_resume() = input_direct::keyboard_resume;
    fn mouse_suspend() = input_direct::mouse_suspend;
    fn keyboard_suspend() = input_direct::keyboard_suspend;
    fn set_locale_all(locale: EeScreensShimText) = tk_direct::set_locale_all;
    @world_cell: &crate::sim_world::WorldCell; fn gfx_push_ui_render_object() = gfx_direct::push_ui_render_object;
    @world_cell: &crate::sim_world::WorldCell; fn gfx_post_resume() = gfx_direct::post_resume;
    @sim_world: &mut ee_sim::World; @world_cell: &crate::sim_world::WorldCell; fn gfx_release_scene() = gfx_direct::release_scene;
    @world_cell: &crate::sim_world::WorldCell; fn gfx_wait_for_queue() = gfx_direct::wait_for_queue;
    @sim_world: &mut ee_sim::World; @world_cell: &crate::sim_world::WorldCell; fn physics_init() = cpp_direct::physics_init;
    @world_cell: &'static crate::sim_world::WorldCell; fn new_client() = screen_actions::new_client;
    fn client_start_threads() = hud_controls::client_start_threads;
    fn post_boot_client(message: Option<u32>) = screen_actions::post_boot_client;
    @world_cell: &crate::sim_world::WorldCell; fn music_pause() = screen_actions::music_pause;
    @world_cell: &crate::sim_world::WorldCell; fn ambient_stop_sounds() = crate::gamecpp::ambient_io::stop_sounds;
    @world_cell: &crate::sim_world::WorldCell; fn ambient_pause() = crate::gamecpp::ambient_io::pause;
    @sim_world: &mut ee_sim::World; fn civ_builder_button_blinking(blinking: bool) = uit_globals::civ_builder_button_blinking;
    fn post_editor_quick_load() = editor_more_direct::post_editor_quick_load;
    fn set_quit_flag() = crate::lobby::entry::set_quit_flag;
    fn conductor_volume() -> f32 = screen_actions::conductor_volume;
    fn sound_manager() -> Option<ee_audio::sound::managerobj::SoundManagerId> = uit_globals::sound_manager;
    fn master_volume() -> f32 = uit_sound::master_volume;
    // the window events' (window_events_calls.rs)
    fn ui_has_keyboard() -> bool = input_direct::ui_has_keyboard;
    fn ui_has_mouse() -> bool = input_direct::ui_has_mouse;
    @world_cell: &crate::sim_world::WorldCell; fn ui_has_window_and_mouse() -> bool = input_direct::ui_has_window_and_mouse;
    @world_cell: &crate::sim_world::WorldCell; fn ui_has_window() -> bool = obj_direct::ui_has_window;
    fn ui_lobby_open() -> bool = crate::lobby::entry::lobby_open;
    fn ui_lobby_shutdown() = crate::lobby::entry::lobby_shutdown;
    fn ui_set_music_volume(volume: f32) = screen_actions::ui_set_music_volume;
    fn ui_set_master_volume(volume: f32) = uit_sound::ui_set_master_volume;
    fn ui_mute(muted: bool) = tk_direct::ui_mute;
    @world_cell: &crate::sim_world::WorldCell; fn ui_center_mouse() = tk_direct::ui_center_mouse;
    @world_cell: &crate::sim_world::WorldCell; fn ui_place_mouse(x: i32, y: i32) -> bool = tk_direct::ui_place_mouse;
    fn ui_mute_in_background() -> bool = uit_direct::ui_mute_in_background;
    fn ui_full_screen() -> bool = obj_direct::ui_full_screen;
    fn ui_minimize() = tk_direct::ui_minimize;
    // EEUIFMainGame.cpp's (main_form_calls.rs)
    @sim_world: &mut ee_sim::World; fn mf_set_ui_state(rec: &FormCallHead, mode: MouseMode) = hud_controls::mf_set_ui_state;
    fn mf_has_wall(rec: &FormCallHead) -> bool = uit_direct::mf_has_wall;
    @sim_world: &mut ee_sim::World; fn mf_wall_cancel(rec: &FormCallHead) = uit_direct::mf_wall_cancel;
    @sim_world: &mut ee_sim::World; fn mf_gate_cancel(rec: &FormCallHead) = uit_direct::mf_gate_cancel;
    fn mouse_left_just_pressed() -> bool = input_direct::mouse_left_just_pressed;
    fn mouse_left_down() -> bool = input_direct::mouse_left_down;
    fn mouse_left_just_unpressed() -> bool = input_direct::mouse_left_just_unpressed;
    fn mouse_right_just_pressed() -> bool = input_direct::mouse_right_just_pressed;
    fn mouse_right_down() -> bool = input_direct::mouse_right_down;
    fn mouse_right_just_unpressed() -> bool = input_direct::mouse_right_just_unpressed;
    fn key_shift_value() -> i32 = input_direct::key_shift_value;
    fn map_shift_value() -> i32 = input_direct::map_shift_value;
    fn key_state(key: ee_base::lle_enums::KeyCode) -> Option<ee_base::input::devices::KeyState> = input_direct::key_state;
    fn rasterizer_view_contains(x: f32, y: f32) -> bool = obj_direct::rasterizer_view_contains;
    fn view_contains(x: f32, y: f32) -> bool = obj_direct::view_contains;
    @sim_world: &ee_sim::World; fn picked_owned_by_current(rec: &FormCallHead) -> bool = hud_controls::picked_owned_by_current;
    @sim_world: &ee_sim::World; fn picked_owner_hostile(rec: &FormCallHead) -> bool = player_direct::picked_owner_hostile;
    @sim_world: &ee_sim::World; fn picked_seen_by_current(rec: &FormCallHead) -> bool = screen_actions::picked_seen_by_current;
    @sim_world: &ee_sim::World; fn mf_first_from_group(rec: &mut FormCallHead) -> bool = hud_controls::mf_first_from_group;
    fn mf_first_clear(rec: &mut FormCallHead) = uit_direct::mf_first_clear;
    @sim_world: &ee_sim::World; fn mf_first_selected(rec: &mut FormCallHead) -> bool = screen_actions::mf_first_selected;
    fn mf_has_first(rec: &FormCallHead) -> bool = uit_direct::mf_has_first;
    @sim_world: &ee_sim::World; fn first_distance_squared(rec: &FormCallHead, x: f32, y: f32, z: f32) -> f32 = screen_actions::first_distance_squared;
    @sim_world: &ee_sim::World; fn first_min_range(rec: &FormCallHead) -> f32 = hud_controls::first_min_range;
    @sim_world: &mut ee_sim::World; fn player_add_event(tile: [i32; 2], message: u32) = screen_actions::player_add_event;
    @sim_world: &ee_sim::World; fn ghost_count(rec: &FormCallHead) -> u32 = uit_globals::ghost_count;
    @sim_world: &ee_sim::World; fn ghost_can_place(rec: &FormCallHead, ghost: u32) -> bool = uit_direct::ghost_can_place;
    @sim_world: &ee_sim::World; fn ghost_is_farm(rec: &FormCallHead, ghost: u32) -> bool = uit_direct::ghost_is_farm;
    @sim_world: &ee_sim::World; fn ghost_tile(rec: &FormCallHead, ghost: u32) -> [i32; 2] = uit_direct::ghost_tile;
    fn build_set_queued(rec: &FormCallHead, queued: bool) = uit_direct::build_set_queued;
    @sim_world: &mut ee_sim::World; fn build_at(rec: &FormCallHead, x: f32, y: f32) = hud_controls::build_at;
    @sim_world: &ee_sim::World; fn hack_update(rec: &FormCallHead, x: f32, y: f32) = hud_controls::hack_update;
    fn hack_point(rec: &FormCallHead, x: f32, y: f32) = hud_controls::hack_point;
    @sim_world: &ee_sim::World; fn hack_place(rec: &FormCallHead, x: f32, y: f32) = hud_controls::hack_place;
    fn mf_mouse_x(rec: &FormCallHead) -> f32 = obj_direct::mf_mouse_x;
    fn mf_mouse_y(rec: &FormCallHead) -> f32 = obj_direct::mf_mouse_y;
    @sim_world: &ee_sim::World; fn cinematic_ending() -> bool = screen_actions::cinematic_ending;
    fn post_cinematic_screen_shot() = ui_make::post_cinematic_screen_shot;
    @sim_world: &mut ee_sim::World; fn mf_start_selection(rec: &FormCallHead) = screen_actions::mf_start_selection;
    @sim_world: &mut ee_sim::World; fn mf_start_command(rec: &FormCallHead) = screen_actions::mf_start_command;
    @sim_world: &mut ee_sim::World; fn mf_wall_build(rec: &FormCallHead) = uit_direct::mf_wall_build;
    @sim_world: &mut ee_sim::World; fn mf_gate_build(rec: &FormCallHead, x: f32, y: f32, direction: i32) = uit_direct::mf_gate_build;
    @sim_world: &mut ee_sim::World; fn mf_gate_create_ghost(rec: &FormCallHead) = hud_controls::mf_gate_create_ghost;
    @sim_world: &mut ee_sim::World; fn gate_preview(rec:&FormCallHead,x: f32, y: f32, direction: EeScreensShimLongOut) = screen_actions::gate_preview;
    @sim_world: &mut ee_sim::World; fn mf_wall_update(rec: &FormCallHead) = screen_actions::mf_wall_update;
    @sim_world: &mut ee_sim::World; fn mf_gate_update(rec: &FormCallHead) = screen_actions::mf_gate_update;
    fn mf_group_reset(rec: &FormCallHead) = hud_controls::mf_group_reset;
    @sim_world: &mut ee_sim::World; fn mf_group_refresh(rec: &FormCallHead) = hud_controls::mf_group_refresh;
    fn mf_current_group(rec: &FormCallHead) -> MainPanel = uit_direct::mf_current_group;
    @sim_world: &ee_sim::World; fn refresh_statistics() = crate::hud::statistics::refresh;
    @sim_world: &ee_sim::World; fn select_statistics() = crate::hud::statistics::select;
    @sim_world: &mut ee_sim::World; fn mf_group_wants_refresh(rec: &FormCallHead) -> bool = hud_controls::mf_group_wants_refresh;
    @sim_world: &mut ee_sim::World; fn mf_pick(rec: &mut FormCallHead) -> bool = tk_direct::mf_pick;
    @sim_world: &ee_sim::World; fn mf_picked_is_wall(rec: &FormCallHead) -> bool = uit_direct::mf_picked_is_wall;
    @sim_world: &ee_sim::World; fn mf_picked_tile(rec: &FormCallHead) -> [i32; 2] = uit_direct::mf_picked_tile;
    @sim_world: &ee_sim::World; @world_cell: &crate::sim_world::WorldCell; fn mouse_tile() -> [i32; 2] = screen_actions::mouse_tile;
    @sim_world: &mut ee_sim::World; fn mf_picked_dereference(rec: &FormCallHead) = obj_direct::mf_picked_dereference;
    fn mf_picked_clear(rec: &mut FormCallHead) = uit_direct::mf_picked_clear;
    @sim_world: &mut ee_sim::World; fn mf_form_gate_create_ghost(rec: &FormCallHead) = hud_controls::mf_form_gate_create_ghost;
    @sim_world: &mut ee_sim::World; fn gate_preview_at_mouse(rec:&FormCallHead,direction: EeScreensShimLongOut) = screen_actions::gate_preview_at_mouse;
    fn mf_wall_start_x(rec: &FormCallHead) -> f32 = uit_direct::mf_wall_start_x;
    fn mf_wall_start_y(rec: &FormCallHead) -> f32 = uit_direct::mf_wall_start_y;
    fn mf_info_set_text(rec: &FormCallHead) = tk_direct::mf_info_set_text;
    @sim_world: &ee_sim::World; fn mf_info_has_button(rec: &FormCallHead) -> bool = screen_actions::mf_info_has_button;
    @sim_world: &ee_sim::World; fn mf_info_portrait_id(rec: &FormCallHead) -> i64 = screen_actions::mf_info_portrait_id;
    fn mf_info_load_sound(rec: &FormCallHead) -> Option<SampleId> = screen_actions::mf_info_load_sound;
    fn mf_poll_new(rec: &FormCallHead, milliseconds: u32) = hud_controls::mf_poll_new;
    fn mf_poll_start(rec: &FormCallHead) = hud_controls::mf_poll_start;
    fn game_size_width() -> u32 = obj_direct::game_size_width;
    fn game_size_height() -> u32 = obj_direct::game_size_height;
    fn mf_scroll_new(rec: &FormCallHead) = hud_controls::mf_scroll_new;
    fn mf_scroll_set_edges(rec: &FormCallHead, left: f32, top: f32, right: f32, bottom: f32) = screen_actions::mf_scroll_set_edges;
    fn mf_mouse_click_new(rec: &FormCallHead) = hud_controls::mf_mouse_click_new;
    fn mf_lasso_new(rec: &FormCallHead) = hud_controls::mf_lasso_new;
    fn mf_build_new(rec: &FormCallHead) = hud_controls::mf_build_new;
    fn mf_calamity_new(rec: &FormCallHead) = hud_controls::mf_calamity_new;
    fn mf_add_hot_key(rec: &FormCallHead, chord: Chord, events: [Option<UiEvent>; 4], always: bool) = tk_direct::mf_add_hot_key;
    @sim_world: &ee_sim::World; fn mf_unit_load(rec: &mut FormCallHead, unit: u32) = uit_direct::mf_unit_load;
    @sim_world: &ee_sim::World; fn mf_unit(rec: &FormCallHead) -> Option<UnitHandle> = uit_direct::mf_unit;
    @sim_world: &mut ee_sim::World; fn mf_ghost_of_node(rec: &FormCallHead) = screen_actions::mf_ghost_of_node;
    @sim_world: &mut ee_sim::World; fn mf_ghost_of_calamity(rec: &FormCallHead) = screen_actions::mf_ghost_of_calamity;
    fn mf_gate_set_technology(rec: &FormCallHead, technology: TechnologyId) = uit_direct::mf_gate_set_technology;
    @sim_world: &ee_sim::World; fn mf_gate_wall_type_from_node(rec: &FormCallHead) = hud_controls::mf_gate_wall_type_from_node;
    @sim_world: &mut ee_sim::World; fn mf_gate_initialize(rec: &FormCallHead) = uit_direct::mf_gate_initialize;
    fn mf_wall_set_technology(rec: &FormCallHead, technology: TechnologyId) = uit_direct::mf_wall_set_technology;
    @sim_world: &mut ee_sim::World; fn mf_wall_initialize(rec: &FormCallHead) = uit_direct::mf_wall_initialize;
    @sim_world: &ee_sim::World; fn selected_count() -> u32 = uit_world::selected_count;
    @sim_world: &ee_sim::World; fn mf_caster_first(rec: &mut FormCallHead) = hud_controls::mf_caster_first;
    fn mf_caster_clear(rec: &mut FormCallHead) = uit_direct::mf_caster_clear;
    fn mf_has_caster(rec: &FormCallHead) -> bool = uit_direct::mf_has_caster;
    fn mf_calamity_set(rec: &FormCallHead, technology: TechnologyId) = hud_controls::mf_calamity_set;
    @sim_world: &ee_sim::World; fn mf_calamity_set_caster(rec: &FormCallHead) = hud_controls::mf_calamity_set_caster;
    @sim_world: &ee_sim::World; fn mf_calamity_target_kind(rec: &FormCallHead) -> Option<TargetKind> = hud_controls::mf_calamity_target_kind;
    @world_cell: &crate::sim_world::WorldCell; fn mouse_shift_off() = uit_direct::mouse_shift_off;
    @world_cell: &crate::sim_world::WorldCell; fn mouse_set_bounds(left: f32, top: f32, right: f32, bottom: f32) = tk_direct::mouse_set_bounds;
    fn server_unpause() = hud_controls::server_unpause;
    @world_cell: &crate::sim_world::WorldCell; fn has_graphics() -> bool = gfx_direct::has_graphics;
    @world_cell: &crate::sim_world::WorldCell; fn gfx_clear_render_objects() = gfx_direct::clear_render_objects;
    @sim_world: &mut ee_sim::World; fn mf_main_group_open(rec: &FormCallHead) = hud_controls::mf_main_group_open;
    fn mf_main_group_clear_l20(rec: &FormCallHead) = hud_controls::mf_main_group_clear_l20;
    @world_cell: &crate::sim_world::WorldCell; fn post_graphics_all() = gfx_direct::post_graphics_all;
    @world_cell: &crate::sim_world::WorldCell; fn gfx_fade_in(value: u32) = gfx_direct::fade_in;
    fn mf_fps(rec: &FormCallHead) -> f32 = screen_actions::mf_fps;
    // EEUIShell.cpp's (shell_calls.rs)
    fn sound_unload_media(sound: SoundObjectHandle) = hud_controls::sound_unload_media;
    @sim_world: &ee_sim::World; fn selected_first_unit() -> Option<UnitHandle> = uit_world::selected_first_unit;
    @sim_world: &ee_sim::World; fn saved_group_first_unit(index: u32) -> Option<UnitHandle> = uit_world::saved_group_first_unit;
    fn send_saved_group_select(group: u32, center_camera: bool) = hud_controls::send_saved_group_select;
    fn send_saved_group_add_selection(group: u32) = hud_controls::send_saved_group_add_selection;
    fn send_saved_group_create(group: u32) = hud_controls::send_saved_group_create;
    fn send_saved_group_clear(group: u32) = hud_controls::send_saved_group_clear;
    @sim_world: &ee_sim::World; fn unit_stats_icon(unit: UnitHandle) -> Option<i32> = uit_direct::unit_stats_icon;
    @sim_world: &ee_sim::World; fn pick_tile_xy(x: f32, y: f32) -> TilePick = uit_pick::pick_tile_xy;
    @sim_world: &ee_sim::World; fn pick_map_location(x: f32, y: f32) -> PointPick = uit_pick::pick_map_location;
    @sim_world: &ee_sim::World; fn pick_unit_or_tile(x: f32, y: f32) -> PointPick = uit_pick::pick_unit_or_tile;
    @sim_world: &ee_sim::World; fn map_tile_height(x: u32, y: u32, height: &mut f32) -> bool = screen_actions::map_tile_height;
    fn view_left() -> f32 = obj_direct::view_left;
    fn view_top() -> f32 = obj_direct::view_top;
    fn view_right() -> f32 = obj_direct::view_right;
    fn view_bottom() -> f32 = obj_direct::view_bottom;
    // EEUIManager.cpp's (ui_manager_calls.rs)
    @sim_world: &mut ee_sim::World; fn um_attach_forms() = crate::ui_runtime::ui_objects_ffi::manager_forms;
    fn um_music() = screen_actions::um_music;
    @sim_world: &mut ee_sim::World; fn um_load_database() = screen_actions::um_load_database;
    @sim_world: &mut ee_sim::World; fn um_set_in_editor() = uit_direct::um_set_in_editor;
    @sim_world: &mut ee_sim::World; fn um_clear_multiplayer() = uit_direct::um_clear_multiplayer;
    fn comms_present() -> bool = uit_globals::comms_present;
    fn comms_delete() = screen_actions::delete_communications;
    @world_cell: &'static crate::sim_world::WorldCell; fn um_new_server() = screen_actions::new_local_server;
    fn server_clear_load_responses() = hud_controls::server_clear_load_responses;
    @sim_world: &mut ee_sim::World; fn lobby_set_map_size(value: u32) = uit_lobby::lobby_set_map_size;
    @sim_world: &mut ee_sim::World; fn lobby_set_load_type(value: u32) = uit_lobby::lobby_set_load_type;
    @sim_world: &mut ee_sim::World; fn lobby_set_epoch_prehistoric() = uit_lobby::lobby_set_epoch_prehistoric;
    @sim_world: &mut ee_sim::World; fn lobby_set_variant(value: u32) = uit_lobby::lobby_set_variant;
    fn um_player_name(id: u32, out: EeScreensShimOut) = screen_actions::um_player_name;
    @sim_world: &mut ee_sim::World; fn lobby_player_reset(seat: LobbySeat) = screen_actions::lobby_player_reset;
    @sim_world: &mut ee_sim::World; fn lobby_player_set_type(seat: LobbySeat, kind: PlayerKind) = uit_lobby::lobby_player_set_type;
    @sim_world: &mut ee_sim::World; fn lobby_player_set_slot(seat: LobbySeat, value: u32) = uit_lobby::lobby_player_set_slot;
    @sim_world: &mut ee_sim::World; fn lobby_player_set_color(seat: LobbySeat, value: u32) = uit_lobby::lobby_player_set_color;
    @sim_world: &mut ee_sim::World; fn lobby_player_set_citizens(seat: LobbySeat, value: u32) = uit_lobby::lobby_player_set_citizens;
    @sim_world: &mut ee_sim::World; fn lobby_player_set_local(seat: LobbySeat, value: bool) = uit_lobby::lobby_player_set_local;
    @sim_world: &mut ee_sim::World; fn lobby_player_set_ready(seat: LobbySeat, value: bool) = uit_lobby::lobby_player_set_ready;
    fn comms_start_loading() = es_direct::send_scenario_start_loading;
    @sim_world: &ee_sim::World; fn loading_saved_game() -> bool = uit_direct::loading_saved_game;
    @sim_world: &ee_sim::World; fn game_screen_active() -> bool = uit_direct::game_screen_active;
    fn um_editor_form() -> Option<FormKey> = obj_direct::um_editor_form;
    @sim_world: &mut ee_sim::World; fn um_new_editor() = ui_make::um_new_editor;
    @sim_world: &mut ee_sim::World; fn um_delete_editor() = ui_make::um_delete_editor;
    fn um_clear_editor() = uit_direct::um_clear_editor;
    // EEUIFMGStatusBox.cpp's (status_box_calls.rs)
    @sim_world: &ee_sim::World; fn sb_name_empty_fill(call: &BoxCallHead) -> bool = screen_actions::sb_name_empty_fill;
    @sim_world: &ee_sim::World; fn sb_name_empty(call: &BoxCallHead) -> bool = screen_actions::sb_name_empty;
    @sim_world: &ee_sim::World; fn sb_text_class_name(call: &mut BoxCallHead) = hud_controls::sb_text_class_name;
    @sim_world: &ee_sim::World; fn sb_text_stats_name(call: &mut BoxCallHead) = screen_actions::sb_text_stats_name;
    @sim_world: &ee_sim::World; fn sb_is_gate_fill(call: &BoxCallHead) -> bool = uit_direct::sb_is_gate_fill;
    @sim_world: &ee_sim::World; fn sb_is_gate(call: &BoxCallHead) -> bool = hud_controls::sb_is_gate;
    @sim_world: &ee_sim::World; fn sb_gate_locked(call: &BoxCallHead) -> bool = uit_direct::sb_gate_locked;
    fn sb_text_append_suffix(call: &mut BoxCallHead, locked: bool) = tk_direct::sb_text_append_suffix;
    @sim_world: &ee_sim::World; fn sb_text_civ(call: &mut BoxCallHead) = screen_actions::sb_text_civ;
    fn sb_verify_armor_count() = screen_actions::sb_verify_armor_count;
    fn sb_verify_count() = screen_actions::sb_verify_count;
    @sim_world: &ee_sim::World; fn sb_class_armor(call: &BoxCallHead, index: i64) -> i64 = hud_controls::sb_class_armor;
    @sim_world: &ee_sim::World; fn sb_stats_class_armor(call: &BoxCallHead, index: i64) -> i64 = uit_direct::sb_stats_class_armor;
    @sim_world: &ee_sim::World; fn sb_stats_armor(call: &BoxCallHead, index: i64) -> f32 = uit_direct::sb_stats_armor;
    @sim_world: &ee_sim::World; fn sb_complex_unit_type(call: &BoxCallHead) -> Option<ClassId> = hud_controls::sb_complex_unit_type;
    @sim_world: &ee_sim::World; fn sb_count_queued(call: &BoxCallHead, unit_type: ClassId, improvement: EEImprovementKind) -> i64 = hud_controls::sb_count_queued;
    // EEUIFMGStatusButton.cpp's (status_button_calls.rs)
    @sim_world: &ee_sim::World; fn sbt_unit(index: u32) -> Option<UnitHandle> = uit_world::sbt_unit;
    @sim_world: &ee_sim::World; fn sbt_unit_power(unit: UnitHandle) -> i64 = uit_direct::sbt_unit_power;
    @sim_world: &ee_sim::World; fn sbt_unit_cloaked(unit: UnitHandle) -> bool = hud_controls::sbt_unit_cloaked;
    @sim_world: &ee_sim::World; fn sbt_unit_is_priest(unit: UnitHandle) -> bool = hud_controls::sbt_unit_is_priest;
    @sim_world: &ee_sim::World; fn sbt_conversion_cost(unit: UnitHandle) -> i64 = screen_actions::sbt_conversion_cost;
    @sim_world: &ee_sim::World; fn sbt_first_category(rec: &FormCallHead) -> ee_sim::unit_ids::EEUnitCategory = hud_controls::sbt_first_category;
    @sim_world: &ee_sim::World; fn sbt_first_type(rec: &FormCallHead) -> ClassId = hud_controls::sbt_first_type;
    @sim_world: &ee_sim::World; fn sbt_send_unload(rec: &FormCallHead) = hud_controls::sbt_send_unload;
    @sim_world: &ee_sim::World; fn sbt_game_resources() -> i64 = uit_direct::sbt_game_resources;
    @sim_world: &ee_sim::World; fn sbt_game_clock() -> f32 = uit_globals::sbt_game_clock;
    fn sbt_world_long(constant: i64) -> i64 = uit_lobby::sbt_world_long;
    fn sbt_chat_add_string(id: i64) = tk_direct::sbt_chat_add_string;
    fn sbt_shift() -> bool = obj_direct::sbt_shift;
    @sim_world: &ee_sim::World; fn sbt_calamity_cost(calamity: CalamityId) -> i64 = hud_controls::sbt_calamity_cost;
    @sim_world: &ee_sim::World; fn sbt_class(rec: &FormCallHead, class: ClassId) -> Option<UnitClassHandle> = hud_controls::sbt_class;
    @sim_world: &ee_sim::World; fn sbt_class_is_land_building(class: UnitClassHandle) -> bool = hud_controls::sbt_class_is_land_building;
    @sim_world: &ee_sim::World; fn sbt_class_naval_building(rec: &FormCallHead, class: ClassId) -> bool = uit_direct::sbt_class_naval_building;
    @sim_world: &ee_sim::World; fn sbt_class_upgrade_named(class: UnitClassHandle) -> bool = screen_actions::sbt_class_upgrade_named;
    @sim_world: &ee_sim::World; fn sbt_class_population(class: UnitClassHandle) -> i64 = hud_controls::sbt_class_population;
    @sim_world: &ee_sim::World; fn sbt_in_fanatic_set(rec: &FormCallHead, unit: ClassId) -> bool = hud_controls::sbt_in_fanatic_set;
    fn sbt_text_string(rec: &mut FormCallHead, id: i64) = hud_controls::sbt_text_string;
    @sim_world: &ee_sim::World; fn sbt_node_hot_key(node: TechNodeId) -> Option<HotKey> = uit_globals::sbt_node_hot_key;
    @sim_world: &ee_sim::World; fn sbt_text_upgrade_name(rec: &mut FormCallHead, class: ClassId) = screen_actions::sbt_text_upgrade_name;
    @sim_world: &ee_sim::World; fn sbt_trade_price(resource: Resource, buy: bool) -> i64 = hud_controls::sbt_trade_price;
    fn sbt_main_group_l1c(value: i64) = hud_controls::sbt_main_group_l1c;
    fn sbt_main_group_reset() = hud_controls::sbt_main_group_reset;
    // EEUIFMGMainGroup.cpp's (main_group_calls.rs)
    fn mg_remove_hot_keys(group: PanelKey) = screen_actions::mg_remove_hot_keys;
    fn mg_hide(control: Control) = tk_direct::mg_hide;
    fn mg_show(control: Control) = tk_direct::mg_show;
    fn mg_cancel_hidden() -> bool = tk_direct::mg_cancel_hidden;
    fn mg_mode(group: PanelKey) -> PanelMode = screen_actions::mg_mode;
    @sim_world: &ee_sim::World; fn mg_unit_complex(unit: UnitHandle) -> Option<UnitHandle> = uit_direct::mg_unit_complex;
    @sim_world: &ee_sim::World; fn mg_unit_alive(unit: UnitHandle) -> bool = uit_direct::mg_unit_alive;
    @sim_world: &ee_sim::World; fn mg_unit_player(unit: UnitHandle) -> Option<PlayerHandle> = uit_direct::mg_unit_player;
    @sim_world: &ee_sim::World; fn mg_unit_class_type(unit: UnitHandle) -> ClassId = uit_direct::mg_unit_class_type;
    @sim_world: &ee_sim::World; fn mg_unit_id(unit: UnitHandle) -> u32 = uit_direct::mg_unit_id;
    @sim_world: &ee_sim::World; fn mg_class_command(unit: UnitHandle, index: u32) -> u32 = uit_direct::mg_class_command;
    @sim_world: &ee_sim::World; fn mg_research(unit: UnitHandle, out: &mut Vec<TechnologyId>) = screen_actions::mg_research;
    @sim_world: &ee_sim::World; fn mg_complex_built(complex: UnitHandle) -> bool = uit_direct::mg_complex_built;
    @sim_world: &ee_sim::World; fn mg_complex_commandable(complex: UnitHandle) -> bool = uit_direct::mg_complex_commandable;
    @sim_world: &ee_sim::World; fn mg_complex_airport(complex: UnitHandle) -> bool = uit_direct::mg_complex_airport;
    @sim_world: &ee_sim::World; fn mg_research_queued(complex: UnitHandle, node: TechNodeId) -> bool = screen_actions::mg_research_queued;
    @sim_world: &ee_sim::World; fn mg_current_player() -> Option<PlayerHandle> = uit_world::mg_current_player;
    @sim_world: &ee_sim::World; fn mg_player_observer(player: PlayerHandle) -> bool = uit_direct::mg_player_observer;
    @sim_world: &ee_sim::World; fn mg_player_human(player: PlayerHandle) -> bool = hud_controls::mg_player_human;
    @sim_world: &ee_sim::World; fn mg_rally_powers(player: PlayerHandle, unit: UnitHandle) -> RallyPowers = uit_direct::mg_rally_powers;
    @sim_world: &ee_sim::World; fn mg_player_node(player: PlayerHandle, technology: TechnologyId) -> Option<TechNodeId> = tech_direct::mg_player_node;
    fn mg_button_exists(index: u32) -> bool = hud_controls::mg_button_exists;
    fn mg_button_position(index: u32) -> i64 = hud_controls::mg_button_position;
    @sim_world: &ee_sim::World; fn mg_node_position(node: TechNodeId) -> i64 = uit_direct::mg_node_position;
    @sim_world: &ee_sim::World; fn mg_node_command(node: TechNodeId) -> i64 = uit_direct::mg_node_command;
    @sim_world: &ee_sim::World; fn mg_node_available(node: TechNodeId) -> bool = hud_controls::mg_node_available;
    @sim_world: &ee_sim::World; fn mg_node_allowed(node: TechNodeId) -> bool = uit_direct::mg_node_allowed;
    fn mg_hot_key_always_fire(key: HotKey) = tk_direct::mg_hot_key_always_fire;
    fn mg_add_hot_key(group: PanelKey, key: HotKey) = screen_actions::mg_add_hot_key;
    fn mg_hot_key_copy(group: PanelKey, key: HotKey) -> HotKey = screen_actions::mg_hot_key_copy;
    fn mg_hot_key_shift(key: HotKey) = tk_direct::mg_hot_key_shift;
    fn mg_hot_key_delete(key: HotKey) = tk_direct::mg_hot_key_delete;
    fn mg_hot_key_pressed_event(key: HotKey, event: Option<UiEvent>) = tk_direct::mg_hot_key_pressed_event;
    fn mg_hot_key_unpressed_event(key: HotKey, event: Option<UiEvent>) = tk_direct::mg_hot_key_unpressed_event;
    // the screen events with arguments (cpp_events.rs)
    fn ev_open_form(form: Option<FormKey>) -> i32 = hud_controls::ev_open_form;
    @sim_world: &mut ee_sim::World; fn ev_timer_expired() = crate::civilization::civ_whole_ffi::civ_builder_timer_expired;
    @sim_world: &ee_sim::World; fn ev_end_cinematic() = hud_controls::ev_end_cinematic;
    @sim_world: &mut ee_sim::World; fn mg_saved_groups_reset() = screen_actions::mg_saved_groups_reset;
    @sim_world: &mut ee_sim::World; fn mg_remove_cloak(unit: UnitHandle) = hud_controls::mg_remove_cloak;
    @sim_world: &mut ee_sim::World; fn mg_add_cloak(unit: UnitHandle) = hud_controls::mg_add_cloak;
    @sim_world: &ee_sim::World; fn mg_box_fill(group: PanelKey, unit: Option<UnitHandle>) = screen_actions::mg_box_fill;
    @sim_world: &ee_sim::World; fn mg_box_refresh(group: PanelKey, unit: UnitHandle) = screen_actions::mg_box_refresh;
    @sim_world: &ee_sim::World; fn mg_box_hide(group: PanelKey) = screen_actions::mg_box_hide;
    @sim_world: &ee_sim::World; fn mg_box_queued(group: PanelKey, unit: UnitHandle) = screen_actions::mg_box_queued;
    @sim_world: &ee_sim::World; fn hud_icon_bar_update() -> bool = hud_model::refresh_icons;
    @sim_world: &ee_sim::World; fn mg_unit_behavior_is(unit: UnitHandle, behavior: i64) -> bool = screen_actions::mg_unit_behavior_is;
    fn mg_object_has_hot_key(index: u32) -> bool = hud_controls::mg_object_has_hot_key;
    fn mg_object_hot_key(index: u32) -> Option<HotKey> = hud_controls::mg_object_hot_key;
    @sim_world: &ee_sim::World; fn mg_minutes_seconds(time: u32, minutes: EeScreensShimULongOut, seconds: EeScreensShimULongOut) = uit_globals::mg_minutes_seconds;
    fn mg_timer_text(control: Control, text: EeScreensShimText) = screen_actions::mg_timer_text;
    @sim_world: &ee_sim::World; fn mg_world_unit(id: u32) -> Option<UnitHandle> = uit_world::mg_world_unit;
    fn mg_verify(line: i64) = screen_actions::mg_verify;
    @sim_world: &ee_sim::World; fn mg_time_left(unit: UnitHandle, queue: i64) -> i64 = hud_controls::mg_time_left;
    @sim_world: &ee_sim::World; fn mg_queue_size(unit: UnitHandle) -> i64 = hud_controls::mg_queue_size;
    @sim_world: &ee_sim::World; fn mg_queue_key(unit: UnitHandle, index: u32) -> Option<TechnologyId> = hud_controls::mg_queue_key;
    // EEUIMiniMap.cpp's (mini_map_calls.rs)
    fn mm_modifiers() -> u32 = input_direct::mm_modifiers;
    fn mm_window_width() -> u32 = obj_direct::mm_window_width;
    fn mm_window_height() -> u32 = obj_direct::mm_window_height;
    @sim_world: &ee_sim::World; fn mm_tile_exists(x: i64, y: i64) -> bool = hud_controls::mm_tile_exists;
    fn mm_pointer() -> PointerShape = input_direct::mm_pointer;
    // EEScreens.cpp's campaign editor model (campaign_model_calls.rs)
    fn cem_string(id: u32, out: EeScreensShimOut) -> i32 = str_direct::language_string;
    fn cem_set_name(text: EeScreensShimText) = es_direct::cem_set_name;
    fn cem_set_author(text: EeScreensShimText) = es_direct::cem_set_author;
    fn cem_set_email(text: EeScreensShimText) = es_direct::cem_set_email;
    fn cem_set_background(text: EeScreensShimText) = es_direct::cem_set_background;
    fn cem_set_civilization(text: EeScreensShimText) = es_direct::cem_set_civilization;
    fn cem_set_description(text: EeScreensShimText) = es_direct::cem_set_description;
    fn cem_set_password(text: EeScreensShimText) = es_direct::cem_set_password;
    fn cem_set_scenarios(names: &[Vec<u8>]) = screen_actions::cem_set_scenarios;
    fn cem_load(file: EeScreensShimText, why: EeScreensShimOut) -> bool = screen_actions::cem_load;
    @sim_world: &mut ee_sim::World; fn cem_save(why: EeScreensShimOut) -> u32 = screen_actions::cem_save;
    @sim_world: &mut ee_sim::World; fn cem_list(lines: &mut Vec<Vec<u8>>, why: EeScreensShimOut) -> u32 = screen_actions::cem_list;
    fn cem_delete(name: EeScreensShimText) -> bool = fs_direct::cem_delete;
    fn cem_set_directory() = es_direct::cem_set_directory;
    fn files_in(folder: Directory) -> Vec<Vec<u8>> = str_direct::files_in;
    fn cem_built_in(text: EeScreensShimText) -> u32 = es_direct::cem_built_in;
    fn cem_archived_sum(text: EeScreensShimText) -> ee_base::fs::Result<u32> = screen_actions::cem_archived_sum;
    fn cem_file_checksum(text: EeScreensShimText) -> u64 = fs_direct::cem_file_checksum;
    fn cem_differs_show(scenario: EeScreensShimText, campaign: EeScreensShimText) = scr_direct::cem_differs_show;
    fn cem_name(out: EeScreensShimOut) = es_direct::cem_name;
    fn cem_author(out: EeScreensShimOut) = es_direct::cem_author;
    fn cem_email(out: EeScreensShimOut) = es_direct::cem_email;
    fn cem_background(out: EeScreensShimOut) = es_direct::cem_background;
    fn cem_civilization(out: EeScreensShimOut) = es_direct::cem_civilization;
    fn cem_description(out: EeScreensShimOut) = es_direct::cem_description;
    fn cem_password(out: EeScreensShimOut) = es_direct::cem_password;
    fn cem_scenario_count() -> u32 = screen_actions::cem_scenario_count;
    fn cem_scenario(index: u32, out: EeScreensShimOut) = screen_actions::cem_scenario;
    fn cem_scenario_extension(out: EeScreensShimOut) = str_direct::scenario_extension;
    fn cem_campaign_extension(out: EeScreensShimOut) = str_direct::campaign_extension;
    // what the screens read of the game (game_view.rs)
    fn gv_has_conductor() -> bool = es_direct::gv_has_conductor;
    fn gv_conductor() -> Option<ConductorId> = ee_audio::sound::mixerobj::active_conductor;
    fn gv_rasterizer_count() -> u32 = es_direct::gv_rasterizer_count;
    fn gv_rasterizer_is_current(index: u32) -> bool = es_direct::gv_rasterizer_is_current;
    fn gv_display_rasterizers() -> u32 = es_direct::gv_display_rasterizers;
    fn gv_not_korean() -> bool = cpp_direct::gv_not_korean;
    fn gv_pgs_page() -> i32 = es_direct::gv_pgs_page;
    fn gv_grab_scroll_speed() -> f32 = es_direct::gv_grab_scroll_speed;
    fn gv_settings_zoom() -> bool = scr_rec::gv_settings_zoom;
    fn gv_zoom_enabled() -> bool = es_direct::gv_zoom_enabled;
    fn gv_difficulty() -> i32 = es_direct::gv_difficulty;
    @sim_world: &ee_sim::World; fn gv_screen_active() -> bool = uit_direct::game_screen_active;
    fn gv_saved_main_form() -> bool = crate::menu::scenario_intro::live::has_game_form;
    fn gv_hidden_mode() -> i32 = es_direct::gv_hidden_mode;
    fn gv_header_players() -> u32 = lobby_form_ffi::saved_players;
    fn gv_comms() -> bool = es_direct::gv_comms;
    fn gv_is_server() -> bool = es_direct::gv_is_server;
    fn gv_is_client() -> bool = es_direct::gv_is_client;
    fn gv_multiplayer_session() -> bool = es_direct::gv_multiplayer_session;
    fn gv_cts_processed() -> u32 = es_direct::gv_cts_processed;
    fn gv_server_migrating() -> bool = es_direct::gv_server_migrating;
    fn gv_client_playback() -> bool = es_direct::gv_client_playback;
    fn gv_humans() -> u32 = es_direct::gv_humans;
    @sim_world: &ee_sim::World; fn gv_lock_speed() -> bool = es_direct::gv_lock_speed;
    @sim_world: &ee_sim::World; fn gv_scenario_game() -> bool = es_direct::gv_scenario_game;
    fn gv_speed_step() -> f32 = es_direct::gv_speed_step;
    fn gv_speed_low() -> f32 = es_direct::gv_speed_low;
    fn gv_speed_high() -> f32 = es_direct::gv_speed_high;
    fn gv_main_form() -> bool = scr_direct::gv_main_form;
    fn gv_hot_key_mode() -> HotKeyMode = obj_direct::gv_hot_key_mode;
    fn gv_red(player: u32) -> f32 = es_direct::gv_red;
    fn gv_green(player: u32) -> f32 = es_direct::gv_green;
    fn gv_blue(player: u32) -> f32 = es_direct::gv_blue;
    fn gv_campaign_checksum() -> u32 = es_direct::gv_campaign_checksum;
    fn gv_all_scenarios_open() -> bool = es_direct::gv_all_scenarios_open;
    fn gv_intro_in_game() -> bool = crate::menu::scenario_intro::live::in_game;
    fn gv_intro_loading() -> bool = crate::menu::scenario_intro::live::loading;
    fn gv_intro_campaign() -> bool = crate::menu::scenario_intro::live::campaign;
    fn gv_intro_scroll() -> bool = crate::menu::scenario_intro::live::scroll_to_end;
    fn gt_rasterizer_name(out: EeScreensShimOut) = es_direct::gt_rasterizer_name;
    fn gt_default_rasterizer_name(out: EeScreensShimOut) = es_direct::gt_default_rasterizer_name;
    fn gt_audio_device(out: EeScreensShimOut) = es_direct::gt_audio_device;
    fn gt_default_audio_device(out: EeScreensShimOut) = es_direct::gt_default_audio_device;
    fn gt_game_version(out: EeScreensShimOut) = str_direct::gt_game_version;
    fn gt_player_name(out: EeScreensShimOut) = str_direct::gt_player_name;
    fn gt_campaign_roman(out: EeScreensShimOut) = str_direct::gt_campaign_roman;
    fn gt_campaign_pacific(out: EeScreensShimOut) = str_direct::gt_campaign_pacific;
    fn gt_campaign_asian(out: EeScreensShimOut) = str_direct::gt_campaign_asian;
    fn gt_campaign_learning(out: EeScreensShimOut) = str_direct::gt_campaign_learning;
    fn gt_saved_game_extension(out: EeScreensShimOut) = str_direct::saved_game_extension;
    fn gt_scenario_extension(out: EeScreensShimOut) = str_direct::scenario_extension;
    fn gt_campaign_extension(out: EeScreensShimOut) = str_direct::campaign_extension;
    // (the original read a text that nothing set)
    fn gt_registered_name(out: EeScreensShimOut) = str_direct::registered_name;
    fn gt_campaign_error(out: EeScreensShimOut) = screen_actions::gt_campaign_error;
    fn gt_load_saved_game_name(out: EeScreensShimOut) = str_direct::gt_load_saved_game_name;
    fn gt_load_scenario_name(out: EeScreensShimOut) = str_direct::gt_load_scenario_name;
    fn gt_lobby_missing(out: EeScreensShimOut) = crate::lobby::lobby_form_ffi::missing;
    fn gt_campaign_description(out: EeScreensShimOut) = es_direct::gt_campaign_description;
    fn gt_campaign_civilization(out: EeScreensShimOut) = es_direct::gt_campaign_civilization;
    fn gt_campaign_name(out: EeScreensShimOut) = es_direct::gt_campaign_name;
    fn gt_campaign_form_description(out: EeScreensShimOut) = es_direct::gt_campaign_form_description;
    fn gt_intro_briefing(out: EeScreensShimOut) = crate::menu::scenario_intro::live::briefing;
    fn gt_intro_hints(out: EeScreensShimOut) = crate::menu::scenario_intro::live::hints;
    fn gt_intro_history(out: EeScreensShimOut) = crate::menu::scenario_intro::live::history;
    @sim_world: &ee_sim::World; fn gt_player(player: PlayerId) -> Option<PlayerHandle> = es_direct::gt_player;
    @sim_world: &ee_sim::World; fn gt_player_name_of(player: PlayerHandle, out: EeScreensShimOut) = es_direct::gt_player_name_of;
    @sim_world: &ee_sim::World; fn gt_player_civilization(player: PlayerHandle, out: EeScreensShimOut) = es_direct::gt_player_civilization;
    @sim_world: &ee_sim::World; fn gt_map_type(source: LobbySource, out: EeScreensShimOut) = lobby_form_ffi::map_type;
    // EEScreens.cpp's lobby (lobby_calls.rs)
    fn lobby_has_save() -> bool = lobby_form_ffi::has_save;
    @sim_world: &ee_sim::World; fn read_player(source: LobbySource, index: u32) -> LobbyPlayer = lobby_form_ffi::read_player;
    @sim_world: &ee_sim::World; fn read_options(source: LobbySource) -> EeScreensLobbyOptionsRecord = lobby_form_ffi::read_options;
    @sim_world: &mut ee_sim::World; fn lobby_set_option(option: LobbyOption, value: i64) = crate::lobby::lobby_form_ffi::set_option;
    @sim_world: &ee_sim::World; fn send_full_options() = es_direct::send_full_options;
    @sim_world: &mut ee_sim::World; fn world_lobby_single() = scr_rec::world_lobby_single;
    @sim_world: &mut ee_sim::World; fn lobby_player_set_name(seat: LobbySeat, name: EeScreensShimText) = es_direct::lobby_player_set_name;
    @sim_world: &ee_sim::World; fn ll_problems(header: &SaveHeader, load_type: Option<u32>, lines: &mut Vec<Vec<u8>>) = screen_actions::ll_problems;
    fn lobby_missing_set(lines: &[Vec<u8>]) = crate::lobby::lobby_form_ffi::set_missing;
    // EEScreens.cpp's dispatcher chain (screens_calls.rs)
    @sim_world: &mut ee_sim::World; @world_cell: &crate::sim_world::WorldCell; fn sc_hk_update_selection() = es_direct::sc_hk_update_selection;
    @sim_world: &mut ee_sim::World; fn sc_hk_reset_saved() = screen_actions::sc_hk_reset_saved;
    fn sc_ch_mouse_inside(form: Option<FormKey>) -> bool = scr_direct::sc_ch_mouse_inside;
    fn sc_cl_unpause() = cpp_direct::sc_cl_unpause;
    @sim_world: &mut ee_sim::World; fn sc_mg_clear_gate_ghosts(form: Option<FormKey>) = uit_direct::sc_mg_clear_gate_ghosts;
    @sim_world: &mut ee_sim::World; fn sc_mg_set_ui_state(form: Option<FormKey>, mode: MouseMode) = screen_actions::sc_mg_set_ui_state;
    @world_cell: &crate::sim_world::WorldCell; fn sc_mg_pointer(pointer: PointerShape) = input_direct::sc_mg_pointer;
    fn sc_mg_show_dialog() = cpp_direct::sc_mg_show_dialog;
    @sim_world: &mut ee_sim::World; fn sc_mg_entity_group(form: Option<FormKey>, group: ControlGroup) = screen_actions::sc_mg_entity_group;
    fn sc_mg_set_hidden_mode(mode: u32) = es_direct::sc_mg_set_hidden_mode;
    @sim_world: &mut ee_sim::World; @world_cell: &crate::sim_world::WorldCell; fn sc_mg_set_camera_mode(mode: u32) = scr_rec::sc_mg_set_camera_mode;
    @world_cell: &crate::sim_world::WorldCell; fn sc_mg_zoom_style() = scr_rec::sc_mg_zoom_style;
    @world_cell: &crate::sim_world::WorldCell; fn sc_cam_freeze(frozen: bool) = scr_rec::sc_cam_freeze;
    fn sc_pgs_set_page(page: i32) = scr_rec::sc_pgs_set_page;
    // (the shim sweep: Rust called directly, by its symbol)
    fn world_pause(pause: bool) -> i32 = crate::gamecpp::world::pause;
    @sim_world: &ee_sim::World; fn first_selected_unit() -> Option<UnitHandle> = debug_sound_ffi::first_selected_unit;
    @sim_world: &ee_sim::World; fn debug_sound_has_complex(unit: Option<UnitHandle>) -> bool = debug_sound_ffi::has_complex;
    @sim_world: &ee_sim::World; fn debug_sound_of(unit: Option<UnitHandle>, slider: Slider) -> Option<SoundObjectHandle> = debug_sound_ffi::sound_of;
    fn sound_set_volume(sound: SoundObjectHandle, volume: f32) = debug_sound_ffi::set_volume;
    fn sc_send_player_information(info: PlayerInformation) = es_direct::sc_send_player_information;
    fn sc_send_game_option(option: LobbyOption, value: i32) = es_direct::sc_send_game_option;
    fn sc_send_start_loading(flag: u8, time: i32) = es_direct::sc_send_start_loading;
    @sim_world: &mut ee_sim::World; fn sc_game_state_multiplayer(multiplayer: bool) = scr_rec::sc_game_state_multiplayer;
    // EEScreens.cpp's texts (texts_calls.rs)
    fn tp_player(text: EeScreensShimText) = es_direct::tp_player;
    fn tp_rasterizer_setting(text: EeScreensShimText) = es_direct::tp_rasterizer_setting;
    fn tp_audio_device(text: EeScreensShimText) = es_direct::tp_audio_device;
    fn tp_message_none_found(text: EeScreensShimText) = scr_direct::tp_message_none_found;
    fn tp_message_close_campaign(text: EeScreensShimText) = scr_direct::tp_message_close_campaign;
    fn tp_cs_scenario_name(text: EeScreensShimText) = es_direct::tp_cs_scenario_name;
    fn tp_question(text: EeScreensShimText) = scr_direct::tp_question;
    fn tp_message(text: EeScreensShimText, close: bool) = scr_direct::tp_message;
    fn tp_mg_chat_log(text: EeScreensShimText) = es_direct::tp_mg_chat_log;
    fn tp_ch_chat(text: EeScreensShimText) = es_direct::tp_ch_chat;
    fn tp_campaign_name(text: EeScreensShimText) = es_direct::tp_campaign_name;
    fn tp_campaign_description(text: EeScreensShimText) = es_direct::tp_campaign_description;
    fn tp_campaign_first(text: EeScreensShimText) = es_direct::tp_campaign_first;
    fn tp_load_saved_name(text: EeScreensShimText) = es_direct::tp_load_saved_name;
    fn tp_load_scenario_name(text: EeScreensShimText) = es_direct::tp_load_scenario_name;
    @sim_world: &mut ee_sim::World; fn tp_le_map_type(text: EeScreensShimText) = es_direct::tp_le_map_type;
    fn tp_le_send_map_type(value: u32, text: EeScreensShimText) = es_direct::tp_le_send_map_type;
    fn tp_pgs_campaign_load(campaign: EeScreensShimText) -> bool = screen_actions::tp_pgs_campaign_load;
    fn tp_pgs_campaign_name(text: EeScreensShimText) = es_direct::tp_pgs_campaign_name;
    fn stats_server_of(report: EeScreensShimText) -> Option<StatsServer> = screen_actions::stats_server_of;
    fn tt_adapters(out: EeScreensShimOut) = screen_actions::tt_adapters;
    fn tt_cs_scenarios(out: EeScreensShimOut) = screen_actions::tt_cs_scenarios;
    fn tt_cs_completed(out: EeScreensShimOut) = screen_actions::tt_cs_completed;
    fn tt_cs_progress(completed: u32, scenarios: u32, out: EeScreensShimOut) = str_direct::tt_cs_progress;
    fn tt_generator_display(index: u32, out: EeScreensShimOut) = es_direct::tt_generator_display;
    fn tt_generator_name(index: u32, out: EeScreensShimOut) = es_direct::tt_generator_name;
    fn tt_engine_ai(choice: ee_sim::ai::seat::ComputerEngine) -> Option<usize> = crate::cp_engine::by_choice;
    fn tt_engine_ai_name(ai: usize, out: EeScreensShimOut) = screen_actions::tt_engine_ai_name;
    // EEScreens.cpp's root calls (screens_calls.rs)
    @sim_world: &mut ee_sim::World; fn rc_resize_menu() = es_direct::rc_resize_menu;
    fn rc_srand_time() = crate::native_runtime::seed_ui_random_from_clock;
    fn rc_rand() -> u32 = crate::native_runtime::ui_random;
    fn rc_ui_music_volume(volume: f32) = scr_direct::rc_ui_music_volume;
    fn rc_music_start() = cpp_direct::rc_music_start;
    fn rc_music_stop() = cpp_direct::rc_music_stop;
    @world_cell: &crate::sim_world::WorldCell; fn rc_mouse_sensitivity(value: f32) = cpp_direct::rc_mouse_sensitivity;
    fn rc_left_handed(left: bool) = ee_base::input::bindings::set_mouse_left_handed;
    fn rc_texture_resolution(value: i32) = cpp_direct::rc_texture_resolution;
    @world_cell: &crate::sim_world::WorldCell; fn rc_ambient(enabled: bool) = crate::gamecpp::ambient_io::set_enabled;
    fn rc_display_rasterizers() -> u32 = es_direct::rc_display_rasterizers;
    fn rc_display_screens(rasterizer: u32) -> u32 = es_direct::rc_display_screens;
    fn rc_external_lobby() = crate::lobby::entry::start_external_lobby;
    @sim_world: &mut ee_sim::World; fn rc_delete_editor() = crate::ui_runtime::ui_manager_calls::ffi::delete_scenario_editor;
    @sim_world: &mut ee_sim::World; fn rc_create_editor() = crate::ui_runtime::ui_manager_calls::ffi::create_scenario_editor;
    @sim_world: &mut ee_sim::World; fn rc_start_editor() = crate::ui_runtime::ui_manager_ffi::start_editor;
    fn rc_forget_main_form() = crate::menu::scenario_intro::live::forget_game_form;
    @sim_world: &mut ee_sim::World; fn rc_show_single_player() = cpp_direct::rc_show_single_player;
    fn rc_campaign_all_open(open: bool) = es_direct::rc_campaign_all_open;
    fn rc_open_saved_main_form() = crate::menu::scenario_intro::live::open_game_form;
    fn rc_si_get_scenario() -> u32 = es_direct::rc_si_get_scenario;
    fn rc_si_post_load() = screen_actions::rc_si_post_load;
    fn rc_le_disconnect() = es_direct::rc_le_disconnect;
    @sim_world: &ee_sim::World; fn rc_le_save_last_options() = crate::gamecpp::preferences::set_last_lobby_options;
    fn rc_le_rule(rule: LobbyRule) -> u32 = lobby_form::le_rule;
    fn rc_go_request_pause() = es_direct::rc_go_request_pause;
    @sim_world: &mut ee_sim::World; fn rc_go_exit() = cpp_direct::rc_go_exit;
    // EEUIFMainGame.cpp's host whole (main_form_calls.rs)
    fn mf_gate_direction(rec: &FormCallHead) -> i64 = uit_direct::mf_gate_direction;
    fn mf_set_gate_direction(rec: &FormCallHead, value: i64) = uit_direct::mf_set_gate_direction;
    fn mf_wall_state(rec: &FormCallHead) -> i64 = uit_direct::mf_wall_state;
    fn mf_set_tooltip_shadow(rec: &FormCallHead, value: bool) = tk_direct::mf_set_tooltip_shadow;
    fn mf_set_build_tech(rec: &FormCallHead, technology: TechnologyId) = hud_controls::mf_set_build_tech;
    fn mf_poll(rec: &FormCallHead) -> i64 = hud_controls::mf_poll;
    @sim_world: &mut ee_sim::World; fn mf_scroll(rec: &FormCallHead) = hud_controls::mf_scroll;
    @sim_world: &ee_sim::World; @world_cell: &crate::sim_world::WorldCell; fn mf_find_gate_wall(tile: [i32; 2]) -> Option<i64> = screen_actions::mf_find_gate_wall;
    @sim_world: &mut ee_sim::World; fn mf_clear_ghosts(rec: &FormCallHead) = cpp_direct::world_clear_ghosts;
    @sim_world: &mut ee_sim::World; fn mf_preview_wall_call(rec: &FormCallHead, tiles: &[[i32; 2]]) = screen_actions::mf_preview_wall_call;
    @sim_world: &mut ee_sim::World; fn mf_preview_wall_form(rec: &FormCallHead, tiles: &[[i32; 2]]) = screen_actions::mf_preview_wall_form;
    @sim_world: &mut ee_sim::World; fn mf_preview_placement_mouse(rec:&FormCallHead) = screen_actions::mf_preview_placement_mouse;
    @sim_world: &ee_sim::World; fn mf_population() -> i64 = hud_controls::mf_population;
    @sim_world: &mut ee_sim::World; fn mf_population_limit(rec:&FormCallHead) -> i64 = screen_actions::mf_population_limit;
    @sim_world: &ee_sim::World; fn mf_label_player_color(rec: &FormCallHead, control: Control, player: PlayerHandle) = screen_actions::mf_label_player_color;
    @sim_world: &ee_sim::World; fn mf_wonder_print(rec: &mut FormCallHead, player: PlayerHandle, seconds: u32) = screen_actions::mf_wonder_print;
    fn mf_text_time(rec: &mut FormCallHead) = screen_actions::mf_text_time;
    fn mf_comms_paused() -> bool = hud_controls::mf_comms_paused;
    @sim_world: &mut ee_sim::World; fn mf_pause_text(rec: &FormCallHead, value: i64) = hud_controls::mf_pause_text;
    @sim_world: &ee_sim::World; fn mf_lag_status() -> i64 = uit_world::mf_lag_status;
    @sim_world: &ee_sim::World; fn mf_lag_color(rec: &FormCallHead, control: Control, player: PlayerId) = screen_actions::mf_lag_color;
    @sim_world: &ee_sim::World; fn mf_has_instructions() -> bool = screen_actions::mf_has_instructions;
    @sim_world: &mut ee_sim::World; fn mf_update_cursor(rec: &FormCallHead) = hud_controls::mf_update_cursor;
    fn mf_info_duration(rec: &FormCallHead) -> i64 = uit_direct::mf_info_duration;
    @sim_world: &mut ee_sim::World; fn mf_chat_top(rec: &FormCallHead, value: i64) = hud_controls::mf_chat_top;
    @sim_world: &mut ee_sim::World; fn mf_hide_messages(rec: &FormCallHead) = hud_controls::mf_hide_messages;
    fn mf_create_group(rec: &FormCallHead, index: i64) = hud_controls::mf_create_group;
    @sim_world: &ee_sim::World; fn mf_new_unit_hack(rec: &FormCallHead) = hud_controls::mf_new_unit_hack;
    @sim_world: &mut ee_sim::World; fn mf_wall_terminate(rec: &FormCallHead) = uit_direct::mf_wall_terminate;
    @sim_world: &mut ee_sim::World; fn mf_gate_terminate(rec: &FormCallHead) = uit_direct::mf_gate_terminate;
    @sim_world: &ee_sim::World; fn mf_node_load(rec: &mut FormCallHead, technology: TechnologyId) = hud_controls::mf_node_load;
    fn mf_has_node(rec: &FormCallHead) -> bool = uit_direct::mf_has_node;
    @sim_world: &ee_sim::World; fn mf_gate_class_from_node(rec: &FormCallHead) = uit_direct::mf_gate_class_from_node;
    @sim_world: &ee_sim::World; fn mf_node_class_exists(rec: &FormCallHead) -> bool = uit_direct::mf_node_class_exists;
    @sim_world: &mut ee_sim::World; fn mf_can_produce(rec: &mut FormCallHead, technology: TechnologyId) -> i64 = hud_controls::mf_can_produce;
    fn mf_play_sound(sound: ee_sim::game_ids::EESoundID) = uit_sound::mf_play_sound;
    fn mf_chat_log_error(rec: &FormCallHead) = tk_direct::mf_chat_log_error;
    @sim_world: &ee_sim::World; fn mf_selected_count() -> i64 = uit_world::mf_selected_count;
    @sim_world: &ee_sim::World; fn mf_node_calamity(rec: &FormCallHead) -> Option<CalamityId> = uit_direct::mf_node_calamity;
    @sim_world: &ee_sim::World; fn mf_calamity_load(rec: &mut FormCallHead, calamity: CalamityId) = screen_actions::mf_calamity_load;
    fn mf_has_calamity(rec: &FormCallHead) -> bool = uit_direct::mf_has_calamity;
    @sim_world: &mut ee_sim::World; fn mf_calamity_cast(rec: &FormCallHead) = hud_controls::mf_calamity_cast;
    @sim_world: &ee_sim::World; fn mf_user_paused() -> bool = uit_direct::mf_user_paused;
    fn mf_master_volume() = uit_sound::mf_master_volume;
    @world_cell: &crate::sim_world::WorldCell; fn mf_mouse_position(x: f32, y: f32) = input_direct::mf_mouse_position;
    fn mf_fill_hack(rec: &FormCallHead) = hud_controls::mf_fill_hack;
    @sim_world: &ee_sim::World; fn mf_has_techs() -> bool = tech_direct::mf_has_techs;
    @sim_world: &ee_sim::World; fn mf_text_epoch_title(rec: &mut FormCallHead) = hud_controls::mf_text_epoch_title;
    fn hud_send(message: &HudMessage) -> i64 = crate::hud::hud_sends::send;
    @sim_world: &ee_sim::World; fn md_point(rec: &mut FormCallHead, x: f32, y: f32) -> (bool, Ge3DPoint) = screen_actions::md_point;
    @sim_world: &ee_sim::World; fn md_point_xy(rec: &mut FormCallHead, x: f32, y: f32) -> PointedTile = screen_actions::md_point_xy;
    @sim_world: &ee_sim::World; fn md_tile_seen(rec: &FormCallHead) -> bool = screen_actions::md_tile_seen;
    @sim_world: &mut ee_sim::World; fn md_pick(rec: &mut FormCallHead, x: f32, y: f32) -> bool = tk_direct::md_pick;
    @sim_world: &ee_sim::World; fn md_can_be_attacked(rec: &FormCallHead) -> bool = hud_controls::md_can_be_attacked;
    fn md_has_picked(rec: &FormCallHead) -> bool = uit_direct::md_has_picked;
    @sim_world: &ee_sim::World; fn md_in_wonder_set(rec: &FormCallHead) -> bool = hud_controls::md_in_wonder_set;
    @sim_world: &ee_sim::World; fn md_damage(rec: &FormCallHead, family: FamilyId, column: i64) -> f32 = uit_direct::md_damage;
    @sim_world: &ee_sim::World; fn md_is_caster(rec: &FormCallHead) -> bool = uit_direct::md_is_caster;
    @sim_world: &mut ee_sim::World; fn md_can_convert(rec: &FormCallHead, unit: i64) -> (bool, Option<bool>) = screen_actions::md_can_convert;
    @sim_world: &ee_sim::World; fn md_send_load_garrison(rec: &FormCallHead) = hud_controls::md_send_load_garrison;
    @sim_world: &ee_sim::World; fn md_send_unload(rec: &FormCallHead, tile: [i32; 2]) = hud_controls::md_send_unload;
    @sim_world: &ee_sim::World; fn md_send_heal(rec: &FormCallHead) = hud_controls::md_send_heal;
    @sim_world: &ee_sim::World; fn md_send_convert(rec: &FormCallHead, shielded: bool) = hud_controls::md_send_convert;
    @sim_world: &ee_sim::World; fn md_send_rally(rec: &FormCallHead, x: f32, y: f32, kind: i64, flag: i64) = hud_controls::md_send_rally;
    @sim_world: &mut ee_sim::World; fn md_order_at_none(x: f32, y: f32) = uit_globals::md_order_at_none;
    @sim_world: &mut ee_sim::World; fn md_order_at_picked(rec: &FormCallHead, x: f32, y: f32) = screen_actions::md_order_at_picked;
    @sim_world: &mut ee_sim::World; fn md_order_at_complex(rec: &FormCallHead, x: f32, y: f32) = screen_actions::md_order_at_complex;
    @sim_world: &mut ee_sim::World; fn md_calamity_effect(rec: &FormCallHead, x: f32, y: f32, z: f32) = screen_actions::md_calamity_effect;
    @sim_world: &mut ee_sim::World; fn md_preview(rec: &FormCallHead) = screen_actions::md_preview;
    @sim_world: &mut ee_sim::World; fn md_calamity_check(rec: &FormCallHead, x: f32, y: f32) -> i64 = hud_controls::md_calamity_check;
    fn md_in_game_view(rec: &FormCallHead, x: f32, y: f32) -> bool = hud_controls::md_in_game_view;
    fn md_entity_enabled(rec: &FormCallHead, group: ControlGroup) -> bool = tk_direct::md_entity_enabled;
    @sim_world: &mut ee_sim::World; fn md_set_entity_group(rec: &FormCallHead, group: ControlGroup) = hud_controls::md_set_entity_group;
    @sim_world: &mut ee_sim::World; fn md_gate_clear(rec: &FormCallHead) = uit_direct::md_gate_clear;
    // EEUIShell.cpp's (shell_calls.rs)
    @sim_world: &ee_sim::World; fn sh_editor_selected_count() -> u32 = screen_actions::sh_editor_selected_count;
    @sim_world: &ee_sim::World; fn sh_editor_selected(index: u32) -> Option<UnitHandle> = screen_actions::sh_editor_selected;
    @sim_world: &ee_sim::World; fn sh_unit_has_complex(unit: UnitHandle) -> bool = uit_direct::sh_unit_has_complex;
    @sim_world: &ee_sim::World; fn sh_unit_turns(unit: UnitHandle) -> bool = uit_direct::sh_unit_turns;
    @sim_world: &mut ee_sim::World; @world_cell: &crate::sim_world::WorldCell; fn sh_turn_unit(unit: UnitHandle, angle: f32) = screen_actions::sh_turn_unit;
    fn sh_key_just_pressed(key: EditorKey) -> bool = screen_actions::sh_key_just_pressed;
    fn sh_key_just_unpressed(key: EditorKey) -> bool = screen_actions::sh_key_just_unpressed;
    fn sh_key_down(key: EditorKey) -> bool = screen_actions::sh_key_down;
    fn sh_screen_line(x: f32, y: f32) -> Ge3DLine = screen_actions::sh_screen_line;
    // EEUIEScenarioIntroEvents.cpp's (sci_calls.rs)
    fn sci_main_form() -> Option<FormKey> = scr_direct::sci_main_form;
    fn hud_blink(control: Control, enabled: bool) = hud_model::record_blink;
    fn hud_visible(control: Control, shown: bool) = hud_model::record_visible;
    fn sci_set_info_blinking(form: Option<FormKey>, blinking: bool) = scr_rec::sci_set_info_blinking;
    // EEUIBUpgrade.cpp's (upgrade_calls.rs)
    @sim_world: &ee_sim::World; fn up_unit_type(unit: UnitHandle) -> Option<ClassId> = hud_controls::up_unit_type;
    @sim_world: &ee_sim::World; fn up_class_exists(unit_type: ClassId) -> bool = hud_controls::up_class_exists;
    @sim_world: &ee_sim::World; fn up_class_technology(unit_type: ClassId) -> Option<TechnologyId> = hud_controls::up_class_technology;
    @sim_world: &ee_sim::World; fn up_node(technology: TechnologyId) -> Option<TechNodeId> = tech_direct::up_node;
    // EEUIFMainGame.cpp's unit hack (unit_hack_calls.rs)
    fn uh_control_value() -> i32 = input_direct::uh_control_value;
    fn uh_send_place(unit_type: ClassId, x: f32, y: f32, player: PlayerId) = hud_controls::uh_send_place;
    @sim_world: &ee_sim::World; fn uh_point(x: f32, y: f32) -> Option<Ge2DPoint> = screen_actions::uh_point;
    @sim_world: &ee_sim::World; fn uh_tile(x: f32, y: f32) -> bool = hud_controls::uh_tile;
    @sim_world: &ee_sim::World; fn uh_player_skipped(player: PlayerId) -> bool = uit_world::uh_player_skipped;
    fn uh_send_load(unit_type: ClassId) = hud_controls::uh_send_load;
    fn uh_in_view(x: f32, y: f32) -> bool = obj_direct::uh_in_view;
    // EEUIFMainGame.cpp's cursor (cursor_calls.rs)
    @world_cell: &crate::sim_world::WorldCell; fn cursor_on_map() -> bool = crate::iced_ui::cursor_on_map;
    @sim_world: &mut ee_sim::World; fn cur_pick(ctx: &mut CursorRead, flags: u32) = tk_direct::cur_pick;
    fn cur_has_target(ctx: &CursorRead) -> bool = uit_direct::cur_has_target;
    @sim_world: &ee_sim::World; fn cur_t_on_tile(ctx: &CursorRead) -> bool = uit_direct::cur_t_on_tile;
    @sim_world: &ee_sim::World; fn cur_t_disabled(ctx: &CursorRead) -> bool = uit_direct::cur_t_disabled;
    @sim_world: &ee_sim::World; fn cur_t_protected(ctx: &CursorRead) -> bool = hud_controls::cur_t_protected;
    @sim_world: &ee_sim::World; fn cur_t_has_complex(ctx: &CursorRead) -> bool = hud_controls::cur_t_has_complex;
    @sim_world: &ee_sim::World; fn cur_t_has_model(ctx: &CursorRead) -> bool = screen_actions::cur_t_has_model;
    @sim_world: &ee_sim::World; fn cur_t_scale(ctx: &CursorRead) -> f32 = hud_controls::cur_t_scale;
    @sim_world: &ee_sim::World; fn cur_t_default_point(ctx: &CursorRead, point: EeScreensShimF32Out) = screen_actions::cur_t_default_point;
    @sim_world: &ee_sim::World; fn cur_t_place(ctx: &CursorRead, x: f32, y: f32, z: f32, aim: EeScreensShimF32Out) = screen_actions::cur_t_place;
    @sim_world: &ee_sim::World; fn cur_t_tile_x(ctx: &CursorRead) -> i32 = hud_controls::cur_t_tile_x;
    @sim_world: &ee_sim::World; fn cur_t_tile_y(ctx: &CursorRead) -> i32 = hud_controls::cur_t_tile_y;
    @sim_world: &ee_sim::World; fn cur_t_tile_height(ctx: &CursorRead) -> f32 = hud_controls::cur_t_tile_height;
    @sim_world: &ee_sim::World; fn cur_can_gather(ctx: &CursorRead, kinds: UnitKinds) -> bool = screen_actions::cur_can_gather;
    @sim_world: &mut ee_sim::World; fn cur_convert(ctx: &CursorRead, index: u32) -> (bool, Option<bool>) = screen_actions::cur_convert;
    @sim_world: &ee_sim::World; fn cur_flags(ctx: &CursorRead) -> UnitKinds = uit_direct::cur_flags;
    @world_cell: &crate::sim_world::WorldCell; fn cur_in_view() -> bool = obj_direct::cur_in_view;
    @sim_world: &mut ee_sim::World; fn cur_release(ctx: &CursorRead) = obj_direct::cur_release;
    @sim_world: &ee_sim::World; fn cur_seen(ctx: &CursorRead) -> bool = screen_actions::cur_seen;
    @sim_world: &ee_sim::World; fn cur_t_targetable(ctx: &CursorRead) -> bool = uit_direct::cur_t_targetable;
    @sim_world: &ee_sim::World; fn cur_can_heal(ctx: &CursorRead) -> bool = screen_actions::cur_can_heal;
    @sim_world: &ee_sim::World; fn cur_sel_air_base(ctx: &CursorRead, index: u32) -> bool = hud_controls::cur_sel_air_base;
    @sim_world: &ee_sim::World; fn cur_sel_crusader(ctx: &CursorRead, index: u32) -> bool = hud_controls::cur_sel_crusader;
    @sim_world: &ee_sim::World; fn cur_sel_priest(ctx: &CursorRead, index: u32) -> bool = hud_controls::cur_sel_priest;
    @sim_world: &ee_sim::World; fn cur_sel_can_attack(ctx: &CursorRead, index: u32) -> bool = screen_actions::cur_sel_can_attack;
    @sim_world: &ee_sim::World; fn cur_cargo_can_attack(ctx: &CursorRead, index: u32, cargo: u32) -> bool = screen_actions::cur_cargo_can_attack;
    // EEScreens.cpp's hot keys (screens_more_calls.rs)
    @sim_world: &ee_sim::World; fn hk_location_at() -> Option<Ge2DPoint> = screen_actions::hk_location_at;
    @sim_world: &ee_sim::World; fn hk_tile_at(x: EeScreensShimLongOut, y: EeScreensShimLongOut) = screen_actions::hk_tile_at;
    // EEScreens.cpp's chat log file (chat_log_ffi.rs)
    // EECivilizationBuilder.cpp's builder host whole and EECBUIListBox's list ops (civ_host.rs)
    fn cbh_close_form() = civ_direct2::cbh_close_form;
    fn cbh_string(id: u32, out: EeScreensShimOut) -> i32 = str_direct::language_string;
    fn cbh_quote(text: EeScreensShimText, out: EeScreensShimOut) = civ_direct2::cbh_quote;
    @sim_world: &ee_sim::World; fn cbh_civ_available(civ: CivSource) -> i32 = civ_direct::cbh_civ_available;
    @sim_world: &ee_sim::World; fn cbh_civ_unchanged(civ: CivSource) -> bool = civ_direct::cbh_civ_unchanged;
    @sim_world: &ee_sim::World; fn cbh_civ_max(civ: CivSource) -> i32 = civ_direct::cbh_civ_max;
    @sim_world: &ee_sim::World; fn cbh_civ_purchased(civ: CivSource, out: &mut Vec<CivUpgrade>) = civ_direct::cbh_civ_purchased;
    @sim_world: &ee_sim::World; fn cbh_civ_name(civ: CivSource, out: EeScreensShimOut) = civ_direct2::cbh_civ_name;
    fn cbh_multiplayer() -> bool = civ_direct::cbh_multiplayer;
    @sim_world: &ee_sim::World; fn cbh_has_game_result() -> bool = civ_direct::cbh_has_game_result;
    fn cbh_pause() -> i32 = civ_direct::cbh_pause;
    fn cbh_unpause() = civ_direct::cbh_unpause;
    @sim_world: &ee_sim::World; fn cbh_current_player() -> Option<PlayerHandle> = civ_direct::cbh_current_player;
    @sim_world: &ee_sim::World; fn cbh_player_id() -> PlayerId = civ_direct::cbh_player_id;
    @sim_world: &ee_sim::World; fn cbh_civ_chosen() -> bool = civ_direct::cbh_civ_chosen;
    @sim_world: &ee_sim::World; fn cbh_civ_locked() -> bool = civ_direct::cbh_civ_locked;
    @sim_world: &mut ee_sim::World; fn cbh_set_civ_chosen(value: bool) = civ_direct::cbh_set_civ_chosen;
    @sim_world: &mut ee_sim::World; fn cbh_set_civ_locked(value: bool) = civ_direct::cbh_set_civ_locked;
    @sim_world: &ee_sim::World; fn cbh_can_buy() -> bool = civ_direct::cbh_can_buy;
    @sim_world: &ee_sim::World; fn cbh_campaign_name(out: EeScreensShimOut) -> bool = civ_direct2::cbh_campaign_name;
    @sim_world: &ee_sim::World; fn cbh_custom_civs() -> bool = civ_direct::cbh_custom_civs;
    fn cbh_sound_load(name: EeScreensShimText) -> Option<SampleId> = civ_direct::cbh_sound_load;
    fn cbh_sound_unload(sound: SampleId) = civ_direct::cbh_sound_unload;
    fn cbh_sound_play(sound: SampleId) = civ_direct::cbh_sound_play;
    fn cbh_message(text: EeScreensShimText) = civ_direct2::cbh_message;
    fn cbh_question(text: EeScreensShimText, question: CivQuestion) = civ_direct2::cbh_question;
    fn cbh_set_blink_flag(value: bool) = civ_direct2::cbh_set_blink_flag;
    @sim_world: &ee_sim::World; fn cbh_num_players() -> u32 = civ_direct::cbh_num_players;
    @sim_world: &ee_sim::World; fn cbh_player_civ_file_is(player: PlayerId, file: EeScreensShimText) -> bool = civ_direct2::cbh_player_civ_file_is;
    fn cbh_reset_players(players: &[PlayerId]) = civ_direct2::cbh_reset_players;
    // EEUIShell.cpp's icon bar (icon_bar_ops.rs)
    @sim_world: &ee_sim::World; fn ib_class_transport(unit: UnitHandle) -> bool = hud_controls::ib_class_transport;
    @sim_world: &ee_sim::World; fn ib_class_air_base(unit: UnitHandle) -> bool = hud_controls::ib_class_air_base;
    @sim_world: &ee_sim::World; fn ib_class_paratrooper_bomber(unit: UnitHandle) -> bool = hud_controls::ib_class_paratrooper_bomber;
    @sim_world: &ee_sim::World; fn ib_class_family(unit: UnitHandle) -> FamilyId = hud_controls::ib_class_family;
    @sim_world: &ee_sim::World; fn ib_queued_goal(unit: UnitHandle, queue: u8) -> bool = screen_actions::ib_queued_goal;
    @sim_world: &ee_sim::World; fn ib_goals_empty(unit: UnitHandle) -> bool = hud_controls::ib_goals_empty;
    @sim_world: &ee_sim::World; fn ib_goal_front_none(unit: UnitHandle) -> bool = hud_controls::ib_goal_front_none;
    // Network civilization requests (gamecpp/message.rs)
    // EEUserInterface.cpp's message host (ui_message_calls.rs)
    @world_cell: &crate::sim_world::WorldCell; fn uim_pause() = hud_controls::uim_pause;
    @world_cell: &crate::sim_world::WorldCell; fn uim_resume() = hud_controls::uim_resume;
    @sim_world: &mut ee_sim::World; fn uim_resize_game() = hud_controls::uim_resize_game;
    @sim_world: &mut ee_sim::World; fn uim_resize_menu() = hud_controls::uim_resize_menu;
    @sim_world: &mut ee_sim::World; fn uim_screen_active() = uit_direct::uim_screen_active;
    fn uim_has_manager() -> bool = uit_globals::uim_has_manager;
    fn uim_main_form() -> Option<FormKey> = obj_direct::uim_main_form;
    @sim_world: &mut ee_sim::World; fn hud_update(main: Option<FormKey>, update: crate::hud::main_form::HudUpdate) = crate::hud::main_form_ffi::apply_update;
    @world_cell: &crate::sim_world::WorldCell; fn uim_gfx_post_pause() -> bool = gfx_direct::uim_post_pause;
    @world_cell: &crate::sim_world::WorldCell; fn uim_gfx_post_resume() = gfx_direct::post_resume;
    @world_cell: &crate::sim_world::WorldCell; fn uim_reset_gfx_values() = crate::ui_runtime::ui_manager_ffi::reset_graphics_values;
    @world_cell: &crate::sim_world::WorldCell; fn uim_save_screenshot(width: i32, plain: bool) = crate::gamecpp::graphics::save_screenshot_and_wait;
    @world_cell: &crate::sim_world::WorldCell; fn uim_post_gfx_all() = gfx_direct::post_graphics_all;
    @sim_world: &mut ee_sim::World; fn uim_show_information(main: Option<FormKey>, key: usize, dialog: crate::ui_runtime::ui_objects::QueuedDialog) = screen_actions::uim_show_information;
    @sim_world: &ee_sim::World; fn uim_show_epoch_name() = ui_direct::show_epoch_name;
    fn uim_show_loading_text(text: u32) = ui_direct::show_loading_text;
    @sim_world: &mut ee_sim::World; fn uim_update_lobby(update: crate::ui_runtime::ui_thread::LobbyUpdate) = crate::ui_runtime::ui_thread_ffi::update_lobby;
    @sim_world: &mut ee_sim::World; fn uim_show_lag_status(player: u32, lagging: bool) = crate::ui_runtime::ui_game_ffi::ui_show_lag_status;
    @sim_world: &mut ee_sim::World; fn uim_select_tab(tab: u8, page: i32) = screen_actions::uim_select_tab;
    // EEUserInterface.cpp's game host (ui_game_calls.rs)
    @sim_world: &mut ee_sim::World; fn ug_screen_active(active: bool) = uit_direct::ug_screen_active;
    @sim_world: &mut ee_sim::World; @world_cell: &crate::sim_world::WorldCell; fn ug_path_reset() = screen_actions::ug_path_reset;
    @sim_world: &mut ee_sim::World; fn ug_sight_on() = uit_globals::ug_sight_on;
    @sim_world: &mut ee_sim::World; @world_cell: &'static crate::sim_world::WorldCell; fn ug_restart_units() = cpp_direct::ug_restart_units;
    @sim_world: &mut ee_sim::World; fn ug_resize_game(a: bool, b: bool) = hud_controls::ug_resize_game;
    @sim_world: &mut ee_sim::World; fn ug_resize_menu(a: bool, b: bool) = hud_controls::ug_resize_menu;
    @sim_world: &mut ee_sim::World; @world_cell: &crate::sim_world::WorldCell; fn ug_prepare_save() = cpp_direct::ug_prepare_save;
    @world_cell: &crate::sim_world::WorldCell; fn ug_music() = uit_globals::ug_music;
    @sim_world: &mut ee_sim::World; fn ug_save_scenario(why: EeScreensShimOut) -> i64 = screen_actions::ug_save_scenario;
    fn ug_save_error(why: EeScreensShimText) = screen_actions::ug_save_error;
    @world_cell: &crate::sim_world::WorldCell; fn ug_timer_running() -> bool = uit_direct::ug_timer_running;
    @world_cell: &crate::sim_world::WorldCell; fn ug_stop_sounds() = crate::gamecpp::startup::stop_sounds;
    @sim_world: &mut ee_sim::World; fn ug_options_defaults() = uit_world::ug_options_defaults;
    fn ug_file_is_scenario(name: EeScreensShimText) -> bool = screen_actions::ug_file_is_scenario;
    fn ug_sim_run() -> bool = screen_actions::ug_sim_run;
    fn ug_has_communications() -> bool = uit_globals::ug_has_communications;
    fn ug_is_client() -> bool = uit_globals::ug_is_client;
    fn ug_server_lost_after_loading() -> bool = hud_controls::ug_server_lost_after_loading;
    fn ug_lobby_open() -> bool = crate::lobby::entry::lobby_open;
    @sim_world: &mut ee_sim::World; fn ug_create_editor() = cpp_direct::ug_create_editor;
    @world: &mut crate::sim_world::ReleasedWorld<'_>; @world_cell: &'static crate::sim_world::WorldCell; fn ug_load_scendefault() -> i64 = screen_actions::ug_load_scendefault;
    fn ug_stop_one_shots() = uit_sound::ug_stop_one_shots;
    @world_cell: &crate::sim_world::WorldCell; fn ug_graphics_paused() -> bool = uit_direct::ug_graphics_paused;
    @sim_world: &ee_sim::World; fn ug_can_buy_civ() -> bool = uit_world::ug_can_buy_civ;
    @sim_world: &ee_sim::World; fn ug_custom_civs() -> bool = uit_direct::ug_custom_civs;
    @sim_world: &mut ee_sim::World; @world_cell: &'static crate::sim_world::WorldCell; fn ug_continents_clear() = crate::ui_runtime::ui_game_ffi::continents_clear;
    @sim_world: &mut ee_sim::World; @world_cell: &'static crate::sim_world::WorldCell; fn ug_continents_build() = crate::ui_runtime::ui_game_ffi::continents_build;
    @sim_world: &mut ee_sim::World; @world_cell: &'static crate::sim_world::WorldCell; fn ug_land_continents() = crate::ui_runtime::ui_game_ffi::land_continents;
    @sim_world: &mut ee_sim::World; fn ug_apply_engines(owner: &'static crate::sim_world::WorldCell, seed: u32) = cpp_direct::ug_apply_engines;
    @sim_world: &mut ee_sim::World; @world_cell: &'static crate::sim_world::WorldCell; fn ug_max_players() = crate::ui_runtime::ui_game_ffi::max_players;
    @sim_world: &mut ee_sim::World; @world_cell: &'static crate::sim_world::WorldCell; fn ug_world_clear() = crate::ui_runtime::ui_game_ffi::world_clear;
    @sim_world: &mut ee_sim::World; @world_cell: &'static crate::sim_world::WorldCell; fn ug_state_clear() = crate::ui_runtime::ui_game_ffi::state_clear;
    @world_cell: &crate::sim_world::WorldCell; @world: &mut crate::sim_world::ReleasedWorld<'_>; fn ug_wait_for_preload() = crate::ui_runtime::ui_game_ffi::wait_for_preload;
    @world_cell: &crate::sim_world::WorldCell; fn ug_unload_media() = crate::ui_runtime::ui_game_ffi::unload_media;
    @sim_world: &mut ee_sim::World; fn ug_actions_clear() = crate::commands::runtime::clear;
    @sim_world: &mut ee_sim::World; @world_cell: &'static crate::sim_world::WorldCell; fn ug_edit_civilization() = crate::ui_runtime::ui_game_ffi::edit_civilization;
    @sim_world: &mut ee_sim::World; @world_cell: &'static crate::sim_world::WorldCell; fn ug_create_civilization(civ: CivSource) = crate::ui_runtime::ui_game_ffi::create_civilization;
    // the civilization capture (civ_capture.rs)
    // the HUD classes' bodies (hud_bodies.rs, UI lane round 12)
    fn mfb_group_main(form: Option<FormKey>) = screen_actions::mfb_group_main;
    fn mfb_release_grab_scroll() = cpp_direct::mfb_release_grab_scroll;
    fn mfb_scroll_dereference(form: Option<FormKey>) = obj_direct::mfb_scroll_dereference;
    fn mfb_mouse_click_dereference(form: Option<FormKey>) = obj_direct::mfb_mouse_click_dereference;
    fn mfb_lasso_dereference(form: Option<FormKey>) = obj_direct::mfb_lasso_dereference;
    fn mfb_group_delete(form: Option<FormKey>) = screen_actions::mfb_group_delete;
    fn mfb_poll_delete(form: Option<FormKey>) = hud_controls::mfb_poll_delete;
    fn mfb_build_dereference(form: Option<FormKey>) = obj_direct::mfb_build_dereference;
    fn mfb_calamity_dereference(form: Option<FormKey>) = obj_direct::mfb_calamity_dereference;
    fn mfb_unit_hack_delete(form: Option<FormKey>) = hud_controls::mfb_unit_hack_delete;
    // the civilization manager's bodies (civ_manager_obj.rs, UI lane round 12)
    fn civm_powers_cost() -> i64 = civ_direct2::civm_powers_cost;
    // the civilization file load (civ_load.rs, UI lane round 12)
    fn civl_directory(user: bool, out: EeScreensShimOut) = civ_direct2::civl_directory;
    fn civl_file(directory: EeScreensShimText, name: EeScreensShimText, out: EeScreensShimOut) -> ee_base::fs::Result<()> = civ_direct2::civl_file;
    fn civl_message(text: EeScreensShimText) = civ_direct2::civl_message;
    fn civl_capture(name: EeScreensShimText, user: bool, result: i32, civ_name: EeScreensShimText, upgrades: &[CivUpgrade], owner: &ee_sim::app::capture::Recording) = civ_direct2::civl_capture;
    // the status button's bodies (hud_more.rs, UI lane round 13)
    // the free UI helpers' (ui_helpers.rs; EEScreens.cpp, EEUIManager.cpp)
    fn uh_translate(text: EeScreensShimText, id: Option<u32>, out: EeScreensShimOut) = str_direct::uh_translate;
    fn uh_comms_started() -> bool = es_direct::uh_comms_started;
    fn uh_comms_multiplayer() -> bool = es_direct::uh_comms_multiplayer;
    @sim_world: &ee_sim::World; fn uh_has_scenario() -> bool = es_direct::uh_has_scenario;
    @sim_world: &ee_sim::World; fn uh_is_campaign() -> bool = es_direct::uh_is_campaign;
    @sim_world: &ee_sim::World; fn uh_intro_media_copy() = screen_actions::uh_intro_media_copy;
    fn uh_intro_has_media() -> bool = crate::menu::scenario_intro::live::has_media;
    @sim_world: &mut ee_sim::World; fn uh_switch_to_form(screen: ScreenId) = es_direct::uh_switch_to_form;
    @sim_world: &mut ee_sim::World; fn uh_open_form(screen: ScreenId) = es_direct::uh_open_form;
    fn uh_current_form_is(screen: ScreenId) -> bool = es_direct::uh_current_form_is;
    fn uh_in_game_form() -> bool = screen_actions::uh_in_game_form;
    fn uh_post_screen_shot(size: i32, plain: bool) = ui_make::uh_post_screen_shot;
}
