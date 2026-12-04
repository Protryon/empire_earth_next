#pragma once
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <vector>
#include "platform/Platform.h"
#include "platform/PlatThread.h"
#include "rust/base/error.h"
#include "rust/base/math.h"
#include "rust/base/records.h"
#include "rust/base/ustring.h"
#include "rust/base/util.h"
#include "rust/render/geval.h"
#include "lle/LLEForward.h"
#define ESVERIFY_AT(expr, line) if (!(expr)) ee_error_verify(__FILE__, line, #expr)
class UString {
public:
    UString() : mState(ee_ustring_new()) {}
    UString(const UString& s) : mState(ee_ustring_new_copy(s.mState)) {}
    ~UString() { ee_ustring_delete(mState); }
    UString& operator=(const UString& s) { ee_ustring_assign(mState, s.mState); return *this; }
    EeUString* mState;
};
class UWideString {
public:
    UWideString() : mState(ee_uwstring_new()) {}
    UWideString(const UWideString& s) : mState(ee_uwstring_new_copy(s.mState)) {}
    UWideString(const char* s) : mState(ee_uwstring_new_text(s)) {}
    ~UWideString() { ee_uwstring_delete(mState); }
    UWideString& operator=(const UWideString& s) { ee_uwstring_assign(mState, s.mState); return *this; }
    operator const char*() const { return ee_uwstring_text(mState); }
    EeUWideString* mState;
};
struct URandom { uint32_t mSeed = 1, mMultiplier = 0x343fd, mModulus = 0x80000000, mIncrement = 0x269ec3; };
class GE2DPoint : public EeGe2DPoint { public: GE2DPoint() : EeGe2DPoint{} {} };
class GE3DPoint : public EeGe3DPoint { public: GE3DPoint() : EeGe3DPoint{} {} };
class GERectangle : public EeGeRectangle { public: GERectangle() : EeGeRectangle{} {} };
class GETransformation : public EeGeTransformation { public: GETransformation() { ee_ge_t_identity(this); } };
typedef EeGeVector GEVector;
typedef EeGe3DLine GE3DLine;
typedef EeGe3DPlane GE3DPlane;
typedef EeGeOrientation GEOrientation;
typedef EeGeQuaternion GEQuaternion;
struct GEColor { float mRed = 1.0f, mGreen = 1.0f, mBlue = 1.0f; };
template <class T> class U2DPoint { public: T mX = 0, mY = 0; };
class UReferenceCounter {
public:
    explicit UReferenceCounter(uintptr_t inKind) : mRefKind(inKind), mReferenceCount(1) {}
    uintptr_t mRefKind;
    unsigned long mReferenceCount;
};
template <class T> uintptr_t URefKind(EeRefKind inKind) { return ee_ref_kind(inKind, [](void* p) { delete static_cast<T*>(p); }); }
