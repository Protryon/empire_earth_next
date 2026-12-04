#ifndef LLE_UWIDESTRING_H
#define LLE_UWIDESTRING_H
#include "platform/PlatString.h"
#include "rust/base/ustring.h"
#include "lle/UString.h"
#include <string.h>
#include "lle/LLEForward.h"
class LLE_API UWideString {
public:
    UWideString() : mState(ee_uwstring_new()) {}
    UWideString(const UWideString& s) : mState(ee_uwstring_new_copy(s.mState)) {}
    UWideString(const char* s) : mState(ee_uwstring_new_text(s)) {}
    UWideString(unsigned long l) : mState(ee_uwstring_new_characters(l)) {}
    ~UWideString() { ee_uwstring_delete(this->mState); }
    UWideString& operator=(const UWideString& s) { ee_uwstring_assign(this->mState, s.mState); return *this; }
    UWideString& operator=(const char* s) { ee_uwstring_assign_text(this->mState, s); return *this; }
    operator const char*() const { return ee_uwstring_text(this->mState); }
    char operator[](int i) const { return ee_uwstring_at(this->mState, i); }
    UWideString& operator+=(const char* s) { ee_uwstring_append(this->mState, s); return *this; }
    unsigned long Find(const UWideString& s, unsigned long st) const { return ee_uwstring_find(this->mState, s.mState, st); }
    unsigned long Find(const char* s, unsigned long st) const { return ee_uwstring_find_text(this->mState, s, st); }
    void GetChecksum(ESChecksum& ioChecksum);
    long Load(FSFile& f) { return ee_uwstring_load_file(this->mState, &f); }
    long Save(FSFile& f) const { return ee_uwstring_save_file(this->mState, &f); }
    unsigned long GetLength() const { return ee_uwstring_length(this->mState); }
    unsigned long GetTCHARLength() const { return ee_uwstring_byte_length(this->mState); }
    void Clear() { ee_uwstring_clear(this->mState); }
    enum Unset { kUnset };
    template <class F, class... A> UWideString(Unset, F f, A... a) : mState(ee_uwstring_blank()) { f(this->mState, a...); }
    EeUWideString* mState;
};
inline UWideString operator+(const UWideString& l, const UWideString& r)
    { return UWideString(UWideString::kUnset, ee_uwstring_concat, l.GetLength() + r.GetLength() + 1, l.mState, (const char*)r); }
inline UWideString operator+(const UWideString& l, const char* r)
    { return UWideString(UWideString::kUnset, ee_uwstring_concat, l.GetLength() + strlen(r) + 1, l.mState, r); }
inline int UWCompare(const char* l, const char* r) { return PlatMbsCmp(reinterpret_cast<const unsigned char*>(l), reinterpret_cast<const unsigned char*>(r)); }
inline bool operator==(const UWideString& l, const char* r) { return UWCompare(l, r) == 0; }
inline bool operator!=(const UWideString& l, const char* r) { return UWCompare(l, r) != 0; }
inline bool operator<(const UWideString& l, const char* r) { return UWCompare(l, r) < 0; }
inline bool operator<=(const UWideString& l, const char* r) { return UWCompare(l, r) <= 0; }
inline bool operator>(const UWideString& l, const char* r) { return UWCompare(l, r) > 0; }
inline bool operator>=(const UWideString& l, const char* r) { return UWCompare(l, r) >= 0; }
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wgcc-compat"
template <class... A> LLE_PRINTF_TEMPLATE(2, 3) inline long sprintf(UWideString& s, const char* f, A... a)
    { return UFormat(s.mState, ee_uwstring_format_buffer, ee_uwstring_format_end, f, a...); }
#pragma clang diagnostic pop
#endif
