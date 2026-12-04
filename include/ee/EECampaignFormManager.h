// EECampaignFormManager (RECONSTRUCTION; file name inferred). The campaign
// selection form's (0x21) manager (RTTI EECampaignFormManager > UIFormManager; vtable 0x44c060, ctor 0x28f0cb,
// sizeof 0x110) is Rust-made since LLE/UI round 13 (ee_game screens form_managers.rs EeScreensCampaignForm; Get()
// 0x28f1ae is campaign.rs ee_campaign_form_manager); this header keeps EECampaign (provisional name), the campaign
// it holds (by pointer now). Names are provisional.
#ifndef EE_EECAMPAIGNFORMMANAGER_H
#define EE_EECAMPAIGNFORMMANAGER_H

#include <vector>
#include "rust/game/campaign.h"
#include "rust/game/records.h"


class EECampaign {
public:
    // EECampaign.cpp 0x28befc..0x28d82d (provisional name; the archive tag keys' chains, then the members in
    // alphabetical order); the dtor is implicit (inline COMDAT 0x1317a9). Names are provisional.
    EECampaign();                           // 0x28c08c (+0x74 = gStartupDirectory + "data\")
    // Returns the campaign name
    // 0x28c602 (+0x60)
    const UWideString& GetCampaignName() { return this->mCampaignName; }
    // Saves the campaign: its tags (password encrypted), then the archive of its files; needs a campaign name; returns
    // whether it worked, with an error text otherwise (ee_game campaign.rs campaign_save)
    bool Save(UWideString& outError) { return ee_campaign_save(this, &outError); }
    // Sets the campaign's scenario list
    // 0x28d7eb (+0x00)
    void SetCampaignScenarios(const std::vector<UWideString>& inScenarios) { this->mScenarios = inScenarios; }

    // 0x28c614: loads the campaign file; outError gets the message when it fails
    // Reads a campaign archive: its tags, decrypted password and scenario list (optionally checking every scenario
    // exists); returns whether it worked, with an error text otherwise (ee_game campaign.rs campaign_load)
    bool Load(const UWideString& inFile, UWideString& outError, bool inCheckFiles) { return ee_campaign_load(this, (const char*)inFile, &outError, inCheckFiles); }
    // 0x12c738 (ICF-folded `return this`; out of line): mScenarios (the CSSE copies it; provisional name)
    // Returns the campaign's scenario names (`return this`: folded into an identical function elsewhere)
    const std::vector<UWideString>& GetScenarios() { return this->mScenarios; }

    // layout: the ctor 0x28c08c builds a vector of UWideStrings and eight UWideStrings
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

// The campaign selection form's manager (its record) and its campaign
inline EeScreensCampaignForm* EECampaignForm() { return static_cast<EeScreensCampaignForm*>(ee_campaign_form_manager()); }
inline EECampaign& EECampaignOf(void* inManager) { return *static_cast<EECampaign*>(static_cast<EeScreensCampaignForm*>(inManager)->mCampaign); }

extern UString gCampaignExtension;          // 0x530b78 (the campaign file extension; provisional name)

#endif
