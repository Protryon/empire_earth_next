// C:\EEX\Low-Level Engine\File System\FSMemoryFile.h (file name inferred): a file held in memory.
// Vtable 0x10097634 (RTTI .?AVFSMemoryFile@@ > FSFileSpec > FSBasicFile > FSFile; one new slot, +0xd8).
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

// The contents and the position are Rust's (rust/crates/ee_base/src/fs/memfile.rs): every member forwards to it (the
// stdio temporary file of Close, Copy and FOpen too: fs ffi.rs).
class LLE_API FSMemoryFile : public FSFileSpec {
public:
    using FSFile::Read;    // the long/unsigned long adapters (lle/FSFile.h)
    using FSFile::Write;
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
    virtual ~FSMemoryFile()
        { ee_fs_mem_finish(this->mState, this->mOwnsState, reinterpret_cast<void**>(&this->mStream), reinterpret_cast<const EeFsString*>(&this->mTemporaryFileName)); }
    // implicit copy ctor (0x466d) and operator= (0x46c4) dropped: they copied the raw buffer pointer (double delete)

    virtual long Create() { return this->GetData() ? kErrorOK : kErrorFailed; }   // +0x04 0x4644 (provisional names)
    virtual long Close()                                                        // +0x08 0x9fbe (and FOpen's temporary file)
        { return ee_fs_mem_close_disk(this->mState, reinterpret_cast<void**>(&this->mStream), reinterpret_cast<const EeFsString*>(&this->mTemporaryFileName)); }
    // +0x0c 0xa176 (to a disk file)
    virtual long Copy(const UString& inDestination, bool inOverwrite, bool inKeepTimes)
        { return ee_fs_mem_copy_disk(this->mState, inDestination, inOverwrite); }
    virtual long Delete() { return ee_fs_mem_delete(this->mState); }            // +0x10 0xa315 (empty and closed)
    virtual bool GetIsOpen() const { return true; }                             // +0x24 (folded 0x590dc)
    virtual long Open(unsigned long inAccess) { return ee_fs_mem_open(this->mState); }   // +0x30 0xa58b
    // inLength bytes from the position; kErrorEndOfFile (nothing read) if fewer are left
    virtual long Read(unsigned char* outData, unsigned long inLength, unsigned long& outRead)   // +0x64 0xa5de
    {
        return ee_fs_mem_read(this->mState, outData, inLength, &outRead);
    }
    virtual long Read(char* outData, unsigned long inLength, unsigned long& outRead)            // +0x60 0xa624
        { return this->Read(reinterpret_cast<unsigned char*>(outData), inLength, outRead); }
    // the scalars' bytes (lle/FSFile.h; the original's 18 slots, 0xa638..0xa677 and 0xa7e3..0xa82b), no count out
    virtual long ReadBytes(void* outValue, size_t inSize) { return ee_fs_mem_read(this->mState, static_cast<unsigned char*>(outValue), (unsigned long)inSize, NULL); }
    virtual long WriteBytes(const void* inValue, size_t inSize) { return ee_fs_mem_write(this->mState, static_cast<const unsigned char*>(inValue), (unsigned long)inSize, NULL); }
    // bytes at the position, growing the buffer by a block or by doubling; kErrorNotOpen when closed
    virtual long Write(const unsigned char* inData, unsigned long inLength, unsigned long& outWritten)  // +0x9c 0xa754
    {
        return ee_fs_mem_write(this->mState, inData, inLength, &outWritten);
    }
    virtual long Write(const char* inData, unsigned long inLength, unsigned long& outWritten)           // +0x98 0xa7cc
        { return this->Write(reinterpret_cast<const unsigned char*>(inData), inLength, outWritten); }

    virtual long DeleteDirectory() { return kErrorFailed; }                                // +0xa4 (0x4652)
    // +0xa8 0xa343 (a temporary disk copy)
    virtual long FOpen(char* inMode)
        { return ee_fs_mem_fopen_disk(this->mState, inMode, reinterpret_cast<void**>(&this->mStream), reinterpret_cast<EeFsString*>(&this->mTemporaryFileName)); }
    virtual long GetFirstFile(FSFileSpec& outFile) { return kErrorFailed; }                // +0xb0 (folded 0x3903e)
    virtual long GetFirstFile(const UString& inPattern, FSFileSpec& outFile) { return kErrorFailed; }   // +0xac (0x39110)
    virtual long GetLength(unsigned long& outLength) const { return ee_fs_mem_get_length(this->mState, &outLength); }  // +0xb4 0xa45b (the written length)
    virtual long GetNextFile(FSFileSpec& outFile) { return kErrorFailed; }                 // +0xb8 (folded 0x3903e)
    virtual void GetParentDirectory(FSFileSpec& outDirectory) const {}          // +0xbc (folded 0x58f8e)
    virtual long GetPosition(long& outPosition) const { return ee_fs_mem_get_position(this->mState, &outPosition); }  // +0xc0 0xa46c (-1 closed or empty)
    virtual bool IsDirectory() const { return false; }                          // +0xc4 (folded 0x5efa4)
    virtual long Lock() { return kErrorFailed; }                                           // +0xc8 (0x4652)
    virtual long SetLength(unsigned long& ioLength, bool inTruncate) { return kErrorFailed; }   // +0xcc (folded 0x39110)
    // within the written data (from the end it counts backwards); never past the end
    virtual long SetPosition(long inOffset, unsigned long inOrigin, bool inExtend)   // +0xd0 0xa6ec
        { return ee_fs_mem_set_position(this->mState, inOffset, inOrigin); }
    virtual long Unlock() { return kErrorFailed; }                                         // +0xd4 (0x4652)
    virtual void CloseSearchHandle() {}                                         // +0xd8 (folded 0x0c16a)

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
