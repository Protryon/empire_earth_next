// C:\EEX\Low-Level Engine\File System\FSMemoryFile.h (file name inferred): a file held in memory.
#ifndef LLE_FSMEMORYFILE_H
#define LLE_FSMEMORYFILE_H
#include "lle/LLEForward.h"
#include <memory>
#include "lle/FSFileSpec.h"  // the base class
#include "rust/base/fs.h"
struct EeFsMemFile;          // rust/crates/ee_base/src/fs: the contents and position
class LLE_API FSMemoryFile : public FSFileSpec {
public:
    FSMemoryFile(unsigned long inBlockSize = 1000, bool inGrowByDoubling = true, unsigned long inBlockCount = 1)
        : mState(ee_fs_mem_new(inBlockSize, inGrowByDoubling, inBlockCount)), mOwnsState(true) { this->mKind = EE_FS_KIND_MEMORY; }
    FSMemoryFile(unsigned char* inData, unsigned long inLength, unsigned long inBlockSize, bool inGrowByDoubling)
        : mState(ee_fs_mem_new_over(inData, inLength, inBlockSize, inGrowByDoubling)), mOwnsState(true) { this->mKind = EE_FS_KIND_MEMORY; delete[] inData; }
    FSMemoryFile(EeFsMemFile* inState, bool inOwns) : mState(inState), mOwnsState(inOwns) { this->mKind = EE_FS_KIND_MEMORY; }
    ~FSMemoryFile()
        { ee_fs_mem_finish(this->mState, this->mOwnsState, reinterpret_cast<void**>(&this->mStream), reinterpret_cast<const EeFsString*>(&this->mTemporaryFileName)); }
    static void operator delete(void* inObject) { ::operator delete(inObject); }
    const unsigned char* GetData() const { return ee_fs_mem_data(this->mState); }
    long Load(FSFile& inFile, unsigned long inLength) { return ee_fs_mem_load(this->mState, &inFile, inLength); }
    long Load(FSFile& inFile) { return ee_fs_mem_load_prefixed(this->mState, &inFile); }
    long Save(FSFile& outFile, unsigned long inLength) { return ee_fs_mem_save(this->mState, &outFile, inLength); }
    long Save(FSFile& outFile) { return ee_fs_mem_save_prefixed(this->mState, &outFile); }
    UString mTemporaryFileName;                       // +0x48
    URust<EeFsMemFile> mState;                              // the contents (rust/crates/ee_base/src/fs/memfile.rs)
    bool mOwnsState;                                  // false for the view a chunk wraps around its payload
};
static_assert(sizeof(FSMemoryFile) == sizeof(EeFsMemFileObj) && offsetof(FSMemoryFile, mState) == offsetof(EeFsMemFileObj, state),
              "FSMemoryFile is an EeFsMemFileObj (fs spec.rs)");
inline void FSDeleteFile(FSFile* inFile)
{
    if (inFile == nullptr)
        return;
    if (inFile->mKind == EE_FS_KIND_MEMORY)
        ::delete static_cast<FSMemoryFile*>(inFile);
    else
        ::delete static_cast<FSFileSpec*>(inFile);
}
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
    ee_gamecpp_persistent_tag,
    ee_gamecpp_persistent_delete,
};
#endif
