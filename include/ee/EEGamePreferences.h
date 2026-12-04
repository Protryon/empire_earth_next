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

    EEGameOptions mGameOptions;             // +0x000 (the single-player random map starts from it)
    UWideString mHostGameName;              // +0x40c "Host Game Name"
    // inline: the grab scroll event copies the value to a temporary before its GetValue call (0x1d9a51)
    float GetGrabScrollSpeed() const { return this->mGrabScrollSpeed; }
    float GetMaxNumberOfSounds() const { return this->mMaxNumberOfSounds; }  // inline (EEInitializeSounds 0x543557 copies it to a frame temp before GetMaxChannels' call)
    float GetMusicVolume() const { return this->mMusicVolume; }  // inline (the music fades compare it as a value)
    UWideString mLoadGameName;              // +0x420
    UWideString mLastQuickSave;             // +0x434
    UWideString mLastAutoSave;              // +0x448
    UWideString mPlayerName;                // +0x45c "Player Name"; 0x530768: gPlayerName
    UWideString mSierraUserID;              // +0x470 "Sierra.com User ID"
    UWideString mSierraGameName;            // +0x484 "Sierra.com Game Name"; 0x530790: EmpireEarth.h's gHostedGameName
    UString mRasterizerName;                // +0x498 "Rasterizer Name"
    UString mInstalledFromVolume;           // +0x4a8
    UString mInstalledFromDirectory;        // +0x4b8
    // inline setters (SLE SaveFile's inline budget needs them with EEUIManager::GetInScenarioEditor)
    void SetLoadSavedGameName(const UString& inName) { this->mLastGameFile = inName; }
    void SetLoadScenarioName(const UString& inName) { this->mLastScenarioFile = inName; }
    UString mLastGameFile;                  // +0x4e8 0x5307f4: gLoadSavedGameName
    UString mLastScenarioFile;              // +0x4f8 0x530804: gLoadScenarioName
    UString mWonNetPassword;                // +0x508 "WonNet Password" (encrypted)
    UString mScenarioAI;                    // "Scenario AI": the AI id (Data/ai/ais.json) a scenario's or the scenario
                                            // editor's computer player plays when the scenario names none; empty Classic
    // the plain members (mMouseSensitivity .. mAudioDevice, the original's +0x518 .. +0x5df and the port's) are
    // EeAppSettingsFields, the base (rust/ee_app.h; ee_app settings.rs: their names, types, order and defaults)
};

class EEGamePreferences {
public:
    EEGameSettings mSettings;
    static EEGameSettings sDefaultSettings;
};

extern EEGamePreferences gGamePreferences;
#endif
