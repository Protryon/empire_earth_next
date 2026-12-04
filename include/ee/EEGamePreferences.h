// EEGamePreferences.h: prefix view of Rust-owned gGamePreferences for EEServer.h / EEWonFrontHost.inl.
#ifndef EE_EEGAMEPREFERENCES_H
#define EE_EEGAMEPREFERENCES_H
#include "rust/game/records.h"
class EEGameSettings : public EeAppSettingsFields {
public:
    EEGameSettings() = delete;
    long GetNetworkAdapter() const { return this->mNetworkAdapter; }
};
class EEGamePreferences { public: EEGameSettings mSettings; };
extern EEGamePreferences gGamePreferences;
#endif
