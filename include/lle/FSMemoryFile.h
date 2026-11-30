// C:\EEX\Low-Level Engine\File System\FSMemoryFile.h (file name inferred): a file held in memory.
// The original's vtable 0x10097634 (RTTI .?AVFSMemoryFile@@ > FSFileSpec > FSBasicFile > FSFile; one new slot, +0xd8).
// Requires lle/FSFileSpec.h. Inline members are the ones emitted with File System.cpp's inlines (0x4630..0x4724)
// or ICF-folded into one-instruction bodies elsewhere.
#ifndef LLE_FSMEMORYFILE_H
#define LLE_FSMEMORYFILE_H
#include "lle/LLEForward.h"

#include <memory>
#include "lle/FSFileSpec.h"  // the base class
#include "lle/FSPersistent.h"
#include "rust/base/fs.h"

struct EeFsMemFile;          // rust/crates/ee_base/src/fs: the contents and position

// The contents and the position are Rust's (rust/crates/ee_base/src/fs/memfile.rs). The original's overrides of
// FSFile's slots (Create 0x4644, Close 0x9fbe, Copy 0xa176, Delete 0xa315, GetIsOpen, Open 0xa58b, Read 0xa5de/0xa624,
// the scalars 0xa638..0xa677 and 0xa7e3..0xa82b, Write 0xa754/0xa7cc, DeleteDirectory, FOpen 0xa343, GetFirstFile,
// GetLength 0xa45b, GetNextFile, GetParentDirectory, GetPosition 0xa46c, IsDirectory, Lock, SetLength, SetPosition
// 0xa6ec, Unlock; and its own empty CloseSearchHandle, +0xd8, which nothing called) are FSFile's members, which run
// a memory file's body by mKind (ee_base fs cppfile.rs; the stdio temporary file of Close, Copy and FOpen: fs ffi.rs).
class LLE_API FSMemoryFile : public FSFileSpec {
public:
    // an open, empty memory file with room for inBlockCount blocks, growing by blocks or by doubling (defaults proven
    // by the default-constructor closure ??_F 0x4715: push 1; push 1; push 1000)
    FSMemoryFile(unsigned long inBlockSize = 1000, bool inGrowByDoubling = true, unsigned long inBlockCount = 1)
        : mState(ee_fs_mem_new(inBlockSize, inGrowByDoubling, inBlockCount)), mOwnsState(true) { this->mKind = EE_FS_KIND_MEMORY; }
    // an open memory file holding the caller's buffer, which is copied and freed (the caller gave it up)
    FSMemoryFile(unsigned char* inData, unsigned long inLength, unsigned long inBlockSize, bool inGrowByDoubling)
        : mState(ee_fs_mem_new_over(inData, inLength, inBlockSize, inGrowByDoubling)), mOwnsState(true) { this->mKind = EE_FS_KIND_MEMORY; delete[] inData; }
    // over a state made by Rust (an archive member, a chunk's payload); inOwns: the destructor frees it
    FSMemoryFile(EeFsMemFile* inState, bool inOwns) : mState(inState), mOwnsState(inOwns) { this->mKind = EE_FS_KIND_MEMORY; }
    // an owned state closed (as Close) and freed
    ~FSMemoryFile()
        { ee_fs_mem_finish(this->mState, this->mOwnsState, reinterpret_cast<void**>(&this->mStream), reinterpret_cast<const EeFsString*>(&this->mTemporaryFileName)); }
    // implicit copy ctor (0x466d) and operator= (0x46c4) dropped: they copied the raw buffer pointer (double delete)
    // (a delete through an FSMemoryFile* is the right class's)
    static void operator delete(void* inObject) { ::operator delete(inObject); }

