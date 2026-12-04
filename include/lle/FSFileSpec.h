// C:\EEX\Low-Level Engine\File System\FSFileSpec.h (file name inferred): a file on disk (platform/PlatFile.h).
#ifndef LLE_FSFILESPEC_H
#define LLE_FSFILESPEC_H
#include <stddef.h>   // offsetof
#include "lle/FSFile.h"     // the base class
class LLE_API FSFileSpec : public FSFile {
public:
    FSFileSpec() { ee_fs_spec_init(Rec(), Startup(&gStartupVolume), Startup(&gStartupDirectory)); }
    FSFileSpec(const FSFileSpec& inSpec) : FSFile(inSpec) {}
    FSFileSpec(const UString& inPath)
    {
        ee_fs_spec_init_path(Rec(), reinterpret_cast<const EeFsString*>(&inPath), Startup(&gStartupVolume),
                             Startup(&gStartupDirectory));
    }
    ~FSFileSpec() { ee_fs_spec_finish(Rec()); }
    FSFileSpec& operator=(const FSFileSpec& inSpec) { ee_fs_spec_assign(Rec(), inSpec.Rec()); return *this; }
};
static_assert(sizeof(UString) == sizeof(EeFsString) && sizeof(FSFileSpec) == sizeof(EeFsSpec), "FSFileSpec is an EeFsSpec");
static_assert(offsetof(FSFileSpec, mReserved) == offsetof(EeFsSpec, reserved) && offsetof(FSFileSpec, mVolume) == offsetof(EeFsSpec, volume) && offsetof(FSFileSpec, mFileAccess) == offsetof(EeFsSpec, file_access) &&
              offsetof(FSFileSpec, mIsOpen) == offsetof(EeFsSpec, is_open) && offsetof(FSFileSpec, mKind) == offsetof(EeFsSpec, kind) &&
              offsetof(FSFileSpec, mHandle) == offsetof(EeFsSpec, handle) && offsetof(FSFileSpec, mStream) == offsetof(EeFsSpec, stream),
              "FSFileSpec's layout");
inline void FSInitialize(const UString& inPath)
{
    ee_fs_initialize(reinterpret_cast<const EeFsString*>(&inPath), reinterpret_cast<EeFsString*>(&gStartupVolume),
                     reinterpret_cast<EeFsString*>(&gStartupDirectory));
}
#endif
