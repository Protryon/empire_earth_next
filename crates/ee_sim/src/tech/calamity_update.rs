//! Class identifiers shared by cast admission and the simulation-owned spell lifecycles.

/// The calamity classes (`EECalamityEnum`, `ee/EECalamityManager.h`).
pub(crate) mod kind {
    pub(crate) const EARTHQUAKE: i32 = 3;
    pub(crate) const HURRICANE: i32 = 4;
    pub(crate) const PLAGUE: i32 = 7;
    pub(crate) const LEPROSY: i32 = 8;
    pub(crate) const VOLCANO: i32 = 9;
    pub(crate) const FIRE: i32 = 10;
    pub(crate) const MORALE: i32 = 13;
    pub(crate) const TIME_WARP: i32 = 14;
    pub(crate) const TELEPORT: i32 = 15;
    pub(crate) const AREA_EFFECT: i32 = 16;
    pub(crate) const AE_EXTRA_DAMAGE: i32 = 17;
    pub(crate) const SPECIAL_ATTACK: i32 = 18;
    pub(crate) const AE_MIND_CONTROL: i32 = 19;
    pub(crate) const CONSCRIPTION: i32 = 20;
    pub(crate) const LOGIC_BOMB: i32 = 21;
    pub(crate) const DROP_OBJECT: i32 = 22;
    pub(crate) const CLOAKING: i32 = 23;
    pub(crate) const METEOR_STORM: i32 = 24;
    pub(crate) const LINE_OF_SIGHT: i32 = 25;
    pub(crate) const SPECIAL_LOCATION: i32 = 26;
}