    const unsigned char* GetData() const { return ee_fs_mem_data(this->mState); }
    // compresses the contents in place (only above 12 bytes) and closes the file; an incompressible result (0x16)
    // keeps the data and succeeds
    long Compress(unsigned long inLevel, unsigned long& outLength)
    {
        return ee_fs_mem_compress_checked(this->mState, inLevel, &outLength, __FILE__);   // (0x15: an ESVerify)
    }
    // the contents from inLength bytes of another file (on failure empty and closed), or from a length-prefixed block
    long Load(FSFile& inFile, unsigned long inLength) { return ee_fs_mem_load(this->mState, &inFile, inLength); }
    long Load(FSFile& inFile) { return ee_fs_mem_load_prefixed(this->mState, &inFile); }
    // the first inLength bytes to another file, or the length and then the compacted contents (the second write's result)
    long Save(FSFile& outFile, unsigned long inLength) { return ee_fs_mem_save(this->mState, &outFile, inLength); }
    long Save(FSFile& outFile) { return ee_fs_mem_save_prefixed(this->mState, &outFile); }

    UString mTemporaryFileName;                       // +0x48
    URust<EeFsMemFile> mState;                              // the contents (rust/crates/ee_base/src/fs/memfile.rs)
    bool mOwnsState;                                  // false for the view a chunk wraps around its payload
};
static_assert(sizeof(FSMemoryFile) == sizeof(EeFsMemFileObj) && offsetof(FSMemoryFile, mState) == offsetof(EeFsMemFileObj, state),
              "FSMemoryFile is an EeFsMemFileObj (fs spec.rs)");

// `delete inFile` by its kind (the classes have no virtual destructor): an FSMemoryFile's contents and temporary file,
// then the spec's open file or search (~FSFileSpec). The only delete of an FSFile* or FSFileSpec* that may be either
// class (a plain one does not compile: FSFile's deleted operator delete).
inline void FSDeleteFile(FSFile* inFile)
{
    if (inFile == nullptr)
        return;
    if (inFile->mKind == EE_FS_KIND_MEMORY)
        ::delete static_cast<FSMemoryFile*>(inFile);
    else
        ::delete static_cast<FSFileSpec*>(inFile);
}

// The saved-game persistents' calls (player/tech round 9): the registered persistents are the game's helpers, with no
// vtable; EEPersistentCall (EESaveLoad.cpp) matches on the helper's tag (its kind, ee/EEPersistentTag.h)
enum EEPersistentOp { kPersistentOpCreateDefault, kPersistentOpLoad, kPersistentOpSave, kPersistentOpTag, kPersistentOpDelete };
int64_t EEPersistentCall(EEPersistentOp inOp, void* inPersistent, unsigned long inMajorVersion = 0,
                         unsigned long inMinorVersion = 0, FSFile* inFile = NULL);

// The C++ objects' calls of the moved FSChunk, FSPersistentList and FSArchive bodies (ee_base fs cppobj.rs): the
// entry points that reach them hand this table over first (ee_fs_cpp_register; File System.cpp's until LLE/UI round 7)
inline constexpr EeFsCppCalls kFSCppCalls = {
    [](EeFsMemFile* s) { return static_cast<void*>(static_cast<FSFileSpec*>(new FSMemoryFile(s, true))); },
    [](void* p) { return reinterpret_cast<void*>((intptr_t)EEPersistentCall(kPersistentOpCreateDefault, p)); },
    [](void* p, unsigned long ma, unsigned long mi, EeFsMemFile* d) { return (long)EEPersistentCall(kPersistentOpLoad, p, ma, mi, std::make_unique<FSMemoryFile>(d, false).get()); },
    [](void* p, unsigned long ma, unsigned long mi, EeFsMemFile* d) { return (long)EEPersistentCall(kPersistentOpSave, p, ma, mi, std::make_unique<FSMemoryFile>(d, false).get()); },
    [](void* p) { return (long)EEPersistentCall(kPersistentOpTag, p); },
    [](void* p) { EEPersistentCall(kPersistentOpDelete, p); },
};

#endif
