#ifndef EE_EECAMPAIGNFORMMANAGER_H
#define EE_EECAMPAIGNFORMMANAGER_H
#include <vector>
#include "rust/game/campaign.h"
#include "rust/game/records.h"
class EECampaign {
public:
    EECampaign();
    std::vector<UWideString> mScenarios;
    UWideString mAuthorEmail;
    UWideString mAuthorName;
    UWideString mBackgroundImage;
    UWideString mDescription;
    UWideString mCampaignName;
    UWideString mDirectory;
    UWideString mPassword;
    UWideString mRequiredCiv;
};
extern UString gCampaignExtension;
#endif
