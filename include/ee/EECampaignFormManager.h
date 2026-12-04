// EECampaignFormManager.h
#ifndef EE_EECAMPAIGNFORMMANAGER_H
#define EE_EECAMPAIGNFORMMANAGER_H
#include <vector>
#include "rust/game/campaign.h"
#include "rust/game/records.h"

class EECampaign {
public:
    EECampaign();
    void SetCampaignScenarios(const std::vector<UWideString>& inScenarios) { this->mScenarios = inScenarios; }
    const std::vector<UWideString>& GetScenarios() { return this->mScenarios; }

    std::vector<UWideString> mScenarios;    // +0x00
    UWideString mAuthorEmail;               // +0x10
    UWideString mAuthorName;                // +0x24
    UWideString mBackgroundImage;           // +0x38
    UWideString mDescription;               // +0x4c
    UWideString mCampaignName;              // +0x60
    UWideString mDirectory;                 // +0x74
    UWideString mPassword;                  // +0x88
    UWideString mRequiredCiv;               // +0x9c
};

inline EeScreensCampaignForm* EECampaignForm() { return static_cast<EeScreensCampaignForm*>(ee_campaign_form_manager()); }
inline EECampaign& EECampaignOf(void* inManager) { return *static_cast<EECampaign*>(static_cast<EeScreensCampaignForm*>(inManager)->mCampaign); }

extern UString gCampaignExtension;
#endif
