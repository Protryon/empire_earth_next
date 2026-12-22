//! Safe little-endian binary record codec for `tables.rs` `Db*` structs (zero `unsafe`).

use crate::tables::*;

pub(crate) struct LeReader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> LeReader<'a> {
    pub(crate) fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, pos: 0 }
    }
    fn align(&mut self, a: usize) {
        let rem = self.pos % a;
        if rem != 0 {
            self.pos += a - rem;
        }
    }
    fn take<const N: usize>(&mut self) -> [u8; N] {
        let end = self.pos + N;
        let mut buf = [0u8; N];
        if end <= self.bytes.len() {
            buf.copy_from_slice(&self.bytes[self.pos..end]);
        } else if self.pos < self.bytes.len() {
            let avail = self.bytes.len() - self.pos;
            buf[..avail].copy_from_slice(&self.bytes[self.pos..]);
        }
        self.pos = end;
        buf
    }
    pub(crate) fn read<T: LeCodec>(&mut self) -> T {
        self.align(T::ALIGN);
        T::read_le(self)
    }
}

pub(crate) struct LeWriter {
    buf: Vec<u8>,
}

impl LeWriter {
    pub(crate) fn new(cap: usize) -> Self {
        Self { buf: Vec::with_capacity(cap) }
    }
    fn align(&mut self, a: usize) {
        let rem = self.buf.len() % a;
        if rem != 0 {
            self.buf.resize(self.buf.len() + (a - rem), 0);
        }
    }
    pub(crate) fn write<T: LeCodec>(&mut self, v: &T) {
        self.align(T::ALIGN);
        v.write_le(self);
    }
    pub(crate) fn finish(mut self, size: usize) -> Vec<u8> {
        debug_assert!(self.buf.len() <= size);
        self.buf.resize(size, 0);
        self.buf
    }
}

