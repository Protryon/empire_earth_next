#ifndef LLE_USTRING_H
#define LLE_USTRING_H
#include "platform/PlatString.h"
#include "rust/base/ustring.h"
#include <string.h>
#include "lle/LLEForward.h"
class LLE_API UString {
public:
    UString() : mState(ee_ustring_new()) {}
    UString(const UString& s) : mState(ee_ustring_new_copy(s.mState)) {}
    UString(const char* s) : mState(ee_ustring_new_text(s)) {}
    UString(unsigned long c) : mState(ee_ustring_new_capacity(c)) {}
    ~UString() { ee_ustring_delete(this->mState); }
    UString& operator=(const UString& s) { ee_ustring_assign(this->mState, s.mState); return *this; }
    UString& operator=(const char* s) { ee_ustring_assign_text(this->mState, s); return *this; }
    operator const char*() const { return ee_ustring_text(this->mState); }
    unsigned long GetLength() const { return ee_ustring_length(this->mState); }
    char operator[](int i) const { return ee_ustring_at(this->mState, i); }
    UString& operator+=(const UString& s) { ee_ustring_append(this->mState, s.mState); return *this; }
    UString& operator+=(const char* s) { ee_ustring_append_text(this->mState, s); return *this; }
    UString& Copy(const UString& s, unsigned long st, unsigned long c, unsigned long d, bool r) { ee_ustring_copy(this->mState, s.mState, st, c, d, r); return *this; }
    UString& Copy(const char* s, unsigned long st, unsigned long c, unsigned long d, bool r) { ee_ustring_copy_text(this->mState, s, st, c, d, r); return *this; }
    unsigned long Find(const UString& s, unsigned long st) const { return ee_ustring_find(this->mState, s, s.GetLength(), st, false); }
    unsigned long Find(const char* s, unsigned long st) const { return ee_ustring_find(this->mState, s, strlen(s), st, false); }
    long Load(FSFile& f) { return ee_ustring_load_file(this->mState, &f); }
    long Save(FSFile& f) const { return ee_ustring_save_file(this->mState, &f); }
    enum Unset { kUnset };
    template <class F, class... A> UString(Unset, F f, A... a) : mState(ee_ustring_blank()) { f(this->mState, a...); }
    EeUString* mState;
};
inline UString operator+(const UString& l, const UString& r) { return UString(UString::kUnset, ee_ustring_concat, l.mState, r.mState); }
inline UString operator+(const UString& l, const char* r) { return UString(UString::kUnset, ee_ustring_concat_text, l.mState, r); }
inline bool operator==(const UString& l, const char* r) { return ee_ustring_compare(l, r) == 0; }
inline bool operator!=(const UString& l, const char* r) { return ee_ustring_compare(l, r) != 0; }
inline bool operator<(const UString& l, const char* r) { return ee_ustring_compare(l, r) < 0; }
inline bool operator<=(const UString& l, const char* r) { return ee_ustring_compare(l, r) <= 0; }
inline bool operator>(const UString& l, const char* r) { return ee_ustring_compare(l, r) > 0; }
inline bool operator>=(const UString& l, const char* r) { return ee_ustring_compare(l, r) >= 0; }
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wgcc-compat"
template <class... A> LLE_PRINTF_TEMPLATE(2, 3) inline long sprintf(UString& s, const char* f, A... a)
    { return UFormat(s.mState, ee_ustring_format_buffer, ee_ustring_format_end, f, a...); }
#pragma clang diagnostic pop
#endif
