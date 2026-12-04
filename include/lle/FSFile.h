#ifndef LLE_FSFILE_H
#define LLE_FSFILE_H
#include <stdint.h>
#include <stdio.h>
#include "rust/base/lle_enums.h"
#include "rust/base/fs.h"
#include "platform/PlatFile.h"
#include "lle/UString.h"
#include "lle/UWideString.h"
#include "lle/LLEForward.h"
class LLE_API FSFile {
public:
    long Delete() { return ee_fs_file_delete(Rec()); }
    void SetDirectory(const UString& d) { mDirectory = d; }
    void SetFile(const UString& f) { mFile = f; }
    long Create() { return ee_fs_file_create(Rec()); }
    long GetLength(unsigned long& l) const { return ee_fs_file_get_length(Rec(), &l); }
    EeFsSpec* Rec() { return reinterpret_cast<EeFsSpec*>(this); }
    const EeFsSpec* Rec() const { return reinterpret_cast<const EeFsSpec*>(this); }
    static const EeFsString* Startup(const UString* p) { return reinterpret_cast<const EeFsString*>(p); }
protected:
    FSFile() : mVolume(256), mDirectory(256), mFile(256) { ee_fs_basic_init(Rec()); }
    FSFile(const FSFile& f) : mHandle(NULL), mStream(NULL) { ee_fs_basic_init_copy(Rec(), f.Rec()); }
    ~FSFile() {}
#if defined(_MSC_VER)
    static void operator delete(void*) = delete;
#endif
public:
    void* mReserved = nullptr;
    UString mVolume, mDirectory, mFile;
    unsigned long mFileAccess, mVersion;
    bool mIsOpen;
    unsigned char mKind;
    void* mHandle;
    FILE* mStream;
};
#endif
