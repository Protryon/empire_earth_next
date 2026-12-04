// EEUnit.h: EEUnitClassUpgrade, EEUnit, EEComplexUnit, and EEUnitClass.
// Plain fields live in Rust records (EeUnits*Fields / EeUnits*Links); virtual dispatch is in Rust.
#ifndef EE_EEUNIT_H
#define EE_EEUNIT_H

#include "ee/EEAreaEffect.h"
#include "ee/EEEffectManager.h"
#include <vector>
#include "lle/UList.h"
#include "lle/U2DPoint.h"
#include "lle/GEColor.h"
#include "ee/EEResourceType.h"
#include "lle/GEPhysicalModel.h"

class EEComplexUnit;
template <class T> class UMemoryPool;
class EEGraphicObject;
typedef EEGraphicObject EEModel;
class EETechTreeNode;
class EEUnit;
typedef struct EeUnitsPatrolGroup EEPPatrolGroup;
#include "ee/EEUnitAction.h"
class EEUnitBehavior;
#include "ee/EEUnitVectorItem.h"
class EEPlayer;
class EEUnitClass;
class EEUnitGoal;
class EEPhysicsModel;

#include "ee/EEUnitClassImprovement.h"
#include "ee/EEUnitKind.h"

class EEUnitClassUpgrade : public EeUnitsUnitClassUpgradeLinks, public EeUnitsUnitClassUpgradeFields {
public:
    EEUnitClassUpgrade(EEUnitClass* inUnitClass);
    ~EEUnitClassUpgrade();

    uint64_t Media(int32_t inOp, long inArg, EEPlayer* inPlayer, void* inValue);
    void SetName(UWideString inName) { this->mName = inName; }
    void ChangeLevel(long inImprovement, long inDelta) { this->mImprovement.ChangeLevel(this->mUnitClass, this, inImprovement, inDelta); }
    long Load(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& inFile);
    EEUnitClass* GetUnitClass() { return this->mUnitClass; }
    long Save(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& outFile);
    float GetScale() const { return this->mScale; }
    float GetMaxVelocity() const { return this->mMaxVelocity; }
    float GetAcceleration() const { return this->mAcceleration; }
    float GetLineOfSight() const { return this->mLineOfSight; }

    EEUnitClassImprovement mImprovement;    // +0x04
    UWideString mName;                      // +0x4c
    volatile bool mIsLoadingMedia;          // +0x169
    volatile bool mIsLoadingButtons;        // +0x16a
};
typedef EEUnitClassUpgrade EEUnitStats;

#include "ee/RTSUnit.h"

class EEUnit : public RTSUnitReferenceCount, public EeUnitsRtsUnitFields, public EeUnitsUnitFields {
public:
    void Reference() { this->mReferenceCount++; }
    void Dereference() { if (this->mReferenceCount > 1) this->mReferenceCount--; else this->LastDereference(); }
    long Load(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& inFile) { return ee_units_unit_file(true, this, (int)this->mObjectKind.mValue, inMajorVersion, inMinorVersion, &inFile); }
    long Save(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& outFile) { return ee_units_unit_file(false, this, (int)this->mObjectKind.mValue, inMajorVersion, inMinorVersion, &outFile); }
    void LastDereference();
    unsigned long GetUnitID() const { return this->mUnitID; }
    long GetTileX() const { return this->mTileX; }
    long GetTileY() const { return this->mTileY; }
    EETileCoordinate GetTile() const { return EETileCoordinate(this->mTileX, this->mTileY); }
    EEComplexUnit* GetComplexUnit() const { return this->mComplexUnit; }
    EEUnitClass* GetClass() const { return this->mUnitClass; }
    EEUnitClassUpgrade* GetStats() { return this->mStats; }
    EEUnitClass* GetUnitClass() const { return this->mUnitClass; }
    EEPlayer* GetPlayer() const { return this->mPlayer; }
    EETechTreeNode* GetTechTreeNode();

    ~EEUnit();
    EEModel* GetModel();
    bool IsFoundation();
    void GetPosition(GE3DPoint& outPosition);

    EEUnit();
    bool CanGather(EEUnit* inUnit, long inX, long inY, bool inIsVisible, bool inIgnoreAmount);
    static EEUnit* Create(EEUnitClass* inClass, long inX, long inY, EEPlayer* inPlayer);
    static EEUnit* Create() { return new EEUnit; }
    void Init(EEUnitClass* inClass, long inX, long inY, EEPlayer* inPlayer);
    void Init(EEUnitClass* inClass, EEPlayer* inPlayer);
    void SetHitPoints(long inHitPoints);
    void MoveTo(long inX, long inY, bool inUpdateTiles);
};

