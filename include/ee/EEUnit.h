// EEUnit.h: EEUnit, EEComplexUnit, and EEUnitClass.
#ifndef EE_EEUNIT_H
#define EE_EEUNIT_H
#include <vector>
#include "lle/UList.h"
#include "lle/GEPhysicalModel.h"
#include "ee/EEUnitVectorItem.h"
#include "ee/RTSUnit.h"

class EEComplexUnit;
template <class T> class UMemoryPool;
class EEUnitClass;
class EEPhysicsModel;

class EEUnit : public RTSUnitReferenceCount, public EeUnitsRtsUnitFields, public EeUnitsUnitFields {
public:
    EEUnit();
    ~EEUnit();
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
