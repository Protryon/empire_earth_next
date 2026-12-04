// EEUnit.h: EEUnitClassUpgrade, EEUnit, EEComplexUnit, and EEUnitClass.
#ifndef EE_EEUNIT_H
#define EE_EEUNIT_H
#include <vector>
#include "lle/UList.h"
#include "lle/U2DPoint.h"
#include "lle/GEColor.h"
#include "lle/GEPhysicalModel.h"
#include "ee/EEAreaEffect.h"
#include "ee/EEEffectManager.h"
#include "ee/EEResourceType.h"
#include "ee/EEUnitAction.h"
#include "ee/EEUnitVectorItem.h"
#include "ee/EEUnitClassImprovement.h"
#include "ee/RTSUnit.h"

class EEComplexUnit;
template <class T> class UMemoryPool;
class EEGraphicObject;
typedef EEGraphicObject EEModel;
class EEUnitClass;
class EEPhysicsModel;

class EEUnitClassUpgrade : public EeUnitsUnitClassUpgradeLinks, public EeUnitsUnitClassUpgradeFields {
public:
    EEUnitClassImprovement mImprovement;
    UWideString mName;
    volatile bool mIsLoadingMedia;
    volatile bool mIsLoadingButtons;
};
typedef EEUnitClassUpgrade EEUnitStats;

class EEUnit : public RTSUnitReferenceCount, public EeUnitsRtsUnitFields, public EeUnitsUnitFields {
public:
    EEUnit();
    ~EEUnit();
    static EEUnit* Create() { return new EEUnit; }
    void LastDereference();
};

class EEUnitStoreModel : public GEPhysicalModel {
public:
    EEUnitStoreModel() {}
    EEUnitStoreModel(const EEUnitStoreModel&) = delete;
    EEUnitStoreModel& operator=(const EEUnitStoreModel&) = delete;
};

class EEComplexUnit : public EEUnit, public EeUnitsComplexUnitFields {
public:
    static UMemoryPool<EEComplexUnit> sMemoryPool;
    EEComplexUnit();
    ~EEComplexUnit();
    EeUnitsWaypoints* mWaypoints;
    std::vector<EEUnitVectorItem> mGoalQueues;
    UList<EEComplexUnit*> mContacts;
    EEUnitStoreModel mPhysicalModel;
};

extern std::vector<EEUnitClass*> gUnitClassTable;
inline unsigned long EEUnitClassCount() { return (unsigned long)gUnitClassTable.size(); }

struct EEUnitClassRecord;
class EEUnitClass : public UReferenceCounter, public EeUnitsUnitClassFields, public EeUnitsUnitClassLinks {
public:
    EEUnitClass(long inIsComplex, EEUnitClassRecord* inRecord, EEPhysicsModel* inPhysicsModel);
    ~EEUnitClass();

    UString mAIScriptName;
    UString mName;
    std::vector<long> mResearchTechnologies;
    volatile bool mIsMediaLoaded;
};
#endif
