// EECivilization.h
#ifndef EE_EECIVILIZATION_H
#define EE_EECIVILIZATION_H
#include "ee/EECivUpgrade.h"
#include "rust/sim/records.h"
#include "rust/sim/tech.h"             // ee_tech_civ_base_cost, _extra_cost, _count_in_category
#include "rust/game/civilization.h"     // ee_gamecpp_civ_*: the bodies (ee_game civilization.rs)
#include "rust/sim/units.h"             // ee_civ_free, ee_civ_upgrades_clear (ee_sim player_civ.rs)

#include <vector>

class EECivilization : public EeGameCivFields {
public:
    EECivilization() : EeGameCivFields{} { ee_gamecpp_civ_init(this); }
    ~EECivilization() { ee_civ_free(this); }
    EECivilization(const EECivilization&) = delete;
    EECivilization& operator=(const EECivilization&) = delete;
    void SetPoints(long inPoints) { this->mAvailablePoints = inPoints; }   // 0x12ca99
    void AddPoints(long inAmount) { ee_gamecpp_civ_add_points(this, inAmount); }   // 0x12c73b: adds to both epoch fields and clears mB3C
    void SetPointsAndMax(long inEpoch) { this->mMaxPoints = this->mAvailablePoints = inEpoch; }   // 0x12caa3 (sets +0x38 and +0x34)
    UWideString GetName() const { return this->mName; }  // (the diplomacy form reads it through a temporary, EEUIEDSOpen 0x1d4165)
    void SetName(const UWideString& inName)   // 0x12cab0: mName = inName, mUnchanged = false (provisional name)
    {
        this->mName = inName;
        this->mUnchanged = false;
    }
    long Load(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& inFile)
    {
        return ee_gamecpp_civ_load(this, inMajorVersion, inMinorVersion, &inFile);
    }
    long Save(FSFile& outFile) { return ee_gamecpp_civ_save(this, &outFile); }   // 0x12c9ee (EEPlayer::Save; provisional name)
    long GetAvailablePoints() { return this->mAvailablePoints; }   // the points left to spend
    long GetMaxPoints() { return this->mMaxPoints; }
};
#endif
