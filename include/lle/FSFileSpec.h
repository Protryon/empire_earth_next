#ifndef LLE_FSFILESPEC_H
#define LLE_FSFILESPEC_H
#include <stddef.h>
#include <memory>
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
inline void FSInitialize(const UString& p)
    { ee_fs_initialize(reinterpret_cast<const EeFsString*>(&p), reinterpret_cast<EeFsString*>(&gStartupVolume), reinterpret_cast<EeFsString*>(&gStartupDirectory)); }
struct EeFsMemFile;
class LLE_API FSMemoryFile : public FSFileSpec {
public:
    FSMemoryFile(unsigned long bs = 1000, bool gd = true, unsigned long bc = 1)
        : mState(ee_fs_mem_new(bs, gd, bc)), mOwnsState(true) { this->mKind = EE_FS_KIND_MEMORY; }
    FSMemoryFile(unsigned char* d, unsigned long l, unsigned long bs, bool gd)
        : mState(ee_fs_mem_new_over(d, l, bs, gd)), mOwnsState(true) { this->mKind = EE_FS_KIND_MEMORY; delete[] d; }
    FSMemoryFile(EeFsMemFile* s, bool o) : mState(s), mOwnsState(o) { this->mKind = EE_FS_KIND_MEMORY; }
    ~FSMemoryFile() { ee_fs_mem_finish(this->mState, this->mOwnsState, reinterpret_cast<void**>(&this->mStream), reinterpret_cast<const EeFsString*>(&this->mTemporaryFileName)); }
    static void operator delete(void* o) { ::operator delete(o); }
    const unsigned char* GetData() const { return ee_fs_mem_data(this->mState); }
    long Load(FSFile& f, unsigned long l) { return ee_fs_mem_load(this->mState, &f, l); }
    long Load(FSFile& f) { return ee_fs_mem_load_prefixed(this->mState, &f); }
    long Save(FSFile& f, unsigned long l) { return ee_fs_mem_save(this->mState, &f, l); }
    long Save(FSFile& f) { return ee_fs_mem_save_prefixed(this->mState, &f); }
    UString mTemporaryFileName;
    URust<EeFsMemFile> mState;
    bool mOwnsState;
};
static_assert(sizeof(FSMemoryFile) == sizeof(EeFsMemFileObj) && offsetof(FSMemoryFile, mState) == offsetof(EeFsMemFileObj, state), "FSMemoryFile");
inline void FSDeleteFile(FSFile* f) { if (!f) return; if (f->mKind == EE_FS_KIND_MEMORY) ::delete static_cast<FSMemoryFile*>(f); else ::delete static_cast<FSFileSpec*>(f); }
extern "C" void* ee_gamecpp_persistent_create_default(void* p);
extern "C" long ee_gamecpp_persistent_load(void* p, unsigned long major, unsigned long minor, void* file);
extern "C" long ee_gamecpp_persistent_save(void* p, unsigned long major, unsigned long minor, void* file);
extern "C" long ee_gamecpp_persistent_tag(void* p);
extern "C" void ee_gamecpp_persistent_delete(void* p);
inline constexpr EeFsCppCalls kFSCppCalls = {
    [](EeFsMemFile* s) { return static_cast<void*>(static_cast<FSFileSpec*>(new FSMemoryFile(s, true))); },
    ee_gamecpp_persistent_create_default,
    [](void* p, unsigned long ma, unsigned long mi, EeFsMemFile* d) { return ee_gamecpp_persistent_load(p, ma, mi, std::make_unique<FSMemoryFile>(d, false).get()); },
    [](void* p, unsigned long ma, unsigned long mi, EeFsMemFile* d) { return ee_gamecpp_persistent_save(p, ma, mi, std::make_unique<FSMemoryFile>(d, false).get()); },
    ee_gamecpp_persistent_tag, ee_gamecpp_persistent_delete,
};
#endif
