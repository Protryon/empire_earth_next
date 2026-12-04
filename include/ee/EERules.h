// EERules.h
#ifndef EE_EERULES_H
#define EE_EERULES_H
#include <algorithm>
#include <cstddef>
#include <string>
#include <vector>

struct EeDataRules;

struct EERuleNumber {
    float mFloat = 0.0f;                    // a constant (mWorldRow < 0): its value
    long mLong = 0;                         // ... as an integer (a float constant: truncated)
    long mWorldRow = -1;                    // a world value: the dbworld row
    int mWorldValue = 0;                    // 0 F, 1 F2, 2 L, 3 L2

};

template <class T>
struct EERuleList {
    const T* mData = nullptr;
    size_t mSize = 0;

    size_t size() const { return mSize; }
    bool empty() const { return mSize == 0; }
    const T& operator[](size_t inIndex) const { return mData[inIndex]; }
    const T* begin() const { return mData; }
    const T* end() const { return mData + mSize; }
    bool contains(const T& inValue) const { return std::find(begin(), end(), inValue) != end(); }
};

struct EERuleText {
    const char* mData = "";
    size_t mSize = 0;

    std::string str() const { return std::string(mData, mSize); }
    operator std::string() const { return str(); }
};

#include "rust/data/generated.h"
#include "rust/data/ffi.h"

struct EERules : EERulesData {
    EERules() : mRust(ee_data_rules_new()) { this->Refresh(); }
    explicit EERules(EeDataRules* inRust) : mRust(inRust) { this->Refresh(); }
    ~EERules() { ee_data_rules_free(this->mRust); }
    EERules(const EERules&) = delete;
    EERules& operator=(const EERules&) = delete;

    const EEEpochMedia& Epoch(long inEpoch) const { return *static_cast<const EEEpochMedia*>(ee_data_rules_epoch(static_cast<const EERulesData*>(this), inEpoch)); }
    const EeDataRules* RustRules() const { return mRust; }
    void Refresh() { ee_data_rules_mirror(this->mRust, static_cast<EERulesData*>(this)); }

private:
    EeDataRules* mRust;                     // the rules' owner (rust/crates/ee_data)
};

inline EERules& EEGetRules()
{
    static EERules sRules(ee_data_rules_game());
    return sRules;
}
#endif
