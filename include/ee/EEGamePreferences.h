// EEGamePreferences.h
#ifndef EE_EEGAMEPREFERENCES_H
#define EE_EEGAMEPREFERENCES_H
#include "ee/EEGameOptions.h"
#include "rust/game/records.h"

class EEGameSettings : public EeAppSettingsFields {
public:
    EEGameSettings();
    ~EEGameSettings() {  }
    long GetNetworkAdapter() const { return this->mNetworkAdapter; }
    long GetScreenID() const { return this->mScreenID; }  // inline (Empire Earth.cpp loads it into a register first; 0x14382b)
    long GetScreenMode() const { return this->mScreenMode; }  // inline (same sign: 0x14265e ActivateScreen)
    bool GetFullScreen() const { return this->mFullScreen; }  // inline (Empire Earth.cpp 0x140306/0x1444d0)

    EEGameOptions mGameOptions;             // +0x000 (the single-player random map starts from it)
    UWideString mHostGameName;              // +0x40c "Host Game Name"
    UWideString mLoadGameName;              // +0x420
    UWideString mLastQuickSave;             // +0x434
    UWideString mLastAutoSave;              // +0x448
    UWideString mPlayerName;                // +0x45c "Player Name"; 0x530768: gPlayerName
    UWideString mSierraUserID;              // +0x470 "Sierra.com User ID"
    UWideString mSierraGameName;            // +0x484 "Sierra.com Game Name"; 0x530790: EmpireEarth.h's gHostedGameName
    UString mRasterizerName;                // +0x498 "Rasterizer Name"
    UString mInstalledFromVolume;           // +0x4a8
    UString mInstalledFromDirectory;        // +0x4b8
    UString mLastGameFile;                  // +0x4e8 0x5307f4: gLoadSavedGameName
    UString mLastScenarioFile;              // +0x4f8 0x530804: gLoadScenarioName
    UString mWonNetPassword;                // +0x508 "WonNet Password" (encrypted)
};

class EEGamePreferences {
public:
    EEGamePreferences() {  }
    ~EEGamePreferences() {  }
    const EEGameOptions& GetLastGameOptions() const { return this->mSettings.mGameOptions; }

    EEGameSettings mSettings;               // +0x004 (was `EEGameOptions mLastGameOptions`: its first member)

    static EEGameSettings sDefaultSettings;
};

extern EEGamePreferences gGamePreferences;
#endif
