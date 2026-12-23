//! `EEUnitClassUpgrade`'s plain members, a player's upgrade of a unit class (`mStats` of every unit of that class and
//! player), as a Rust record the C++ class derives from (R5b.4, the twenty-eighth round: `class EEUnitClassUpgrade :
//! public EeUnitsUnitClassUpgradeFields`, ee/EEUnit.h). The fields keep their C++ names and types and their order
//! (+0x84 `mAreaEffectScale` .. +0x168 `mIsInitialized` in the original); the two volatile busy flags stay C++
//! members (a Rust field cannot be volatile). `Init` and the readers are ee_sim::units::stats'.

#![allow(non_snake_case)]

use crate::ids::{ButtonHandle, ClassId, GraphicObjectHandle, SoundObjectHandle};

/// `EEUnitClassUpgrade`'s plain members (ee/EEUnit.h), in the class's order.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeUnitsUnitClassUpgradeFields {
    pub mAreaEffectScale: f32,
    pub mConversionResistance: f32,
    pub mConversionRate: f32,
    pub mCostScale: f32,
    pub mBuildTimeScale: f32,
    pub mScale: f32,
    pub mRange: f32,
    pub mAreaEffect: f32,
    pub mLineOfSight: f32,
    pub mAcceleration: f32,
    pub mMaxVelocity: f32,
    pub mAngularAcceleration: f32,
    pub mMaxAngularVelocity: f32,
    pub mTurretMaxAngularVelocity: f32,
    /// `EEComplexUnit::SetVelocity` keeps `mF21C` at least this (`Init`: the smaller of acceleration and top speed)
    pub mBC: f32,
    /// the projectile's launch speed (`SetRange`)
    pub mLaunchSpeed: f32,
    pub mInverseAcceleration: f32,
    pub mInverseAngularAcceleration: f32,
    pub mInverseMaxAngularVelocity: f32,
    pub mInverseMaxVelocity: f32,
    pub mInverseTurretMaxAngularVelocity: f32,
    pub mAttack: f32,
    pub mLeadership: f32,
    /// per weapon kind
    pub mArmor: [f32; 6],
    pub mCameraFocus: f32,
    pub mAreaEffectTemplates: [i32; 4],
    pub mWonderUnitSet: i32,
    pub mGatherTimes: [i32; 7],
    pub mPowerRegeneration: i32,
    pub mFlightTime: i32,
    pub mWorkRate: i32,
    pub mReloadTime: i32,
    pub mMaxObjectCarry: i32,
    pub mRepairRate: i32,
    pub mMaxHitPoints: i32,
    pub mPower: i32,
    pub mCarryAmount: i32,
    pub mHealingPoints: i32,
    pub mRegeneration: i32,
    /// the terrains the unit crosses, a bit per terrain type (0x4000: forest)
    pub mTerrainMask: u32,
    pub mCanFireOverWalls: bool,
    pub mBuildsOnElevation: bool,
    pub mConvertsBuildings: bool,
    pub mConvertsPriests: bool,
    pub mIsInitialized: bool,
}

/// `EEUnitClassUpgrade`'s handle and ID members (units round 11; were C++ members of ee/EEUnit.h), its first base
/// before [`EeUnitsUnitClassUpgradeFields`]: the class it upgrades, then the eight media members `Media()` walks as
/// one array from `mButton` (button, model, creation and death sounds, two acknowledge and two selection sounds).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeUnitsUnitClassUpgradeLinks {
    /// the constructor's argument (`Init` reads the class)
    pub mUnitClass: Option<ClassId>,
    /// the unit's portrait button
    pub mButton: Option<ButtonHandle>,
    /// `EEUnit::GetModel`'s
    pub mModel: Option<GraphicObjectHandle>,
    pub mCreationSound: Option<SoundObjectHandle>,
    /// `EEUnitClass::UnitDied` plays it where the unit dies
    pub mDeathSound: Option<SoundObjectHandle>,
    pub mAcknowledgeSounds: [Option<SoundObjectHandle>; 2],
    pub mSelectionSounds: [Option<SoundObjectHandle>; 2],
}

use crate::units::upgrade_media::{MediaLink, SoundSlot};

impl EeUnitsUnitClassUpgradeLinks {
    pub fn sound(&self, slot: SoundSlot) -> Option<SoundObjectHandle> {
        match slot {
            SoundSlot::Creation => self.mCreationSound,
            SoundSlot::Death => self.mDeathSound,
            SoundSlot::AcknowledgeFirst => self.mAcknowledgeSounds[0],
            SoundSlot::AcknowledgeSecond => self.mAcknowledgeSounds[1],
            SoundSlot::SelectionFirst => self.mSelectionSounds[0],
            SoundSlot::SelectionSecond => self.mSelectionSounds[1],
        }
    }
    pub fn set_media(&mut self, link: MediaLink) {
        match link {
            MediaLink::Button(button) => self.mButton = Some(button),
            MediaLink::Model(model) => self.mModel = Some(model),
            MediaLink::Sound(slot, sound) => {
                *match slot {
                    SoundSlot::Creation => &mut self.mCreationSound,
                    SoundSlot::Death => &mut self.mDeathSound,
                    SoundSlot::AcknowledgeFirst => &mut self.mAcknowledgeSounds[0],
                    SoundSlot::AcknowledgeSecond => &mut self.mAcknowledgeSounds[1],
                    SoundSlot::SelectionFirst => &mut self.mSelectionSounds[0],
                    SoundSlot::SelectionSecond => &mut self.mSelectionSounds[1],
                } = Some(sound);
            }
        }
    }
}

#[cfg(test)]
mod links_tests {
    use super::*;

    #[test]
    fn setting_one_media_member_preserves_all_others() {
        let mut links = EeUnitsUnitClassUpgradeLinks::default();
        let slots = [
            SoundSlot::Creation,
            SoundSlot::Death,
            SoundSlot::AcknowledgeFirst,
            SoundSlot::AcknowledgeSecond,
            SoundSlot::SelectionFirst,
            SoundSlot::SelectionSecond,
        ];
        links.set_media(MediaLink::Button(ButtonHandle::fixture(1)));
        links.set_media(MediaLink::Model(GraphicObjectHandle::fixture(2)));
        for (i, slot) in slots.into_iter().enumerate() {
            links.set_media(MediaLink::Sound(slot, SoundObjectHandle::fixture(i + 3)));
        }
        let sounds = |tags: [usize; 2]| tags.map(SoundObjectHandle::from_raw);
        assert_eq!((links.mButton, links.mModel), (ButtonHandle::from_raw(1), GraphicObjectHandle::from_raw(2)));
        assert_eq!(slots.map(|slot| links.sound(slot)), [3, 4, 5, 6, 7, 8].map(SoundObjectHandle::from_raw));
        assert_eq!([links.mCreationSound, links.mDeathSound], sounds([3, 4]));
        assert_eq!(links.mAcknowledgeSounds, sounds([5, 6]));
        assert_eq!(links.mSelectionSounds, sounds([7, 8]));
    }

    #[test]
    fn the_eight_media_members_are_one_array() {
        let p = std::mem::size_of::<Option<SoundObjectHandle>>();
        assert_eq!(std::mem::offset_of!(EeUnitsUnitClassUpgradeLinks, mSelectionSounds) + 2 * p, 9 * p);
        assert_eq!(std::mem::offset_of!(EeUnitsUnitClassUpgradeLinks, mButton), p);
        assert!(EeUnitsUnitClassUpgradeLinks::default().mModel.is_none());
        assert!(EeUnitsUnitClassUpgradeLinks::default().mUnitClass.is_none());
    }
}
