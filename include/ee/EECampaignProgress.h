// EECampaignProgress.h
#ifndef EE_EECAMPAIGNPROGRESS_H
#define EE_EECAMPAIGNPROGRESS_H
#include <vector>
#include "rust/game/campaign.h"

struct EeCampaignProgress;

class EECampaignProgress {
public:
    EECampaignProgress() : mRust(ee_campaign_progress_new()) {  }
    ~EECampaignProgress() { ee_campaign_progress_free(this->mRust); }
    long RestoreCivilization(const UWideString& inUser, const UWideString& inCampaign, const UWideString& inScenario, unsigned long inChecksum) { return ee_campaign_progress_restore(this->mRust, (const char*)inUser, (const char*)inCampaign, (const char*)inScenario, inChecksum); }
    long Load(const UWideString& inUser, const UWideString& inCampaign, unsigned long inChecksum, bool inExtract) { return ee_campaign_progress_load(this->mRust, (const char*)inUser, (const char*)inCampaign, inChecksum, inExtract); }

    EeCampaignProgress* mRust;              // (was +0x00 mCompletedScenarios, +0x10 mCivilizationKeys,
private:
    EECampaignProgress(const EECampaignProgress&);
    EECampaignProgress& operator=(const EECampaignProgress&);
};
#endif