pub(crate) trait LeCodec: Sized {
    const ALIGN: usize;
    fn read_le(r: &mut LeReader<'_>) -> Self;
    fn write_le(&self, w: &mut LeWriter);
    fn zeroed_le() -> Self;
}

impl LeCodec for u8 {
    const ALIGN: usize = 1;
    fn read_le(r: &mut LeReader<'_>) -> Self {
        u8::from_le_bytes(r.take::<1>())
    }
    fn write_le(&self, w: &mut LeWriter) {
        w.buf.extend_from_slice(&self.to_le_bytes());
    }
    fn zeroed_le() -> Self {
        0
    }
}
impl LeCodec for i8 {
    const ALIGN: usize = 1;
    fn read_le(r: &mut LeReader<'_>) -> Self {
        i8::from_le_bytes(r.take::<1>())
    }
    fn write_le(&self, w: &mut LeWriter) {
        w.buf.extend_from_slice(&self.to_le_bytes());
    }
    fn zeroed_le() -> Self {
        0
    }
}
impl LeCodec for u16 {
    const ALIGN: usize = 2;
    fn read_le(r: &mut LeReader<'_>) -> Self {
        u16::from_le_bytes(r.take::<2>())
    }
    fn write_le(&self, w: &mut LeWriter) {
        w.buf.extend_from_slice(&self.to_le_bytes());
    }
    fn zeroed_le() -> Self {
        0
    }
}
impl LeCodec for i16 {
    const ALIGN: usize = 2;
    fn read_le(r: &mut LeReader<'_>) -> Self {
        i16::from_le_bytes(r.take::<2>())
    }
    fn write_le(&self, w: &mut LeWriter) {
        w.buf.extend_from_slice(&self.to_le_bytes());
    }
    fn zeroed_le() -> Self {
        0
    }
}
impl LeCodec for u32 {
    const ALIGN: usize = 4;
    fn read_le(r: &mut LeReader<'_>) -> Self {
        u32::from_le_bytes(r.take::<4>())
    }
    fn write_le(&self, w: &mut LeWriter) {
        w.buf.extend_from_slice(&self.to_le_bytes());
    }
    fn zeroed_le() -> Self {
        0
    }
}
impl LeCodec for i32 {
    const ALIGN: usize = 4;
    fn read_le(r: &mut LeReader<'_>) -> Self {
        i32::from_le_bytes(r.take::<4>())
    }
    fn write_le(&self, w: &mut LeWriter) {
        w.buf.extend_from_slice(&self.to_le_bytes());
    }
    fn zeroed_le() -> Self {
        0
    }
}
impl LeCodec for f32 {
    const ALIGN: usize = 4;
    fn read_le(r: &mut LeReader<'_>) -> Self {
        f32::from_le_bytes(r.take::<4>())
    }
    fn write_le(&self, w: &mut LeWriter) {
        w.buf.extend_from_slice(&self.to_le_bytes());
    }
    fn zeroed_le() -> Self {
        0.0
    }
}

impl<T: LeCodec, const N: usize> LeCodec for [T; N] {
    const ALIGN: usize = T::ALIGN;
    fn read_le(r: &mut LeReader<'_>) -> Self {
        core::array::from_fn(|_| T::read_le(r))
    }
    fn write_le(&self, w: &mut LeWriter) {
        for x in self {
            x.write_le(w);
        }
    }
    fn zeroed_le() -> Self {
        core::array::from_fn(|_| T::zeroed_le())
    }
}

macro_rules! impl_le_record {
    ($name:ident { $($field:ident),* $(,)? }) => {
        impl $name {
            /// The size of a record.
            pub const SIZE: usize = core::mem::size_of::<Self>();

            pub fn from_bytes(bytes: &[u8]) -> Self {
                let mut r = LeReader::new(bytes);
                Self { $($field: r.read(),)* }
            }
            pub fn zeroed() -> Self {
                Self { $($field: LeCodec::zeroed_le(),)* }
            }
            pub fn to_bytes(&self) -> Vec<u8> {
                let mut w = LeWriter::new(core::mem::size_of::<Self>());
                $(w.write(&self.$field);)*
                w.finish(core::mem::size_of::<Self>())
            }
        }
    };
}

impl_le_record!(DbAnimal {
    mLabel,
    mUnusedDatabaseID,
    mAnimalID,
    mUnitType,
    mMinHerdSize,
    mMaxHerdSize,
    mBreeds,
    mMinBirthInterval,
    mMaxBirthInterval,
    mHasLeader,
    mUnusedFlag1,
    mUnusedListValue1,
    mUnusedListValue2,
    mUnusedListValue3,
    mUnusedListValue4,
    mUnusedIsPredator,
    mUnusedFactor,
    mMinHuntInterval,
    mMaxHuntInterval,
    mMinRoamMargin,
    mMaxRoamMargin,
    mMinGrazeTime,
    mMaxGrazeTime,
    mUnusedIsFlightless,
    mIsPredator,
    mUnusedFightsBack,
    mHasParentalVengeance,
    mHasGroupAttack,
    mHasGroupFlee,
    mNewbornGrowth,
    mGrowthStep,
    mGrowInterval,
    mHerdRadius,
    mMinRestInterval,
    mMaxRestInterval,
    mUnusedPredatorFleeChance,
    mMinFollowInterval,
    mMaxFollowInterval,
    mMedia,
    mSound1,
    mSound2,
    mSound3,
    _gapF4,
});

impl_le_record!(DbUnitBehavior {
    mLabel,
    mUnusedDatabaseID,
    mIndex,
    mCanMoveFreely,
    mCanPursuePastInitialContactLOS,
    mCanTargetEnemies,
    mReturnsToInitialContactLocation,
    mCanFlee,
    mMeleeCanMoveFreely,
    mRangedCanMoveFreely,
    _gap73,
});

impl_le_record!(DbToHit { mLabel, mUnusedDatabaseID, mUnusedIndex, mPercents });

impl_le_record!(DbStartingResources { mLabel, mUnusedDatabaseID, mIndex, mNameID, mFood, mWood, mStone, mGold, mIron });

impl_le_record!(DbUpgrade {
    mLabel,
    mAttackStep,
    mHitPointsStep,
    mSpeedStep,
    mRangeStep,
    mShockArmorStep,
    mArrowArmorStep,
    mPierceArmorStep,
    mGunArmorStep,
    mLaserArmorStep,
    mMissileArmorStep,
    mFlightTimeStep,
    mLeadershipStep,
    mAreaEffectStep,
    mTransportStep,
    mAttackCost,
    mHitPointsCost,
    mSpeedCost,
    mRangeCost,
    mShockArmorCost,
    mArrowArmorCost,
    mPierceArmorCost,
    mGunArmorCost,
    mLaserArmorCost,
    mMissileArmorCost,
    mFlightTimeCost,
    mLeadershipCost,
    mRepairCost,
    mAreaEffectCost,
    mTransportCost,
    mMaxLevel,
    mUnused1,
    mIndex,
    mUnused2,
    mUnused3,
    mHasRepairStep,
});

impl_le_record!(DbColor {
    mLabel,
    mUnusedDatabaseID,
    mUnusedIndex,
    mColorRed,
    mColorGreen,
    mColorBlue,
    mColor2Red,
    mColor2Green,
    mColor2Blue,
    mColor4Red,
    mColor4Green,
    mColor4Blue,
    _gap90,
});

impl_le_record!(DbAiTargeting {
    mLabel,
    mUnusedDatabaseID,
    mUnusedIndex,
    mAttackerBonus,
    mUnusedWeight,
    mInRangeBonus,
    mFasterTargetBonus,
    mStrongerTargetBonus,
    mPreferredUnitType,
    mToHitWeight,
    mProximityWeight,
    mImmobileTargetBonus,
    mUnused1,
    mUnused2,
    mUnused3,
    mMaxValue,
});

impl_le_record!(DbTerrainType {
    mLabel,
    mUnusedDatabaseID,
    mID,
    mFirstColor,
    mLastColor,
    mNameID,
    mUnusedPaletteIndex,
    mIsInEditor,
});

impl_le_record!(DbGameVariant {
    mLabel,
    mUnusedDatabaseID,
    mIndex,
    mFactor0,
    mSet0,
    mFactor1,
    mSet1,
    mFactor2,
    mSet2,
    mFactor3,
    mSet3,
    mFactor4,
    mSet4,
    mFactor5,
    mSet5,
    mFactor6,
    mSet6,
    mFactor7,
    mSet7,
    mFactor8,
    mSet8,
    mFactor9,
    mSet9,
    mDepositFactor,
    mEpochCostFactor,
    mWorkTimeFactor,
    mMoraleBonus,
    mNameID,
    mFirstEpochCostFactor,
    mSecondEpochCostFactor,
    mCostSetFactor,
    mCostSet,
    mEarthquakeDamageFactor,
    mUnused1,
    mUnused2,
    mUnused3,
    mUnused4,
    mUnused5,
    mUnused6,
    mUnused7,
    mUnused8,
    mUnused9,
    mUnused10,
    mSelectable,
    mUnused11,
});

impl_le_record!(DbTerrain {
    mName,
    mID,
    mTextureID,
    mNameID,
    mTextureTileCoverage,
    mTerrainType,
    mColumns,
    mRows,
    mIsWater,
    mHasAlpha,
    mIsInEditor,
    mColorType,
    mFirst,
    mLast,
    mAmbientUnitChance,
    mWaterAnimationPeriod,
    mWaterDepth,
    mRed,
    mGreen,
    mBlue,
    _gapBC,
    mIsAmbientsOnly,
});

impl_le_record!(DbCliffTerrain { mName, mIndex, mFirstTerrain, mLastTerrain, mUnusedValue, mUnusedFlag });

impl_le_record!(DbButton { mLabel, mFileName, mID, mRow, mColumn, mPosition, mHotKey });

impl_le_record!(DbDamageTable { mLabel, mUnusedDatabaseID, mUnusedIndex, mDamage });

impl_le_record!(DbSound {
    mLabel,
    mUnusedDatabaseID,
    mUnusedIndex,
    mMaxInstances,
    mCategory,
    mUnusedPriority,
    mLooping,
    mVolume,
    _gap80,
});

impl_le_record!(DbGraphicEffect {
    mLabel,
    mUnusedDatabaseID,
    mID,
    mKind,
    mTagPointKind,
    mMediaIndex,
    mStartSize,
    mHeight,
    mAlpha,
    mTime1,
    mTime2,
    mDuration,
    mIntParam1,
    mIntParam2,
    mIntParam3,
    mLinkedEffectIndex1,
    mLinkedEffectIndex2,
    mLinkedEffectIndex3,
    mNameStringId,
    mParam1,
    mParam2,
    mParam3,
    mParam4,
    mParam5,
    mParam6,
    mParam7,
    mParam8,
    mParam9,
    mParam10,
    mParam11,
    mEmitPositionSpread,
    mFlag1,
    mFlag2,
    mIsScenarioListed,
    mIsEmitFlat,
    mEndsWithUnitOrDuration,
    mDetailLevel,
});

impl_le_record!(DbMusic {
    mUnusedDatabaseID,
    mUnusedIndex,
    mLabel,
    mFileName,
    mReverbGain,
    mReverbHighFreqRTRatio,
    mReverbMix,
    mReverbTime,
    _gapB0,
    mInEpoch,
    _gapC3,
});

impl_le_record!(DbGraphicObject {
    mLabel,
    mUnusedDatabaseID,
    mMediaIndex,
    mIsDrawn,
    mUnusedBuildingValue1,
    mUnusedBuildingValue2,
    mSharesFrames0,
    mFirstFrame0,
    mLastFrame0,
    mFrameTime0,
    mLoops0,
    mUnusedHoldTime0,
    mSound1Frame0,
    mSound2Frame0,
    mSound1Index0,
    mSound2Index0,
    mIsSpeedScaled0,
    mSharesFrames13,
    mFirstFrame13,
    mLastFrame13,
    mFrameTime13,
    mLoops13,
    mHoldTime13,
    mSound1Frame13,
    mSound2Frame13,
    mSound1Index13,
    mSound2Index13,
    mIsSpeedScaled13,
    mSharesFrames7,
    mFirstFrame7,
    mLastFrame7,
    mFrameTime7,
    mLoops7,
    mHoldTime7,
    mSound1Frame7,
    mSound2Frame7,
    mSound1Index7,
    mSound2Index7,
    mIsSpeedScaled7,
    mSharesFrames8,
    mFirstFrame8,
    mLastFrame8,
    mFrameTime8,
    mLoops8,
    mHoldTime8,
    mSound1Frame8,
    mSound2Frame8,
    mSound1Index8,
    mSound2Index8,
    mIsSpeedScaled8,
    mSharesFrames4,
    mFirstFrame4,
    mLastFrame4,
    mFrameTime4,
    mLoops4,
    mHoldTime4,
    mIsSpeedScaled4,
    mSharesFrames5,
    mFirstFrame5,
    mLastFrame5,
    mFrameTime5,
    mLoops5,
    mHoldTime5,
    mIsSpeedScaled5,
    mSharesFrames12,
    mFirstFrame12,
    mLastFrame12,
    mFrameTime12,
    mLoops12,
    mHoldTime12,
    mSound1Frame12,
    mSound2Frame12,
    mSound1Index12,
    mSound2Index12,
    mIsSpeedScaled12,
    mSharesFrames11,
    mFirstFrame11,
    mLastFrame11,
    mFrameTime11,
    mLoops11,
    mHoldTime11,
    mSound1Frame11,
    mSound2Frame11,
    mSound1Index11,
    mSound2Index11,
    mIsSpeedScaled11,
    mSharesFrames9,
    mFirstFrame9,
    mLastFrame9,
    mFrameTime9,
    mLoops9,
    mHoldTime9,
    mSound1Frame9,
    mSound2Frame9,
    mSound1Index9,
    mSound2Index9,
    mIsSpeedScaled9,
    mSharesFrames10,
    mFirstFrame10,
    mLastFrame10,
    mFrameTime10,
    mLoops10,
    mHoldTime10,
    mSound1Frame10,
    mSound2Frame10,
    mSound1Index10,
    mSound2Index10,
    mIsSpeedScaled10,
    mSharesFrames6,
    mFirstFrame6,
    mLastFrame6,
    mFrameTime6,
    mLoops6,
    mHoldTime6,
    mSound1Frame6,
    mSound2Frame6,
    mSound1Index6,
    mSound2Index6,
    mIsSpeedScaled6,
    mSharesFrames3,
    mFirstFrame3,
    mLastFrame3,
    mFrameTime3,
    mLoops3,
    mHoldTime3,
    mSound1Frame3,
    mSound2Frame3,
    mSound1Index3,
    mSound2Index3,
    mIsSpeedScaled3,
    mSharesFrames1,
    mFirstFrame1,
    mLastFrame1,
    mFrameTime1,
    mLoops1,
    mHoldTime1,
    mSound1Frame1,
    mSound2Frame1,
    mSound1Index1,
    mSound2Index1,
    mIsSpeedScaled1,
    mSharesFrames2,
    mFirstFrame2,
    mLastFrame2,
    mFrameTime2,
    mLoops2,
    mHoldTime2,
    mSound1Frame2,
    mSound2Frame2,
    mSound1Index2,
    mSound2Index2,
    mIsSpeedScaled2,
    mUnusedIsBuilding,
    mUnusedIsSprite,
    _gap291,
    mUnusedDummyValue,
    mUnusedBaseGraphic,
    mAlphaReference,
    mUnusedBuildingIndex,
    _gap2A8,
    mKind,
    mHasAlpha,
    mOpacity,
    _gap2B8,
    mMipMapBias,
    mNumMipLevelsToDrop,
    mMaxMipLevelsToDrop,
    mCreateMipMaps,
});

impl_le_record!(EeDataWorldEntry {
    mFloatValue,
    mFloatValue2,
    mUnusedDatabaseID,
    mUnusedIndex,
    mLongValue,
    mLongValue2,
    mUnused,
});

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_codecs_match_struct_sizes() {
        assert_eq!(DbAnimal::zeroed().to_bytes().len(), core::mem::size_of::<DbAnimal>());
        assert_eq!(DbUnitBehavior::zeroed().to_bytes().len(), core::mem::size_of::<DbUnitBehavior>());
        assert_eq!(DbToHit::zeroed().to_bytes().len(), core::mem::size_of::<DbToHit>());
        assert_eq!(DbStartingResources::zeroed().to_bytes().len(), core::mem::size_of::<DbStartingResources>());
        assert_eq!(DbUpgrade::zeroed().to_bytes().len(), core::mem::size_of::<DbUpgrade>());
        assert_eq!(DbColor::zeroed().to_bytes().len(), core::mem::size_of::<DbColor>());
        assert_eq!(DbAiTargeting::zeroed().to_bytes().len(), core::mem::size_of::<DbAiTargeting>());
        assert_eq!(DbTerrainType::zeroed().to_bytes().len(), core::mem::size_of::<DbTerrainType>());
        assert_eq!(DbGameVariant::zeroed().to_bytes().len(), core::mem::size_of::<DbGameVariant>());
        assert_eq!(DbTerrain::zeroed().to_bytes().len(), core::mem::size_of::<DbTerrain>());
        assert_eq!(DbCliffTerrain::zeroed().to_bytes().len(), core::mem::size_of::<DbCliffTerrain>());
        assert_eq!(DbButton::zeroed().to_bytes().len(), core::mem::size_of::<DbButton>());
        assert_eq!(DbDamageTable::zeroed().to_bytes().len(), core::mem::size_of::<DbDamageTable>());
        assert_eq!(DbSound::zeroed().to_bytes().len(), core::mem::size_of::<DbSound>());
        assert_eq!(DbGraphicEffect::zeroed().to_bytes().len(), core::mem::size_of::<DbGraphicEffect>());
        assert_eq!(DbMusic::zeroed().to_bytes().len(), core::mem::size_of::<DbMusic>());
        assert_eq!(DbGraphicObject::zeroed().to_bytes().len(), core::mem::size_of::<DbGraphicObject>());
        assert_eq!(EeDataWorldEntry::zeroed().to_bytes().len(), core::mem::size_of::<EeDataWorldEntry>());
    }
}