// EEComplexUnit::mPhysicalModel: GEPhysicalModel layout; location setters notify EEUnitStoreMoved.
class EEUnitStoreModel : public GEPhysicalModel {
public:
    EEUnitStoreModel() {}
    EEUnitStoreModel(const EEUnitStoreModel& inOther) = delete;
    EEUnitStoreModel& operator=(const EEUnitStoreModel& inOther) = delete;
    void SetLocation(const GETransformation& inLocation) { GEPhysicalModel::SetLocation(inLocation); EEUnitStoreMoved(this); }
    void SetLocationXY(float inX, float inY) { GEPhysicalModel::SetLocationXY(inX, inY); EEUnitStoreMoved(this); }
    void SetLocationXYZ(const GE3DPoint& inPoint) { GEPhysicalModel::SetLocationXYZ(inPoint); EEUnitStoreMoved(this); }
};

EEModel* EEGetPlayerClassGraphic(EEPlayer* inPlayer, EEUnitClass* inClass);

class EEComplexUnit : public EEUnit, public EeUnitsComplexUnitFields {
public:
    static UMemoryPool<EEComplexUnit> sMemoryPool;
    void SetPower(long inValue) { if (this->mPower != inValue) this->mPower = inValue; }
    void SetHeight(float inHeight) { if (this->mHeight != inHeight) this->mHeight = inHeight; }
    EEUnitGoal* GetQueuedGoal(unsigned long inIndex);
    float GetLineOfSight() { return this->GetStats()->mLineOfSight + this->mSight; }
    float GetGrowth() const { return this->mGrowth; }
    void Set2DPosition(const U2DPoint<float>& inPoint) { if (this->mU0DC != inPoint) this->mU0DC = inPoint; }
    bool CanAttackClass(EEUnitClass* inClass);
    void SetColor(const GEColor& inColor) { if (this->mColor != inColor) this->mColor = inColor; }
    unsigned long GetNumGoalQueues() { return this->mGoalQueues.size(); }
    bool IsProtected() { return this->mIsDisabled && (this->mDisabledReason == 0x1a || this->mDisabledReason == 0x1c); }
    ~EEComplexUnit();
    EEComplexUnit();
    void Init(EEUnitClass* inClass, const GETransformation& inPlacement, EEPlayer* inPlayer, unsigned long inGoalQueueCount);
    void SetBehavior(EEUnitBehavior* inValue) { if (this->mBehavior != inValue) this->mBehavior = inValue; }

    EeUnitsWaypoints* mWaypoints;               // +0x07c
    std::vector<EEUnitVectorItem> mGoalQueues;  // +0x090
    UList<EEComplexUnit*> mContacts;            // +0x0c4
    EEUnitStoreModel mPhysicalModel;            // +0x130
};

enum EEUnitClassWeapon { kWeaponTotal = 6, keeucwTotal = kWeaponTotal };

extern std::vector<EEUnitClass*> gUnitClassTable;
inline unsigned long EEUnitClassCount() { return (unsigned long)gUnitClassTable.size(); }

struct EEUnitClassRecord;

class EEUnitClass : public UReferenceCounter, public EeUnitsUnitClassFields, public EeUnitsUnitClassLinks {
public:
    static uint64_t H(const void* inObject) { return (uint64_t)(uintptr_t)inObject; }
    EEUnitClass(long inIsComplex, EEUnitClassRecord* inRecord, EEPhysicsModel* inPhysicsModel);
    ~EEUnitClass();
    bool IsLandBuilding();
    bool CanBeAttacked() { return !this->mIsFlare; }
    const UString& GetName() { return this->mName; }
    unsigned long GetWeapon() const { return this->mWeapon; }
    long GetTechnology() const { return this->mTechnology; }
    long GetNumResearchTechnologies() { return this->mResearchTechnologies.size(); }
    unsigned long GetCategory() const { return this->mCategory; }
    long GetUnitType() const { return this->mUnitType; }
    long GetTileSize() const { return this->mTileSize; }
    EEComplexUnit* GetLastLinked(EEComplexUnit* inUnit);
    float GetScale() const { return this->mScale; }
    float GetMaxVelocity() const { return this->mMaxVelocity; }
    float GetAcceleration() const { return this->mAcceleration; }

    UString mAIScriptName;                      // +0x008
    UString mName;                              // +0x018
    std::vector<long> mResearchTechnologies;    // +0x02c
    volatile bool mIsMediaLoaded;               // +0x328
};

#endif
