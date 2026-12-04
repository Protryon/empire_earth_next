// EEGamePreferences.h
#ifndef EE_EEGAMEPREFERENCES_H
#define EE_EEGAMEPREFERENCES_H
#include "ee/EEGameOptions.h"
#include "rust/game/records.h"

class EEGameSettings : public EeAppSettingsFields {
public:
    EEGameSettings();
    long GetNetworkAdapter() const { return this->mNetworkAdapter; }
    long GetScreenID() const { return this->mScreenID; }

    EEGameOptions mGameOptions;
    UWideString mHostGameName, mLoadGameName, mLastQuickSave, mLastAutoSave, mPlayerName, mSierraUserID, mSierraGameName;
    UString mRasterizerName, mInstalledFromVolume, mInstalledFromDirectory, mLastGameFile, mLastScenarioFile, mWonNetPassword;
};

class EEGamePreferences {
public:
    EEGameSettings mSettings;
    static EEGameSettings sDefaultSettings;
};

extern EEGamePreferences gGamePreferences;
#endif
