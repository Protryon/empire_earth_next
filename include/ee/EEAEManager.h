// EEAEManager.h
#ifndef EE_EEAEMANAGER_H
#define EE_EEAEMANAGER_H
class FSFile;

#include "ee/EEAreaEffect.h"

class EEAEManager : public EeAreaEffectManagerFields {
public:
    long Load(FSFile* inFile) { return ee_screens_aes_load_templates(this, inFile); } // original-backed 0x27b079; caller1414a3, FSFile IO proof
    EEAEManager() : EeAreaEffectManagerFields() {}
    ~EEAEManager() { ee_screens_aem_destroy(this); }
    bool HasAreaEffect2(long inKind, long inX, long inY, long inPlayer)
    {
        return ee_screens_aem_find(this, inKind, (float)inX, (float)inY, (unsigned long)inPlayer, true, NULL) != NULL;
    }
    void CollectEffects(float inRadius, GE2DPoint& inLocation, unsigned long inPlayerID, EeAreaEffectList* inList, EEComplexUnit* inUnit)
    {
        ee_screens_aem_collect(inRadius, inLocation.mX, inLocation.mY, inPlayerID, inList, inUnit);
    }

};

extern EEAEManager gAEManager;
#endif
