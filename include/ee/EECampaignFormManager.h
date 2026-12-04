// EECampaignFormManager.h
#ifndef EE_EECAMPAIGNFORMMANAGER_H
#define EE_EECAMPAIGNFORMMANAGER_H
#include <vector>
#include "rust/game/campaign.h"
#include "rust/game/records.h"

class EECampaign {
public:
    EECampaign();                           // 0x28c08c (+0x74 = gStartupDirectory + "data\")
    bool Save(UWideString& outError) { return ee_campaign_save(this, &outError); }
    void SetCampaignScenarios(const std::vector<UWideString>& inScenarios) { this->mScenarios = inScenarios; }

    bool Load(const UWideString& inFile, UWideString& outError, bool inCheckFiles) { return ee_campaign_load(this, (const char*)inFile, &outError, inCheckFiles); }
    const std::vector<UWideString>& GetScenarios() { return this->mScenarios; }

    std::vector<UWideString> mScenarios;    // +0x00 (`_Buy` names the element type; provisional name)
    UWideString mAuthorEmail;               // +0x10
    UWideString mAuthorName;                // +0x24
    UWideString mBackgroundImage;           // +0x38
    UWideString mDescription;               // +0x4c (GetDescription)
    UWideString mCampaignName;              // +0x60
    UWideString mDirectory;                 // +0x74
    UWideString mPassword;                  // +0x88
    UWideString mRequiredCiv;               // +0x9c (GetRequiredCiv)
};

inline EeScreensCampaignForm* EECampaignForm() { return static_cast<EeScreensCampaignForm*>(ee_campaign_form_manager()); }
inline EECampaign& EECampaignOf(void* inManager) { return *static_cast<EECampaign*>(static_cast<EeScreensCampaignForm*>(inManager)->mCampaign); }

extern UString gCampaignExtension;          // 0x530b78 (the campaign file extension; provisional name)
#endif
