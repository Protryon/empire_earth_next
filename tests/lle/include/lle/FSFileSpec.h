#ifndef LLE_FSFILESPEC_H
#define LLE_FSFILESPEC_H
#include <stddef.h>
#include "lle/FSFile.h"
#include "rust/base/fs.h"
class LLE_API FSFileSpec : public FSFile {
public:
    FSFileSpec() { ee_fs_spec_init(Rec(), Startup(&gStartupVolume), Startup(&gStartupDirectory)); }
    FSFileSpec(const FSFileSpec& s) : FSFile(s) {}
    FSFileSpec(const UString& p) { ee_fs_spec_init_path(Rec(), reinterpret_cast<const EeFsString*>(&p), Startup(&gStartupVolume), Startup(&gStartupDirectory)); }
    ~FSFileSpec() { ee_fs_spec_finish(Rec()); }
    FSFileSpec& operator=(const FSFileSpec& s) { ee_fs_spec_assign(Rec(), s.Rec()); return *this; }
};
static_assert(sizeof(UString) == sizeof(EeFsString) && sizeof(FSFileSpec) == sizeof(EeFsSpec), "FSFileSpec is an EeFsSpec");
static_assert(offsetof(FSFileSpec, mReserved) == offsetof(EeFsSpec, reserved) && offsetof(FSFileSpec, mVolume) == offsetof(EeFsSpec, volume) &&
              offsetof(FSFileSpec, mFileAccess) == offsetof(EeFsSpec, file_access) && offsetof(FSFileSpec, mIsOpen) == offsetof(EeFsSpec, is_open) &&
              offsetof(FSFileSpec, mKind) == offsetof(EeFsSpec, kind) && offsetof(FSFileSpec, mHandle) == offsetof(EeFsSpec, handle) &&
              offsetof(FSFileSpec, mStream) == offsetof(EeFsSpec, stream), "FSFileSpec's layout");
#endif
